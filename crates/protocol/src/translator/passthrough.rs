//! Passthrough (identity) translator for wire-compatible versions.

use crate::translation::{ProtocolTranslator, TranslationResult};
use crate::version_registry::ProtocolVersion;

/// Translator that passes packets through unchanged.
///
/// Used for protocol versions that are wire-compatible with the internal
/// version (774 = 1.21.11) and for any version without a dedicated codec.
#[derive(Debug, Clone, Copy)]
pub struct PassthroughTranslator {
    version: ProtocolVersion,
}

impl PassthroughTranslator {
    pub fn new(version: ProtocolVersion) -> Self {
        Self { version }
    }
}

impl ProtocolTranslator for PassthroughTranslator {
    fn version(&self) -> ProtocolVersion {
        self.version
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
