#![forbid(unsafe_code)]

use anyhow::{Context, Result, bail};
use horen_consensus::{BlockHeader, GenesisDescriptorV2, HEADER_ENCODED_LEN};
use horen_network::{MAX_FRAME_PAYLOAD_BYTES, NetworkConfig};
use horen_validation::{build_genesis_v2, BlockBody, IronwoodConsensusVerifier};
use horen_primitives::{Hash32, NetworkId};
use libp2p::Multiaddr;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const CONFIG_TEMPLATE: &str = r#"# HOREN node configuration.
# Values below are deliberately blank: do not invent consensus/network parameters.
network_id = ""
magic = ""
genesis_hash = ""
# Canonical GenesisDescriptorV2::encode() bytes (124 bytes), hexadecimal.
genesis_descriptor = ""
# Canonical 170-byte Genesis header and canonical v2 body, hexadecimal.
genesis_header = ""
genesis_body = ""
protocol_version = 1

# Local durable node data. Keep this directory private and backed up.
data_dir = "./horen-data"

# TCP and QUIC listeners. Use loopback addresses for a local-only node.
listen_on = [
  "/ip4/0.0.0.0/tcp/30333",
  "/ip4/0.0.0.0/udp/30334/quic-v1",
]

# Optional bootstrap multiaddresses, including /p2p/<peer-id>.
bootstrap_peers = []
"#;

#[derive(Debug, Deserialize, Serialize)]
pub struct NodeConfig {
    pub network_id: String,
    pub magic: String,
    pub genesis_hash: String,
    pub genesis_descriptor: String,
    pub genesis_header: String,
    pub genesis_body: String,
    pub protocol_version: u16,
    pub data_dir: PathBuf,
    #[serde(default = "default_listeners")]
    pub listen_on: Vec<String>,
    #[serde(default)]
    pub bootstrap_peers: Vec<String>,
}

fn default_listeners() -> Vec<String> {
    vec![
        "/ip4/0.0.0.0/tcp/30333".to_owned(),
        "/ip4/0.0.0.0/udp/30334/quic-v1".to_owned(),
    ]
}

impl NodeConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("cannot read config {}", path.display()))?;
        let config: Self = toml::from_str(&raw)
            .with_context(|| format!("invalid TOML in {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<NetworkConfig> {
        let network_id = parse_hex::<16>("network_id", &self.network_id)?;
        let magic = parse_hex::<4>("magic", &self.magic)?;
        let genesis_hash = parse_hex::<32>("genesis_hash", &self.genesis_hash)?;
        let descriptor_bytes = hex::decode(&self.genesis_descriptor)
            .context("genesis_descriptor must be hexadecimal canonical descriptor bytes")?;
        if descriptor_bytes.is_empty() || descriptor_bytes.len() > 512 {
            bail!("genesis_descriptor must be between 1 and 512 bytes");
        }
        let genesis = GenesisDescriptorV2::decode(&descriptor_bytes)
            .map_err(|error| anyhow::anyhow!("invalid v2 genesis descriptor: {error:?}"))?;
        let configured_network_id = NetworkId::new(network_id);
        if genesis.network_id() != configured_network_id {
            bail!("genesis descriptor network_id does not match configured network_id");
        }

        let header_bytes = hex::decode(&self.genesis_header)
            .context("genesis_header must be hexadecimal canonical header bytes")?;
        if header_bytes.len() != HEADER_ENCODED_LEN {
            bail!("genesis_header must contain exactly {HEADER_ENCODED_LEN} bytes");
        }
        let header = BlockHeader::decode(&header_bytes)
            .map_err(|error| anyhow::anyhow!("invalid genesis header: {error:?}"))?;

        let body_bytes = hex::decode(&self.genesis_body)
            .context("genesis_body must be hexadecimal canonical body bytes")?;
        if body_bytes.len() > horen_validation::MAX_BLOCK_BODY_BYTES {
            bail!("genesis_body exceeds the maximum block body size");
        }
        let body = BlockBody::decode(&body_bytes)
            .map_err(|error| anyhow::anyhow!("invalid genesis body: {error:?}"))?;
        if body.encode().map_err(|error| anyhow::anyhow!("cannot re-encode genesis body: {error:?}"))? != body_bytes {
            bail!("genesis_body is not in canonical encoding");
        }
        let founder_coinbase = body.coinbase()
            .context("genesis body must contain the founder coinbase")?
            .clone();
        if !body.transactions().is_empty() {
            bail!("genesis body cannot contain ordinary transactions");
        }
        if founder_coinbase.network_id() != configured_network_id
            || founder_coinbase.height().get() != 0
            || founder_coinbase.output_commitments().len() != 1
            || founder_coinbase.output_commitments()[0] != genesis.founder_recipient_commitment()
        {
            bail!("genesis founder coinbase does not match the v2 descriptor");
        }

        // Startup verifies the real Ironwood proof. A structurally valid but
        // fake founder proof is never sufficient to initialize or join a chain.
        let proof_verifier = IronwoodConsensusVerifier::new(&genesis)
            .map_err(|error| anyhow::anyhow!("cannot initialize Ironwood verifier: {error:?}"))?;
        let built_genesis = build_genesis_v2(&genesis, founder_coinbase, &proof_verifier)
            .map_err(|error| anyhow::anyhow!("Genesis v2 cryptographic validation failed: {error:?}"))?;
        if built_genesis.id != Hash32::new(genesis_hash)
            || built_genesis.header.encode().as_slice() != header_bytes
            || built_genesis.body.encode()
                .map_err(|error| anyhow::anyhow!("cannot encode verified Genesis body: {error:?}"))? != body_bytes
        {
            bail!("configured genesis hash/header/body do not match the proof-verified deterministic Genesis v2");
        }

        let network = NetworkConfig::new(
            magic,
            NetworkId::new(network_id),
            Hash32::new(genesis_hash),
            self.protocol_version,
            MAX_FRAME_PAYLOAD_BYTES,
        )
        .map_err(|error| anyhow::anyhow!("invalid network configuration: {error:?}"))?;

        if self.listen_on.is_empty() {
            bail!("listen_on must contain at least one multiaddress");
        }
        let mut listeners = HashSet::new();
        for address in &self.listen_on {
            let parsed: Multiaddr = address
                .parse()
                .with_context(|| format!("invalid listen multiaddress: {address}"))?;
            if !listeners.insert(parsed.to_string()) {
                bail!("duplicate listen address: {address}");
            }
        }

        let mut bootstrap = HashSet::new();
        for address in &self.bootstrap_peers {
            let parsed: Multiaddr = address
                .parse()
                .with_context(|| format!("invalid bootstrap multiaddress: {address}"))?;
            if !bootstrap.insert(parsed.to_string()) {
                bail!("duplicate bootstrap address: {address}");
            }
        }

        if self.data_dir.as_os_str().is_empty() {
            bail!("data_dir cannot be empty");
        }
        Ok(network)
    }
}

