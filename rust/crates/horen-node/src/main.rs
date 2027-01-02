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
use horen_primitives::{Amount, BlockHeight, NetworkId};
use horen_protocol::{CoinbaseTransaction, ShieldedTransaction};
use horen_shielded::{
    bundle_public_effects, create_local_testnet_founder, decode_ironwood_bundle,
    decrypt_ironwood_outputs, new_ironwood_transaction_builder_at, note_value_from_amount,
    orchard_tree_witness, prepare_local_testnet_coinbase_for_secret,
    testnet_full_viewing_key, testnet_incoming_viewing_key, testnet_spend_authorizing_key,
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

    /// Write a configuration template and exit.
    #[arg(long)]
    init_config: bool,

    /// Generate a real-proof, two-node loopback testnet and mine its first blocks.
    #[arg(long)]
    create_local_testnet: bool,

    /// Fully revalidate the configured local canonical chain and its shielded proofs.
    #[arg(long)]
    verify_chain: bool,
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
    let marker_path = parent.join(format!(".{stem}.local-testnet-ready"));
    if config1_path.exists() || config2_path.exists() || marker_path.exists() {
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
    let founder_proof_bytes = prover.prove_prepared_coinbase(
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
        founder_proof_bytes.clone(),
    ).map_err(|error| anyhow::anyhow!("cannot construct local Genesis coinbase: {error:?}"))?;
    let verifier = IronwoodConsensusVerifier::new(&descriptor)
        .map_err(|error| anyhow::anyhow!("cannot initialize local Ironwood verifier: {error:?}"))?;
    let genesis = build_genesis_v2(&descriptor, founder_coinbase, &verifier)
        .map_err(|error| anyhow::anyhow!("local Genesis proof verification failed: {error:?}"))?;
    drop(verifier);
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
    let (pending_reward1, reward_commitment1) =
        prepare_local_testnet_coinbase_for_secret(
            &prover, founder_secret, INITIAL_MINER_SUBSIDY, &mut rng,
        ).map_err(|error| anyhow::anyhow!("cannot prepare height-one miner output: {error:?}"))?;
    let reward_proof1 = prover.prove_prepared_coinbase(
        pending_reward1,
        network_id,
        descriptor_commitment,
        BlockHeight::new(1),
        INITIAL_MINER_SUBSIDY,
        &mut rng,
    ).map_err(|error| anyhow::anyhow!("cannot prove height-one miner reward: {error:?}"))?;
    let miner_coinbase1 = CoinbaseTransaction::new(
        network_id,
        BlockHeight::new(1),
        vec![reward_commitment1],
        reward_proof1,
    ).map_err(|error| anyhow::anyhow!("cannot construct height-one coinbase: {error:?}"))?;
    let body1 = BlockBody::new_with_coinbase(miner_coinbase1, Vec::new())
        .map_err(|error| anyhow::anyhow!("cannot construct height-one body: {error:?}"))?;
    let mut state_after_block1 = genesis_state;
    state_after_block1.apply_issuance(INITIAL_MINER_SUBSIDY, MAXIMUM_SUPPLY)
        .map_err(|error| anyhow::anyhow!("height-one issuance rejected: {error:?}"))?;
    state_after_block1.apply_coinbase_outputs(&[reward_commitment1])
        .map_err(|error| anyhow::anyhow!("height-one miner output rejected: {error:?}"))?;

    // Build a real private transfer from the immediately spendable Genesis
    // founder note. Its anchor is the parent state after height one.
    let fvk = testnet_full_viewing_key(founder_secret)
        .context("local testnet founder key cannot be decoded")?;
    let ivk = testnet_incoming_viewing_key(founder_secret)
        .context("local testnet incoming viewing key cannot be derived")?;
    let founder_notes = decrypt_ironwood_outputs(&founder_proof_bytes, &[ivk])
        .map_err(|error| anyhow::anyhow!("cannot scan local Genesis founder note: {error:?}"))?;
    let founder_note = founder_notes.first()
        .context("local founder proof did not decrypt to a founder note")?
        .note.clone();
    let founder_address = founder_notes[0].recipient.clone();
    let founder_position = state_after_block1.note_position(&founder_commitment)
        .context("Genesis founder commitment is missing from the Orchard tree")?;
    let founder_witness = orchard_tree_witness(
        state_after_block1.note_commitments(), founder_position,
    ).map_err(|error| anyhow::anyhow!("cannot construct founder Orchard witness: {error:?}"))?;
    let fee = Amount::from_units(1_000);
    let transfer_amount = Amount::from_units(
        FOUNDER_ALLOCATION.units().checked_sub(fee.units())
            .context("local private transfer fee exceeds founder allocation")?,
    );
    let mut transaction_builder = new_ironwood_transaction_builder_at(
        state_after_block1.orchard_anchor(),
    ).map_err(|error| anyhow::anyhow!("cannot initialize private transaction builder: {error:?}"))?;
    transaction_builder.add_spend(fvk, founder_note, founder_witness)
        .map_err(|error| anyhow::anyhow!("cannot add founder note spend: {error:?}"))?;
    transaction_builder.add_output(
        None,
        founder_address,
        note_value_from_amount(transfer_amount)
            .map_err(|error| anyhow::anyhow!("private transfer amount is invalid: {error:?}"))?,
        [0u8; 512],
    ).map_err(|error| anyhow::anyhow!("cannot add private transfer output: {error:?}"))?;
    let ask = testnet_spend_authorizing_key(founder_secret)
        .context("local testnet spend authorizing key cannot be derived")?;
    let private_proof = prover.prove_transaction(
        transaction_builder,
        network_id,
        descriptor_commitment,
        BlockHeight::new(100),
        &[ask],
        &mut rng,
    ).map_err(|error| anyhow::anyhow!("cannot generate local private transaction proof: {error:?}"))?
        .context("local private transaction builder produced no bundle")?;
    let private_bundle = decode_ironwood_bundle(&private_proof)
        .map_err(|error| anyhow::anyhow!("generated private transaction bundle is invalid: {error:?}"))?;
    let (private_nullifiers, private_outputs) = bundle_public_effects(&private_bundle);
    let private_transaction = ShieldedTransaction::new(
        network_id,
        BlockHeight::new(100),
        fee,
        private_nullifiers,
        private_outputs,
        private_proof,
    ).map_err(|error| anyhow::anyhow!("cannot construct local private transaction envelope: {error:?}"))?;

    let miner_claim2 = Amount::from_units(
        INITIAL_MINER_SUBSIDY.units().checked_add(fee.units())
            .context("height-two miner claim overflow")?,
    );
    let (pending_reward2, reward_commitment2) =
        prepare_local_testnet_coinbase_for_secret(
            &prover, founder_secret, miner_claim2, &mut rng,
        ).map_err(|error| anyhow::anyhow!("cannot prepare height-two miner output: {error:?}"))?;
    let reward_proof2 = prover.prove_prepared_coinbase(
        pending_reward2,
        network_id,
        descriptor_commitment,
        BlockHeight::new(2),
        miner_claim2,
        &mut rng,
    ).map_err(|error| anyhow::anyhow!("cannot prove height-two miner reward: {error:?}"))?;
    let miner_coinbase2 = CoinbaseTransaction::new(
        network_id,
        BlockHeight::new(2),
        vec![reward_commitment2],
        reward_proof2,
    ).map_err(|error| anyhow::anyhow!("cannot construct height-two coinbase: {error:?}"))?;
    let body2 = BlockBody::new_with_coinbase(miner_coinbase2, vec![private_transaction.clone()])
        .map_err(|error| anyhow::anyhow!("cannot construct height-two body: {error:?}"))?;
    let mut state_after_block2 = state_after_block1.clone();
    state_after_block2.apply_issuance(INITIAL_MINER_SUBSIDY, MAXIMUM_SUPPLY)
        .map_err(|error| anyhow::anyhow!("height-two issuance rejected: {error:?}"))?;
    state_after_block2.apply_coinbase_outputs(&[reward_commitment2])
        .map_err(|error| anyhow::anyhow!("height-two miner output rejected: {error:?}"))?;

    let header1 = BlockHeader::new(
        network_id,
        BlockHeight::new(1),
        genesis_id,
        timestamp.saturating_add(120),
        body1.transaction_root().map_err(|error| anyhow::anyhow!("cannot compute height-one transaction root: {error:?}"))?,
        state_after_block1.state_commitment(),
        INITIAL_POW_TARGET,
        0,
    );
    let header2_timestamp = timestamp.saturating_add(240);
    let body2_root = body2.transaction_root()
        .map_err(|error| anyhow::anyhow!("cannot compute height-two transaction root: {error:?}"))?;
    // Release the proving key before rebuilding the verifier and RandomX VM.
    drop(prover);
    let verifier = IronwoodConsensusVerifier::new(&descriptor)
        .map_err(|error| anyhow::anyhow!("cannot initialize local Ironwood verifier after proving: {error:?}"))?;
    state_after_block2.apply_transaction(
        &private_transaction,
        network_id,
        BlockHeight::new(2),
        state_after_block1.orchard_anchor(),
        &verifier,
    ).map_err(|error| anyhow::anyhow!("local private transaction state transition rejected: {error:?}"))?;
    let state2_root = state_after_block2.state_commitment();
    println!("Mining two RandomX blocks; height two contains a real Orchard private transfer...");
    let pow = RandomXEngine::new(&bootstrap_key)
        .map_err(|error| anyhow::anyhow!("cannot initialize local RandomX engine: {error:?}"))?;
    let mined1 = mine_header_with(header1, &pow, 1_000_000)
        .map_err(|error| anyhow::anyhow!("height-one RandomX mining failed: {error:?}"))?
        .context("height-one RandomX miner exhausted one million nonce attempts")?;
    let outcome1 = validate_and_store_block_with_derived_context_v2(
        &store1,
        &mined1.header,
        &body1,
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        &descriptor,
        &pow,
        &verifier,
        &verifier,
    ).map_err(|error| anyhow::anyhow!("height-one block failed full consensus validation: {error:?}"))?;
    if !outcome1.activated {
        bail!("locally mined height-one block did not activate");
    }

    let header2 = BlockHeader::new(
        network_id,
        BlockHeight::new(2),
        outcome1.hash,
        header2_timestamp,
        body2_root,
        state2_root,
        INITIAL_POW_TARGET,
        0,
    );
    let mined2 = mine_header_with(header2, &pow, 1_000_000)
        .map_err(|error| anyhow::anyhow!("height-two RandomX mining failed: {error:?}"))?
        .context("height-two RandomX miner exhausted one million nonce attempts")?;
    let outcome2 = validate_and_store_block_with_derived_context_v2(
        &store1,
        &mined2.header,
        &body2,
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        &descriptor,
        &pow,
        &verifier,
        &verifier,
    ).map_err(|error| anyhow::anyhow!("height-two shielded block failed full consensus validation: {error:?}"))?;
    if !outcome2.activated {
        bail!("locally mined height-two shielded block did not activate");
    }
    let marker = format!("genesis={genesis_hash_hex}\nheight=2\ntip={}\n", hex::encode(outcome2.hash.as_bytes()));
    write_new_file(&marker_path, marker.as_bytes())?;

    println!("Local HOREN testnet created with a real Orchard Genesis, two RandomX blocks, and a private transfer in height two.");
    println!("Genesis: {genesis_hash_hex}");
    println!("Node 1 config: {}", config1_path.display());
    println!("Node 2 config: {}", config2_path.display());
    println!("Ready marker: {}", marker_path.display());
    println!("Node 1 peer: {node1_peer}");
    println!("Founder testnet key: {} (testnet only; do not reuse for production)", data1.join("founder-testnet-key.hex").display());
    println!("Start scripts/run-local-testnet.sh to launch both loopback nodes, sync both blocks, and verify Node 2.");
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
    if args.init_config && (args.create_local_testnet || args.verify_chain) {
        bail!("--init-config and --create-local-testnet are mutually exclusive");
    }
    if args.create_local_testnet && args.verify_chain {
        bail!("--create-local-testnet and --verify-chain are mutually exclusive");
    }
    if args.create_local_testnet {
        create_local_testnet(&args.config)?;
        return Ok(());
    }
    if args.init_config {
        config::write_template(&args.config)?;
        println!(
            "Wrote {}. Fill in the network identity, proof-verified Genesis descriptor, header and body before starting horend.",
            args.config.display()
        );
        return Ok(());
    }

    let config = config::NodeConfig::load(&args.config)?;
    if args.verify_chain {
        runtime::verify_chain(config)?;
        return Ok(());
    }
    runtime::run(config).await
}
