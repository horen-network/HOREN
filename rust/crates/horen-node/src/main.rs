#![forbid(unsafe_code)]

mod config;
mod identity;
mod runtime;

use anyhow::{Context, Result, bail};
use horen_consensus::{
    BlockHeader, GenesisDescriptorV2, INITIAL_MINER_SUBSIDY, INITIAL_POW_TARGET,
    MAXIMUM_SUPPLY, FOUNDER_ALLOCATION,
};
use horen_pow::{mine_header_with, RandomXEngine};
use horen_primitives::{BlockHeight, NetworkId};
use horen_protocol::CoinbaseTransaction;
use horen_shielded::{
    create_local_testnet_founder, prepare_local_testnet_coinbase_for_secret,
    IronwoodProver,
};
use horen_storage::ChainStore;
use horen_validation::{
    build_genesis_v2, validate_and_store_block_with_derived_context_v2, BlockBody,
    IronwoodConsensusVerifier,
};
use clap::Parser;
use rand::Rng;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(name = "horend", version, about = "HOREN independent peer-to-peer node")]
struct Args {
    /// Path to the node TOML configuration.
    #[arg(long, default_value = "horen.toml")]
    config: PathBuf,

    /// Write a configuration template and exit. Consensus/network values must be supplied explicitly.
    #[arg(long)]
    init_config: bool,
}