fn parse_hex<const N: usize>(field: &str, value: &str) -> Result<[u8; N]> {
    let bytes =
        hex::decode(value).with_context(|| format!("{field} must be hexadecimal"))?;
    if bytes.len() != N {
        bail!(
            "{field} must contain exactly {} bytes ({} hex characters)",
            N,
            N * 2
        );
    }
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid {field} length"))
}

pub fn write_template(path: &Path) -> Result<()> {
    if path.exists() {
        bail!("refusing to overwrite existing config {}", path.display());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("cannot create config {}", path.display()))?;
    use std::io::Write;
    file.write_all(CONFIG_TEMPLATE.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_rejects_missing_consensus_identity() {
        let config = NodeConfig {
            network_id: String::new(),
            magic: String::new(),
            genesis_hash: String::new(),
            genesis_descriptor: String::new(),
            genesis_header: String::new(),
            genesis_body: String::new(),
            protocol_version: 1,
            data_dir: PathBuf::from("./node-data"),
            listen_on: default_listeners(),
            bootstrap_peers: vec![],
        };
        assert!(config.validate().is_err());
    }

    fn vector_config() -> NodeConfig {
        NodeConfig {
            network_id: "01010101010101010101010101010101".to_owned(),
            magic: "484f524e".to_owned(),
            genesis_hash: "7ba65afa4de1e7f904de6a893eae370410abd9401c28aabed169cb23b7073452".to_owned(),
            genesis_descriptor: "020001000101010101010101010101010101010100d2496b00000000000100000000000000000000000000000000000000000000000000000000000004040404040404040404040404040404040404040404040404040404040404040505050505050505050505050505050505050505050505050505050505050505".to_owned(),
            genesis_header: "0100010101010101010101010101010101010000000000000000000000000000000000000000000000000000000000000000000000000000000000d2496b00000000433f3197306da7365c83dc1d2d97f70cf74ca543b9992b1a1ec2723e859fc7ff4d966b87970c6a042b25400a26aaa19f1b597a255f83873744ae6415b7cd625600010000000000000000000000000000000000000000000000000000000000000000000000000000".to_owned(),
            genesis_body: "020044000000010001010101010101010101010101010101000000000000000001000400000005050505050505050505050505050505050505050505050505050505050505050102030400000000".to_owned(),
            protocol_version: 1,
            data_dir: PathBuf::from("./node-data"),
            listen_on: default_listeners(),
            bootstrap_peers: vec![],
        }
    }

    #[test]
    fn config_rejects_synthetic_genesis_vector_without_real_ironwood_proof() {
        let config = vector_config();
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_genesis_descriptor_with_wrong_network() {
        let mut config = vector_config();
        config.network_id = "02020202020202020202020202020202".to_owned();
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_requires_exact_network_field_widths() {
        assert!(parse_hex::<16>("network_id", "01").is_err());
        assert_eq!(parse_hex::<4>("magic", "484f524e").unwrap(), *b"HORN");
    }
}
