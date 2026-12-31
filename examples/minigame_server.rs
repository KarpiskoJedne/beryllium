//! Minigame server example.
//!
//! Demonstrates the plugin/module system with a custom minigame module.

use beryllium_framework::{
    BerylliumApp, NegotiationResult, Plugin, PluginManifest, ServerConfig,
    plugins::{BoxedCommandHandler, Command},
};
use beryllium_registry::block_registry;
use tracing::{info, warn};

struct MinigamePlugin;

impl Plugin for MinigamePlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            name: "minigame".to_string(),
            version: "0.1.0".to_string(),
            min_api_version: 1,
            dependencies: vec![],
            capabilities: vec![],
        }
    }

    fn on_load(&mut self) -> NegotiationResult {
        info!("Minigame plugin loaded");
        NegotiationResult::Compatible
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "minigame".to_string(),
            description: "Start a minigame".to_string(),
            handler: BoxedCommandHandler::new(Box::new(|_args| "Minigame started!".to_string())),
        }]
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let config = ServerConfig {
        motd: "Beryllium Minigame Server".to_string(),
        max_players: 10,
        online_mode: false,
        port: 25565,
        ..ServerConfig::default()
    };

    info!("Starting Beryllium minigame server on port {}", config.port);

    info!("Block registry has {} entries", block_registry().len());

    let plugin = MinigamePlugin;
    let commands = plugin.commands();
    let _ = plugin;
    info!(
        "Registered {} commands: {:?}",
        commands.len(),
        commands.iter().map(|c| c.name.as_str()).collect::<Vec<_>>()
    );

    let _app = BerylliumApp::new().config(config).build();

    warn!("Minigame plugin system demonstrated. Full networking not yet wired.");
    Ok(())
}