fn create_local_testnet(config_path: &Path) -> Result<()> {
    let parent = config_path.parent().filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .with_context(|| format!("cannot create config directory {}", parent.display()))?;
    let parent = fs::canonicalize(parent)?;
    let config1_path = parent.join(config_path.file_name().context("config path needs a filename")?);
    let stem = config1_path.file_stem().and_then(|value| value.to_str()).unwrap_or("horen");
    let config2_path = parent.join(format!("{stem}-node2.toml"));
    if config1_path.exists() || config2_path.exists() {
        bail!("local testnet config already exists; choose a fresh --config path or remove the previous local testnet deliberately");
    }

    let data1 = parent.join("horen-local-node1-data");
    let data2 = parent.join("horen-local-node2-data");
    if data1.exists() || data2.exists() {
        bail!("local testnet data directory already exists; refusing to overwrite node identities or chain databases");
    }
    fs::create_dir_all(&data1)?;
    fs::create_dir_all(&data2)?;

    let mut rng = rand::rng();
    let mut network_bytes = [0u8; 16];
    let mut bootstrap_key = [0u8; 32];
    rng.fill(&mut network_bytes);
    while network_bytes == [0; 16] {
        rng.fill(&mut network_bytes);
    }
    rng.fill(&mut bootstrap_key);
    while bootstrap_key == [0; 32] {
        rng.fill(&mut bootstrap_key);
    }
    let network_id = NetworkId::new(network_bytes);
    let magic = *b"HRNT";
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)
        .context("system clock is before Unix epoch")?.as_secs();

    println!("Generating local-only Orchard proving key and founder coinbase proof...");
    let prover = IronwoodProver::new();
    let (founder_secret, pending_founder, founder_commitment) =
        create_local_testnet_founder(&prover, FOUNDER_ALLOCATION, &mut rng)
            .map_err(|error| anyhow::anyhow!("cannot prepare local founder output: {error:?}"))?;
    let descriptor = GenesisDescriptorV2::new(
        network_id,
        timestamp,
        INITIAL_POW_TARGET,
        bootstrap_key,
        founder_commitment,
    );
    let descriptor_commitment = descriptor.descriptor_commitment()
        .map_err(|error| anyhow::anyhow!("invalid local Genesis descriptor: {error:?}"))?;
    let founder_proof = prover.prove_prepared_coinbase(
        pending_founder,
        network_id,
        descriptor_commitment,
        BlockHeight::new(0),
        FOUNDER_ALLOCATION,
        &mut rng,
    ).map_err(|error| anyhow::anyhow!("cannot prove local Genesis founder allocation: {error:?}"))?;
    let founder_coinbase = CoinbaseTransaction::new(
        network_id,
        BlockHeight::new(0),
        vec![founder_commitment],
        founder_proof,
    ).map_err(|error| anyhow::anyhow!("cannot construct local Genesis coinbase: {error:?}"))?;
    let verifier = IronwoodConsensusVerifier::new(&descriptor)
        .map_err(|error| anyhow::anyhow!("cannot initialize local Ironwood verifier: {error:?}"))?;
    let genesis = build_genesis_v2(&descriptor, founder_coinbase, &verifier)
        .map_err(|error| anyhow::anyhow!("local Genesis proof verification failed: {error:?}"))?;
    let genesis_id = genesis.id;
    let genesis_state = genesis.state.clone();
    let descriptor_hex = hex::encode(descriptor.encode()
        .map_err(|error| anyhow::anyhow!("cannot encode local Genesis descriptor: {error:?}"))?);
    let header_hex = hex::encode(genesis.header.encode());
    let body_hex = hex::encode(genesis.body.encode()
        .map_err(|error| anyhow::anyhow!("cannot encode local Genesis body: {error:?}"))?);
    let genesis_hash_hex = hex::encode(genesis_id.as_bytes());
    let (genesis_record, genesis_changes) = genesis.into_storage_parts()
        .map_err(|error| anyhow::anyhow!("cannot construct local Genesis storage record: {error:?}"))?;

    let node1_key = identity::load_or_create(&data1)?;
    let node1_peer = node1_key.public().to_peer_id();
    let _node2_key = identity::load_or_create(&data2)?;
    write_secret_file(&data1.join("founder-testnet-key.hex"), &founder_secret)?;

    let config1 = config::NodeConfig {
        network_id: hex::encode(network_id.as_bytes()),
        magic: hex::encode(magic),
        genesis_hash: genesis_hash_hex.clone(),
        genesis_descriptor: descriptor_hex.clone(),
        genesis_header: header_hex.clone(),
        genesis_body: body_hex.clone(),
        protocol_version: 1,
        data_dir: data1.clone(),
        listen_on: vec![
            "/ip4/127.0.0.1/tcp/30333".to_owned(),
            "/ip4/127.0.0.1/udp/30334/quic-v1".to_owned(),
        ],
        bootstrap_peers: Vec::new(),
    };
    let config2 = config::NodeConfig {
        network_id: hex::encode(network_id.as_bytes()),
        magic: hex::encode(magic),
        genesis_hash: genesis_hash_hex.clone(),
        genesis_descriptor: descriptor_hex,
        genesis_header: header_hex,
        genesis_body: body_hex,
        protocol_version: 1,
        data_dir: data2.clone(),
        listen_on: vec![
            "/ip4/127.0.0.1/tcp/30335".to_owned(),
            "/ip4/127.0.0.1/udp/30336/quic-v1".to_owned(),
        ],
        bootstrap_peers: vec![format!("/ip4/127.0.0.1/tcp/30333/p2p/{node1_peer}")],
    };
    write_new_file(&config1_path, toml::to_string_pretty(&config1)?.as_bytes())?;
    write_new_file(&config2_path, toml::to_string_pretty(&config2)?.as_bytes())?;

    let store1 = ChainStore::open(data1.join("chain.redb"))?;
    store1.initialize_genesis(&genesis_record, &genesis_changes)?;
    let store2 = ChainStore::open(data2.join("chain.redb"))?;
    store2.initialize_genesis(&genesis_record, &genesis_changes)?;
    drop(store2);

    println!("Generating a real shielded miner coinbase proof and mining the first RandomX block...");
    let (pending_reward, reward_commitment) =
        prepare_local_testnet_coinbase_for_secret(
            &prover, founder_secret, INITIAL_MINER_SUBSIDY, &mut rng,
        ).map_err(|error| anyhow::anyhow!("cannot prepare local miner output: {error:?}"))?;
    let reward_proof = prover.prove_prepared_coinbase(
        pending_reward,
        network_id,
        descriptor_commitment,
        BlockHeight::new(1),
        INITIAL_MINER_SUBSIDY,
        &mut rng,
    ).map_err(|error| anyhow::anyhow!("cannot prove local miner reward: {error:?}"))?;
    let miner_coinbase = CoinbaseTransaction::new(
        network_id,
        BlockHeight::new(1),
        vec![reward_commitment],
        reward_proof,
    ).map_err(|error| anyhow::anyhow!("cannot construct local miner coinbase: {error:?}"))?;
    let body = BlockBody::new_with_coinbase(miner_coinbase, Vec::new())
        .map_err(|error| anyhow::anyhow!("cannot construct local block body: {error:?}"))?;
    let mut next_state = genesis_state;
    next_state.apply_issuance(INITIAL_MINER_SUBSIDY, MAXIMUM_SUPPLY)
        .map_err(|error| anyhow::anyhow!("local miner issuance rejected: {error:?}"))?;
    next_state.apply_coinbase_outputs(&[reward_commitment])
        .map_err(|error| anyhow::anyhow!("local miner output rejected: {error:?}"))?;
    // Release the large proving key before initializing the memory-heavy RandomX VM.
    drop(prover);
    let header = BlockHeader::new(
        network_id,
        BlockHeight::new(1),
        genesis_id,
        timestamp.saturating_add(120),
        body.transaction_root().map_err(|error| anyhow::anyhow!("cannot compute local transaction root: {error:?}"))?,
        next_state.state_commitment(),
        INITIAL_POW_TARGET,
        0,
    );
    let pow = RandomXEngine::new(&bootstrap_key)
        .map_err(|error| anyhow::anyhow!("cannot initialize local RandomX engine: {error:?}"))?;
    let mined = mine_header_with(header, &pow, 1_000_000)
        .map_err(|error| anyhow::anyhow!("local RandomX mining failed: {error:?}"))?
        .context("local RandomX miner exhausted one million nonce attempts")?;
    let outcome = validate_and_store_block_with_derived_context_v2(
        &store1,
        &mined.header,
        &body,
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        &descriptor,
        &pow,
        &verifier,
        &verifier,
    ).map_err(|error| anyhow::anyhow!("locally mined block failed full consensus validation: {error:?}"))?;
    if !outcome.activated {
        bail!("locally mined first block did not activate");
    }

    println!("Local HOREN testnet created with real Orchard proofs and one mined RandomX block.");
    println!("Genesis: {genesis_id}");
    println!("Node 1 config: {}", config1_path.display());
    println!("Node 2 config: {}", config2_path.display());
    println!("Node 1 peer: {node1_peer}");
    println!("Founder testnet key: {} (testnet only; do not reuse for production)", data1.join("founder-testnet-key.hex").display());
    println!("Start scripts/run-local-testnet.sh to launch both loopback nodes and verify Node 2 synchronization.");
    Ok(())
}

fn write_new_file(path: &Path, contents: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)
        .with_context(|| format!("refusing to overwrite {}", path.display()))?;
    file.write_all(contents)?;
    file.sync_all()?;
    Ok(())
}

fn write_secret_file(path: &Path, secret: &[u8; 32]) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path)
        .with_context(|| format!("refusing to overwrite local testnet key {}", path.display()))?;
    file.write_all(hex::encode(secret).as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let args = Args::parse();
    if args.init_config && args.create_local_testnet {\n        bail!("--init-config and --create-local-testnet are mutually exclusive");\n    }\n    if args.create_local_testnet {\n        create_local_testnet(&args.config)?;\n        return Ok(());\n    }\n    if args.init_config {
        config::write_template(&args.config)?;
        println!(
            "Wrote {}. Fill in the network identity, proof-verified Genesis descriptor, header and body before starting horend.",
            args.config.display()
        );
        return Ok(());
    }

    let config = config::NodeConfig::load(&args.config)?;
    runtime::run(config).await
}
