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
pub mod chat;
pub mod commands;
pub mod core;
pub mod gameplay;
pub mod inventory;
pub mod lighting;

pub use banlist::BanListModule;
pub use blocks::{SandGravelModule, FluidModule, FireModule};
pub use chat::ChatModule;
pub use commands::CommandsModule;
pub use core::{Module, ModuleId, ModuleRegistry, ModuleSettings, NegotiationResult, ServerContext};
pub use gameplay::{DifficultyModule, GamemodeModule, RespawnModule};
pub use inventory::{ContainerInventoryModule, PlayerInventoryModule};
pub use lighting::{BlockLightingModule, SkyLightingModule};