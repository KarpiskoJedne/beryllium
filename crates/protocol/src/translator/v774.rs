//! Internal protocol version (774 = 1.21.11) translator.
//! Passes packets through unchanged since this is the internal format.

use crate::translation::{ProtocolTranslator, TranslationResult};
use crate::version_registry::ProtocolVersion;

/// The internal protocol version translator (identity).
#[derive(Debug, Clone, Copy)]
pub struct V774Translator;

impl V774Translator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for V774Translator {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolTranslator for V774Translator {
    fn version(&self) -> ProtocolVersion {
        774
    }

    fn decode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Internal(bytes::BytesMut::from(payload))
    }

    fn encode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Client(bytes::BytesMut::from(payload))
    }

    fn decode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Internal(bytes::BytesMut::from(payload))
    }

    fn encode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Client(bytes::BytesMut::from(payload))
    }
}
