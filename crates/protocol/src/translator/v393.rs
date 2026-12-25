//! Protocol 393 (Minecraft 1.13) translator.
//!
//! The oldest supported protocol. 1.13 differs from 1.21.11 in packet IDs
//! and field layouts. Packets not explicitly handled are passed through;
//! the GameProfile packet is decoded bounds-checked so malformed frames
//! yield an error instead of a panic.

use crate::translation::{ProtocolTranslator, TranslationResult};
use crate::translator::game_profile::GameProfile;
use crate::version_registry::ProtocolVersion;

/// Login-state packet ID for the GameProfile packet.
const GAME_PROFILE_ID: i32 = 0x03;

/// Protocol 393 translator.
#[derive(Debug, Clone, Copy)]
pub struct V393Translator;

impl V393Translator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for V393Translator {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolTranslator for V393Translator {
    fn version(&self) -> ProtocolVersion {
        393
    }

    fn decode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        Self::translate_body(payload, true)
    }

    fn encode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        Self::translate_body(payload, false)
    }

    fn decode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        Self::translate_body(payload, true)
    }

    fn encode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        Self::translate_body(payload, false)
    }
}

impl V393Translator {
    fn translate_body(payload: &[u8], _is_serverbound: bool) -> TranslationResult {
        let (packet_id, body) = match crate::translator::split_packet_id(payload) {
            Some(pair) => pair,
            None => {
                return TranslationResult::Error("failed to read packet id".to_string());
            }
        };

        if packet_id == GAME_PROFILE_ID {
            return Self::translate_game_profile(body);
        }

        TranslationResult::Internal(bytes::BytesMut::from(body))
    }

    fn translate_game_profile(body: &[u8]) -> TranslationResult {
        let mut buf = body;
        let profile = match GameProfile::decode(&mut buf) {
            Some(p) => p,
            None => {
                return TranslationResult::Error(
                    "malformed game_profile packet: truncated or invalid frame".to_string(),
                );
            }
        };
        let mut out = bytes::BytesMut::new();
        profile.encode(&mut out);
        TranslationResult::Internal(out)
    }
}
