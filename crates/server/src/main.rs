//! Beryllium Minecraft server entry point.
//!
//! Phase 0: minimal binary that starts tokio and prints config.
//! Subsequent phases add networking, world, entities, storage.

use beryllium_core::tick::TickRate;
use beryllium_server::ServerConfig;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = ServerConfig::default();
    let tick_rate = TickRate::default();

    tracing::info!(
        "Beryllium server starting — bind {}:{}, max_players {}, view_distance {}, tick {} tps",
        config.bind_address,
        config.port,
        config.max_players,
        config.view_distance,
        tick_rate.ticks_per_second
    );

    // Phase 1+ will bind the TCP listener and run the tick loop here.
    tracing::info!("Beryllium server initialized (Phase 0 complete).");
    tokio::signal::ctrl_c().await?;
    tracing::info!("Shutting down.");
    Ok(())
}
