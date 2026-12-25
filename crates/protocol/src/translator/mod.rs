//! Per-version packet codec modules and translator registration.
//!
//! Each Minecraft protocol version that differs from the internal version
//! (774 = 1.21.11) gets its own codec module translating packets to/from
//! the internal format. Versions without a dedicated codec fall back to a
//! passthrough (identity) translator, which is correct for versions that
//! are wire-compatible with 1.21.11.
//!
//! Protocol detection happens on the Handshake packet: the client's
//! protocol version VarInt selects the translator used for the rest of the
//! connection.

use crate::translation::{
    InternalTranslator, ProtocolTranslator, ProtocolTranslatorManager, TranslationResult,
};
use crate::varint;
use crate::version_registry::{self, ProtocolVersion, ProtocolVersionRegistry};

pub mod game_profile;
pub mod passthrough;
pub mod v393;
pub mod v763;
pub mod v774;

/// Split a payload into `(packet_id, body)`.
///
/// Returns `None` if the payload is too short to contain a VarInt packet ID.
pub fn split_packet_id(payload: &[u8]) -> Option<(i32, &[u8])> {
    let mut buf = payload;
    let id = varint::read_varint_advance(&mut buf)?;
    Some((id, buf))
}

/// Reassemble a packet ID and body into a payload buffer.
pub fn reassemble_packet(packet_id: i32, body: &[u8], out: &mut bytes::BytesMut) {
    varint::write_varint(out, packet_id);
    out.extend_from_slice(body);
}

/// Register all supported protocol versions into the given manager.
///
/// Versions with a dedicated codec get that codec; every other supported
/// version gets a passthrough (identity) translator.
pub fn register_all(manager: &mut ProtocolTranslatorManager, registry: &ProtocolVersionRegistry) {
    // Internal identity translator for 774 (1.21.11).
    let internal = InternalTranslator::new(version_registry::INTERNAL_PROTOCOL_VERSION);
    manager.register_translator(
        version_registry::INTERNAL_PROTOCOL_VERSION,
        Box::new(internal),
    );

    // Dedicated codecs for versions that differ from internal.
    for version in [393, 763, 774] {
        let translator: Box<dyn ProtocolTranslator> = match version {
            393 => Box::new(v393::V393Translator::new()),
            763 => Box::new(v763::V763Translator::new()),
            774 => Box::new(v774::V774Translator::new()),
            _ => continue,
        };
        manager.register_translator(version, translator);
    }

    // Passthrough for every other supported version.
    for version in registry.all_versions() {
        if manager.is_supported(version) {
            continue;
        }
        let passthrough = InternalTranslator::new(version);
        manager.register_translator(version, Box::new(passthrough));
    }
}

/// Detect the client protocol version from a Handshake payload.
///
/// The Handshake packet's first field is the protocol version VarInt.
/// Returns `None` if the payload is truncated or malformed.
pub fn detect_protocol_version(handshake_payload: &[u8]) -> Option<ProtocolVersion> {
    let mut buf = handshake_payload;
    varint::read_varint_advance(&mut buf)
}

/// Translate a packet payload from client format to internal format.
///
/// `payload` includes the packet ID VarInt prefix. The packet ID is
/// preserved; only the body is translated when a dedicated codec handles it.
pub fn to_internal(
    manager: &ProtocolTranslatorManager,
    protocol_version: ProtocolVersion,
    payload: &[u8],
) -> TranslationResult {
    let (packet_id, body) = match split_packet_id(payload) {
        Some(pair) => pair,
        None => {
            return TranslationResult::Error("failed to read packet id".to_string());
        }
    };
    match manager.decode_serverbound(protocol_version, body) {
        TranslationResult::Internal(translated) => {
            let mut out = bytes::BytesMut::new();
            reassemble_packet(packet_id, &translated, &mut out);
            TranslationResult::Internal(out)
        }
        other => other,
    }
}

/// Translate a packet payload from internal format to client format.
///
/// `payload` includes the packet ID VarInt prefix. The packet ID is
/// preserved; only the body is translated when a dedicated codec handles it.
pub fn to_client(
    manager: &ProtocolTranslatorManager,
    protocol_version: ProtocolVersion,
    payload: &[u8],
) -> TranslationResult {
    let (packet_id, body) = match split_packet_id(payload) {
        Some(pair) => pair,
        None => {
            return TranslationResult::Error("failed to read packet id".to_string());
        }
    };
    match manager.encode_clientbound(protocol_version, body) {
        TranslationResult::Client(translated) => {
            let mut out = bytes::BytesMut::new();
            reassemble_packet(packet_id, &translated, &mut out);
            TranslationResult::Client(out)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translation::ProtocolTranslatorManager;
    use crate::version_registry::ProtocolVersionRegistry;

    #[test]
    fn split_packet_id_roundtrip() {
        let mut buf = bytes::BytesMut::new();
        crate::varint::write_varint(&mut buf, 42);
        buf.extend_from_slice(b"hello");
        let (id, body) = split_packet_id(&buf).unwrap();
        assert_eq!(id, 42);
        assert_eq!(body, b"hello");
    }

    #[test]
    fn split_packet_id_empty_returns_none() {
        assert!(split_packet_id(&[]).is_none());
    }

    #[test]
    fn register_all_covers_supported_versions() {
        let registry = ProtocolVersionRegistry::new();
        let mut m = ProtocolTranslatorManager::new();
        register_all(&mut m, &registry);
        for version in registry.all_versions() {
            assert!(m.is_supported(version), "version {version} not registered");
        }
        assert!(m.is_supported(393));
        assert!(m.is_supported(774));
        assert!(m.is_supported(779));
    }

    #[test]
    fn detect_protocol_version_from_handshake() {
        let mut buf = bytes::BytesMut::new();
        crate::varint::write_varint(&mut buf, 763);
        buf.extend_from_slice(b"localhost");
        let version = detect_protocol_version(&buf).unwrap();
        assert_eq!(version, 763);
    }

    #[test]
    fn detect_protocol_version_truncated() {
        assert!(detect_protocol_version(&[]).is_none());
        assert!(detect_protocol_version(&[0x80]).is_none());
    }

    #[test]
    fn to_internal_preserves_packet_id() {
        let mut manager = ProtocolTranslatorManager::new();
        let registry = ProtocolVersionRegistry::new();
        register_all(&mut manager, &registry);
        let mut payload = bytes::BytesMut::new();
        crate::varint::write_varint(&mut payload, 7);
        payload.extend_from_slice(b"body");
        let result = to_internal(&manager, 763, &payload);
        assert!(matches!(result, TranslationResult::Internal(_)));
        if let TranslationResult::Internal(out) = result {
            let (id, _) = split_packet_id(&out).unwrap();
            assert_eq!(id, 7);
        }
    }
}
