//! Engine-internal events (version-agnostic).

#![warn(rust_2018_idioms)]

use crate::InternalPacketId;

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

/// Internal command dispatched to gameplay systems.
#[derive(Debug, Clone)]
pub enum InternalCommand {
    SendPacket {
        packet_id: InternalPacketId,
        payload: Vec<u8>,
    },
    Disconnect {
        entity_id: beryllium_core::EntityId,
        reason: String,
    },
    ChangeBlock {
        x: i32,
        y: i32,
        z: i32,
        block_id: i32,
    },
    SpawnEntity {
        entity_id: beryllium_core::EntityId,
        entity_type: String,
        position: [f64; 3],
    },
    DespawnEntity {
        entity_id: beryllium_core::EntityId,
    },
}
