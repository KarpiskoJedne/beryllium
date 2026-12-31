//! Minimal Beryllium server example.
//!
//! Demonstrates the public builder API with offline-mode auth, default
//! registries, and a flat stone platform world.

use beryllium_framework::{BerylliumApp, ServerConfig};
use beryllium_registry::block_registry;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let config = ServerConfig {
        motd: "Beryllium Minimal Server".to_string(),
        max_players: 20,
        online_mode: false,
        port: 25565,
        ..ServerConfig::default()
    };

    info!("Starting Beryllium minimal server on port {}", config.port);

    let _app = BerylliumApp::new().config(config).build();

    let block_count = block_registry().len();
    info!("Block registry has {} entries", block_count);

    info!("Minimal server initialized. Use `cargo run --example minimal_server`.");
    warn!("Network listener not yet wired - this is a builder API demonstration.");

    Ok(())
}
