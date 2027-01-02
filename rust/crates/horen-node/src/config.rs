#![forbid(unsafe_code)]

use anyhow::{Context, Result, bail};
use horen_consensus::GenesisDescriptorV2;
use horen_network::{MAX_FRAME_PAYLOAD_BYTES, NetworkConfig};
use horen_primitives::{Hash32, NetworkId};
use libp2p::Multiaddr;
use serde::Deserialize;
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
# Canonical GenesisDescriptorV2::encode() bytes (122 bytes), hexadecimal.
genesis_descriptor = ""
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

#[derive(Debug, Deserialize)]
pub struct NodeConfig {
    pub network_id: String,
    pub magic: String,
    pub genesis_hash: String,
    pub genesis_descriptor: String,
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
            protocol_version: 1,
            data_dir: PathBuf::from("./node-data"),
            listen_on: default_listeners(),
            bootstrap_peers: vec![],
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_requires_exact_network_field_widths() {
        assert!(parse_hex::<16>("network_id", "01").is_err());
        assert_eq!(parse_hex::<4>("magic", "484f524e").unwrap(), *b"HORN");
    }
}
