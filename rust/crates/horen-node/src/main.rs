#![forbid(unsafe_code)]

mod config;
mod identity;
mod runtime;

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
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

#[tokio::main]
async fn main() -> Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let args = Args::parse();
    if args.init_config {
        config::write_template(&args.config)?;
        println!(
            "Wrote {}. Fill in network_id, magic, genesis_hash and protocol_version before starting horend.",
            args.config.display()
        );
        return Ok(());
    }

    let config = config::NodeConfig::load(&args.config)?;
    runtime::run(config).await
}
