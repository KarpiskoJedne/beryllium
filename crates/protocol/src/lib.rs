//! Packet serialization/deserialization, VarInt, compression, encryption.
//!
//! This crate is a facade that re-exports from `beryllium-protocol-core`
//! (low-level primitives), `beryllium-protocol-codec` (packet constants and
//! internal types), and `valence_protocol` (wire packet types and codecs
//! for Minecraft 26.4.1 / protocol 779).
//!
//! Multi-version support (ViaVersion / ViaBackwards) has been removed.
//! Only protocol 779 (Minecraft 26.4.1) is supported.

#![warn(rust_2018_idioms)]

pub use beryllium_protocol_codec::*;
pub use beryllium_protocol_core::*;
pub use beryllium_protocol_core::encryption::Cfb8;

pub use valence_protocol::{
    Decode, Encode, Packet, PacketDecoder, PacketEncoder, VarInt,
    decode::PacketFrame, CompressionThreshold, MAX_PACKET_SIZE, PROTOCOL_VERSION,
};
