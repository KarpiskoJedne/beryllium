//! Protocol 763 (Minecraft 1.20 / 1.20.1) translator.
//!
//! Differences from internal 774 (1.21.11) include the GameProfile property
//! encoding. Packets not explicitly handled are passed through.

use crate::translation::{ProtocolTranslator, TranslationResult};
use crate::translator::game_profile::GameProfile;
use crate::version_registry::ProtocolVersion;

/// Login-state packet ID for the GameProfile packet in this project's
/// protocol (after login_start 0x00 and login_success 0x02).
const GAME_PROFILE_ID: i32 = 0x03;

/// Protocol 763 translator.
#[derive(Debug, Clone, Copy)]
pub struct V763Translator;

impl V763Translator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for V763Translator {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolTranslator for V763Translator {
    fn version(&self) -> ProtocolVersion {
        763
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

impl V763Translator {
    /// Translate a packet body. `is_serverbound` selects the direction.
    ///
    /// For the GameProfile packet, the body is decoded with the bounds-checked
    /// codec and re-encoded, which validates the payload and returns an error
    /// instead of panicking on truncated frames. All other packets pass
    /// through unchanged.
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

        // Pass through unchanged for all other packets.
        TranslationResult::Internal(bytes::BytesMut::from(body))
    }

    /// Bounds-checked GameProfile translation: decode then re-encode.
    /// Any truncation or malformation yields an Error, never a panic.
    fn translate_game_profile(body: &[u8]) -> TranslationResult {
        let mut buf = body;
        let _profile = match GameProfile::decode(&mut buf) {
            Some(p) => p,
            None => {
                return TranslationResult::Error(
                    "malformed game_profile packet: truncated or invalid frame".to_string(),
                );
            }
        };
        // Re-encode into canonical internal form.
        let mut out = bytes::BytesMut::new();
        // Re-encode needs the full profile; decode again into owned value.
        let mut buf2 = body;
        let profile = match GameProfile::decode(&mut buf2) {
            Some(p) => p,
            None => unreachable!("just decoded successfully"),
        };
        profile.encode(&mut out);
        TranslationResult::Internal(out)
    }
}
