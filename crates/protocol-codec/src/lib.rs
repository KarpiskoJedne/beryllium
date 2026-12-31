//! Packet definitions and codecs for Minecraft 26.4.1 (protocol 779).
//! Uses valence_protocol for all packet encoding/decoding.
//! Multi-version support (ViaVersion/ViaBackwards) has been removed.

#![warn(rust_2018_idioms)]

pub mod packets;
pub mod registry;

pub use packets::*;
pub use registry::*;
