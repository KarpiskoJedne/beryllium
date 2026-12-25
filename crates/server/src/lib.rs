//! entry point, configuration, region and network orchestration

#![warn(rust_2018_idioms)]

pub mod auth;
pub mod combat;
pub mod config;
pub mod moderation;
pub mod modules;
pub mod physics;
pub mod plugins;
pub mod region;
pub mod status;
pub mod systems;
pub mod tick;
pub mod world;

pub use auth::{AuthMode, Authenticator, auth_mode_from_env};
pub use beryllium_storage::{
    Compression, Storage, StorageConfig, StorageError, StorageFormat, StorageHandle,
};
pub use combat::CombatSystem;
pub use config::ServerConfig;
pub use modules::{
    BanListModule, BlockLightingModule, ChatModule, CommandsModule, ContainerInventoryModule,
    DifficultyModule, GamemodeModule, Module, ModuleId, ModuleRegistry, ModuleSettings,
    NegotiationResult, PlayerInventoryModule, RespawnModule, SandGravelModule, ServerContext,
    SkyLightingModule,
};
pub use physics::PhysicsSystem;
pub use plugins::PluginRegistry;
pub use region::{
    RegionCluster, RegionConfig, RegionEvent, RegionHandle, RegionMessage, RegionMetrics,
};
pub use status::StatusResponse;
pub use systems::PhysicsResult;
pub use tick::{
    NetworkTickScratch, SPAWN_POSITION, run_sharded_tick, run_sharded_tick_with_scratch, run_tick,
    within_interest,
};
pub use world::{SPAWN_REGION, WorldState};

#[cfg(test)]
mod tests {
    #[test]
    fn server_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
