//! Gameplay: combat, inventory/containers, crafting, redstone, fluids,
//! ticks, status effects.

#![warn(rust_2018_idioms)]

pub mod combat;
pub mod crafting;
pub mod effects;
pub mod fluids;
pub mod inventory;
pub mod redstone;

pub use combat::CombatSystem;
pub use crafting::CraftingSystem;
pub use effects::StatusEffectSystem;
pub use fluids::FluidSystem;
pub use inventory::{Container, ContainerManager, ContainerClick, ContainerType};
pub use redstone::RedstoneSystem;
