//! Protocol translation layer for Beryllium.
//!
//! Translates packets between different Minecraft protocol versions.
//! The internal representation is always protocol 774 (Minecraft 1.21.11).
//! Clients connecting with any version from 393 (1.13) to 779 (26.4.1)
//! have their packets translated to/from the internal format.

use crate::version_registry::ProtocolVersion;
use bytes::BytesMut;

/// Result of translating a packet.
#[derive(Debug, Clone)]
pub enum TranslationResult {
    /// Successfully translated to internal format.
    Internal(BytesMut),
    /// Successfully translated to client format.
    Client(BytesMut),
    /// Translation failed (malformed packet, unknown packet type, etc.).
    Error(String),
}

/// Trait for translating packets between a specific protocol version
/// and the internal protocol (774).
///
/// Implement this trait for each Minecraft protocol version that needs
/// special handling. For versions that are identical to 1.21.11,
/// the default implementation passes packets through unchanged.
pub trait ProtocolTranslator: Send + Sync {
    /// The protocol version this translator handles.
    fn version(&self) -> ProtocolVersion;

    /// Decode a clientbound packet from client format to internal format.
    /// Returns the translated payload bytes, or an error if the packet
    /// cannot be translated.
    fn decode_clientbound(&self, payload: &[u8]) -> TranslationResult;

    /// Encode a clientbound packet from internal format to client format.
    fn encode_clientbound(&self, payload: &[u8]) -> TranslationResult;

    /// Decode a serverbound packet from client format to internal format.
    fn decode_serverbound(&self, payload: &[u8]) -> TranslationResult;

    /// Encode a serverbound packet from internal format to client format.
    fn encode_serverbound(&self, payload: &[u8]) -> TranslationResult;
}

/// Translator for the internal protocol version (774 = 1.21.11).
/// Passes packets through unchanged since this is the internal format.
#[derive(Debug)]
pub struct InternalTranslator {
    version: ProtocolVersion,
}

impl InternalTranslator {
    pub fn new(version: ProtocolVersion) -> Self {
        Self { version }
    }
}

impl ProtocolTranslator for InternalTranslator {
    fn version(&self) -> ProtocolVersion {
        self.version
    }

    fn decode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Internal(BytesMut::from(payload))
    }

    fn encode_clientbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Client(BytesMut::from(payload))
    }

    fn decode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Internal(BytesMut::from(payload))
    }

    fn encode_serverbound(&self, payload: &[u8]) -> TranslationResult {
        TranslationResult::Client(BytesMut::from(payload))
    }
}

/// Main protocol translator manager.
/// Holds translators for all supported protocol versions and routes
/// packets through the appropriate translator based on protocol version.
pub struct ProtocolTranslatorManager {
    /// Map from protocol version to translator.
    translators: std::collections::HashMap<ProtocolVersion, Box<dyn ProtocolTranslator>>,
    /// Internal protocol version.
    internal_version: ProtocolVersion,
}

impl ProtocolTranslatorManager {
    /// Create a new protocol translator manager with all supported versions.
    pub fn new() -> Self {
        let mut translators: std::collections::HashMap<
            ProtocolVersion,
            Box<dyn ProtocolTranslator>,
        > = std::collections::HashMap::new();

        // Register the internal (identity) translator for 1.21.11
        let internal = InternalTranslator::new(774);
        translators.insert(774, Box::new(internal));

        Self {
            translators,
            internal_version: 774,
        }
    }

    /// Translate a clientbound packet from client version to internal format.
    pub fn decode_clientbound(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> TranslationResult {
        match self.translators.get(&protocol_version) {
            Some(translator) => translator.decode_clientbound(payload),
            None => TranslationResult::Error(format!(
                "Unsupported protocol version: {}",
                protocol_version
            )),
        }
    }

    /// Encode a clientbound packet from internal format to client version.
    pub fn encode_clientbound(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> TranslationResult {
        match self.translators.get(&protocol_version) {
            Some(translator) => translator.encode_clientbound(payload),
            None => TranslationResult::Error(format!(
                "Unsupported protocol version: {}",
                protocol_version
            )),
        }
    }

    /// Translate a serverbound packet from client version to internal format.
    pub fn decode_serverbound(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> TranslationResult {
        match self.translators.get(&protocol_version) {
            Some(translator) => translator.decode_serverbound(payload),
            None => TranslationResult::Error(format!(
                "Unsupported protocol version: {}",
                protocol_version
            )),
        }
    }

    /// Encode a serverbound packet from internal format to client version.
    pub fn encode_serverbound(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> TranslationResult {
        match self.translators.get(&protocol_version) {
            Some(translator) => translator.encode_serverbound(payload),
            None => TranslationResult::Error(format!(
                "Unsupported protocol version: {}",
                protocol_version
            )),
        }
    }

    /// Register (or replace) the translator for a protocol version.
    pub fn register_translator(
        &mut self,
        version: ProtocolVersion,
        translator: Box<dyn ProtocolTranslator>,
    ) {
        self.translators.insert(version, translator);
    }

    /// Check if a protocol version is supported.
    pub fn is_supported(&self, version: ProtocolVersion) -> bool {
        self.translators.contains_key(&version)
    }

    /// Get the internal protocol version.
    pub fn internal_version(&self) -> ProtocolVersion {
        self.internal_version
    }
}

impl Default for ProtocolTranslatorManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_translator_passthrough() {
        let translator = InternalTranslator::new(774);
        let payload: Vec<u8> = vec![1, 2, 3, 4, 5];
        let result = translator.decode_clientbound(&payload);
        assert!(matches!(
            result,
            TranslationResult::Internal(ref b) if b.as_ref() == payload.as_slice()
        ));

        let result = translator.encode_clientbound(&payload);
        assert!(matches!(
            result,
            TranslationResult::Client(ref b) if b.as_ref() == payload.as_slice()
        ));

        let result = translator.decode_serverbound(&payload);
        assert!(matches!(
            result,
            TranslationResult::Internal(ref b) if b.as_ref() == payload.as_slice()
        ));

        let result = translator.encode_serverbound(&payload);
        assert!(matches!(
            result,
            TranslationResult::Client(ref b) if b.as_ref() == payload.as_slice()
        ));
    }

    #[test]
    fn manager_default_has_internal_translator() {
        let manager = ProtocolTranslatorManager::new();
        assert!(manager.is_supported(774));
        assert!(!manager.is_supported(763)); // Not yet implemented
    }
}
