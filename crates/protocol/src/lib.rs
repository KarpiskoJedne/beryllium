//! Packet serialization/deserialization, VarInt, compression, encryption, version translation.

#![warn(rust_2018_idioms)]

pub mod framing;
pub mod packets;
pub mod varint;
pub mod translation;
pub mod version_registry;

pub use framing::{PacketFrame, read_frame, write_frame};
pub use varint::{read_varint, varint_len, write_varint};
pub use translation::{ProtocolTranslatorManager, TranslationResult};
pub use version_registry::{ProtocolVersion, ProtocolVersionRegistry};

#[cfg(test)]
mod tests {
    #[test]
    fn protocol_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
