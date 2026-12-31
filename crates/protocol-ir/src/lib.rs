//! Engine-internal events and commands (version-agnostic).
//!
//! This IR sits between the wire protocol and the game engine. All
//! version-specific packet formats are translated into this canonical form
//! before being processed by gameplay systems.

#![warn(rust_2018_idioms)]

pub mod commands;
pub mod events;

pub use events::*;

/// Internal packet identifier used by the engine.
pub type InternalPacketId = u16;

/// Internal event that gameplay systems react to.
#[derive(Debug, Clone)]
pub enum InternalEvent {
    PlayerJoined {
        entity_id: beryllium_core::EntityId,
        position: [f64; 3],
    },
    PlayerLeft {
        entity_id: beryllium_core::EntityId,
    },
    PlayerMoved {
        entity_id: beryllium_core::EntityId,
        position: [f64; 3],
    },
    BlockChanged {
        x: i32,
        y: i32,
        z: i32,
        block_id: i32,
    },
    ChatMessage {
        entity_id: beryllium_core::EntityId,
        message: String,
    },
    KeepAlive {
        id: i32,
    },
}
