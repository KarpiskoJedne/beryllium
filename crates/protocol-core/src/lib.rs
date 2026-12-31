//! Low-level protocol primitives: VarInt/VarLong, framing, flate2 compression,
//! AES-128-CFB8 encryption, NBT codec.
//!
//! Zero runtime JSON parsing in hot paths.

#![warn(rust_2018_idioms)]

pub mod compression;
pub mod encryption;
pub mod framing;
pub mod nbt;
pub mod varint;

pub use compression::{COMPRESSION_DISABLED, compress, decompress};
pub use encryption::Cfb8;
pub use framing::{PacketFrame, read_frame, write_frame};
pub use nbt::NbtError;
pub use nbt::NbtTag;
pub use varint::{read_varint, read_varint_advance, varint_len, write_varint};
