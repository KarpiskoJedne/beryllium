//! Packet serialization/deserialization, VarInt, compression, encryption, version translation.

#![warn(rust_2018_idioms)]

pub mod framing;
pub mod packets;
pub mod translation;
pub mod translator;
pub mod varint;
pub mod version_registry;

pub use framing::{PacketFrame, read_frame, write_frame};
pub use translation::{ProtocolTranslatorManager, TranslationResult};
pub use translator::game_profile::{GameProfile, GameProfileProperty};
pub use translator::{detect_protocol_version, register_all, to_client, to_internal};
pub use varint::{read_varint, varint_len, write_varint};
pub use version_registry::{ProtocolVersion, ProtocolVersionRegistry};

#[cfg(test)]
mod tests {
    #[test]
    fn protocol_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
