//! Module system for Beryllium.
//!
//! Every vanilla mechanic is its own independently toggleable module.
//! Modules are enabled programmatically (Minestom-style) via `.module()`
//! calls in the user's `main.rs`. Configuration (`beryllium.toml`) is
//! limited to chunks and world settings only.
//!
//! Disabled modules cost zero CPU/RAM at runtime — they are never
//! instantiated and never tick. Hot-reload is supported at runtime.

pub mod banlist;
pub mod blocks;
pub mod catalog;
pub mod chat;
pub mod commands;
pub mod config;
pub mod core;
pub mod gameplay;
pub mod inventory;
pub mod lighting;
pub mod mob;
pub mod system_activation_range;
pub mod system_block_break;
pub mod system_block_falling;
pub mod system_block_fire;
pub mod system_block_place;
pub mod system_block_water_lava;
pub mod system_brewing;
pub mod system_chat;
pub mod system_commands;
pub mod system_death;
pub mod system_difficulty;
pub mod system_enchanting;
pub mod system_entities;
pub mod system_gamemode;
pub mod system_inventory_container;
pub mod system_inventory_player;
pub mod system_lighting;
pub mod system_pathfinding;
pub mod system_physics;
pub mod system_raids;
pub mod system_respawn;
pub mod system_tick_spreading;
pub mod system_time;
pub mod system_trading;
pub mod system_villages;
pub mod system_weather;
pub mod vanilla;
pub mod vanilla_data;

pub use banlist::BanListModule;
pub use blocks::{FireModule, FluidModule, SandGravelModule};
pub use chat::ChatModule;
pub use commands::CommandsModule;
pub use core::{
    Module, ModuleId, ModuleRegistry, ModuleSettings, NegotiationResult, ServerContext,
};
pub use gameplay::{DifficultyModule, GamemodeModule, RespawnModule};
pub use inventory::{ContainerInventoryModule, PlayerInventoryModule};
pub use lighting::{BlockLightingModule, SkyLightingModule};
pub use mob::*;
pub use system_activation_range::SystemActivationRangeModule;
pub use system_block_break::SystemBlockBreakModule;
pub use system_block_falling::SystemBlockFallingModule;
pub use system_block_fire::SystemBlockFireModule;
pub use system_block_place::SystemBlockPlaceModule;
pub use system_block_water_lava::SystemBlockWaterLavaModule;
pub use system_brewing::SystemBrewingModule;
pub use system_chat::SystemChatModule;
pub use system_commands::SystemCommandsModule;
pub use system_death::SystemDeathModule;
pub use system_difficulty::SystemDifficultyModule;
pub use system_enchanting::SystemEnchantingModule;
pub use system_entities::SystemEntitiesModule;
pub use system_gamemode::SystemGamemodeModule;
pub use system_inventory_container::SystemInventoryContainerModule;
pub use system_inventory_player::SystemInventoryPlayerModule;
pub use system_lighting::SystemLightingModule;
pub use system_pathfinding::SystemPathfindingModule;
pub use system_physics::SystemPhysicsModule;
pub use system_raids::SystemRaidsModule;
pub use system_respawn::SystemRespawnModule;
pub use system_tick_spreading::SystemTickSpreadingModule;
pub use system_time::SystemTimeModule;
pub use system_trading::SystemTradingModule;
pub use system_villages::SystemVillagesModule;
pub use system_weather::SystemWeatherModule;
