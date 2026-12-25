//! Bounds-checked GameProfile packet codec.
//!
//! The login `GameProfile` packet carries the player's UUID, username, and
//! property list (e.g. skin textures). Earlier phases decoded it with
//! unchecked slicing which could panic on truncated frames. This module
//! always returns `None` on malformed/truncated input — never panics.
//!
//! This is the Phase 24 fix for the `game_profile` decoder error: every
//! length prefix is bounds-checked before the corresponding bytes are read.

use bytes::{Buf, BufMut, BytesMut};

use crate::varint;

/// A Minecraft game profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfile {
    /// Player UUID (16 raw bytes).
    pub id: [u8; 16],
    /// Player username.
    pub name: String,
    /// Profile properties (e.g. skin textures).
    pub properties: Vec<GameProfileProperty>,
}

/// A single game profile property (name + value + optional signature).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

impl GameProfile {
    /// Encode into a payload buffer (packet ID prefix NOT included).
    pub fn encode(&self, buf: &mut BytesMut) {
        // UUID (16 bytes).
        buf.extend_from_slice(&self.id);
        // Name (String: VarInt length + bytes).
        varint::write_varint(buf, self.name.len() as i32);
        buf.extend_from_slice(self.name.as_bytes());
        // Properties count (VarInt).
        varint::write_varint(buf, self.properties.len() as i32);
        for prop in &self.properties {
            varint::write_varint(buf, prop.name.len() as i32);
            buf.extend_from_slice(prop.name.as_bytes());
            varint::write_varint(buf, prop.value.len() as i32);
            buf.extend_from_slice(prop.value.as_bytes());
            match &prop.signature {
                Some(sig) => {
                    buf.put_u8(1); // has signature
                    varint::write_varint(buf, sig.len() as i32);
                    buf.extend_from_slice(sig.as_bytes());
                }
                None => buf.put_u8(0),
            }
        }
    }

    /// Bounds-checked decode from a payload buffer.
    ///
    /// Returns `None` on any truncated or malformed input. Never panics.
    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        if buf.len() < 16 {
            return None;
        }
        let mut id = [0u8; 16];
        id.copy_from_slice(&buf[..16]);
        buf.advance(16);

        let name_len = varint::read_varint_advance(buf)? as usize;
        if buf.len() < name_len {
            return None;
        }
        let name = std::str::from_utf8(&buf[..name_len]).ok()?.to_string();
        buf.advance(name_len);

        let prop_count = varint::read_varint_advance(buf)? as usize;
        let mut properties = Vec::with_capacity(prop_count);
        for _ in 0..prop_count {
            let name_len = varint::read_varint_advance(buf)? as usize;
            if buf.len() < name_len {
                return None;
            }
            let name = std::str::from_utf8(&buf[..name_len]).ok()?.to_string();
            buf.advance(name_len);

            let value_len = varint::read_varint_advance(buf)? as usize;
            if buf.len() < value_len {
                return None;
            }
            let value = std::str::from_utf8(&buf[..value_len]).ok()?.to_string();
            buf.advance(value_len);

            if buf.is_empty() {
                return None;
            }
            let has_sig = buf[0] != 0;
            buf.advance(1);
            let signature = if has_sig {
                let sig_len = varint::read_varint_advance(buf)? as usize;
                if buf.len() < sig_len {
                    return None;
                }
                let sig = std::str::from_utf8(&buf[..sig_len]).ok()?.to_string();
                buf.advance(sig_len);
                Some(sig)
            } else {
                None
            };
            properties.push(GameProfileProperty {
                name,
                value,
                signature,
            });
        }

        Some(GameProfile {
            id,
            name,
            properties,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_profile_roundtrip() {
        let original = GameProfile {
            id: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            name: "Notch".to_string(),
            properties: vec![
                GameProfileProperty {
                    name: "textures".to_string(),
                    value: "eyJ0ZXh0dXJlcyI6eyJTS0lOIjp7InVybCI6Imh0dHA6Ly9leGFtcGxlLmNvbS90ZXh0dXJlLnBuZyJ9fX0=".to_string(),
                    signature: Some("sig123".to_string()),
                },
                GameProfileProperty {
                    name: "cape".to_string(),
                    value: "capevalue".to_string(),
                    signature: None,
                },
            ],
        };
        let mut buf = bytes::BytesMut::new();
        original.encode(&mut buf);

        let mut slice = &buf[..];
        let decoded = GameProfile::decode(&mut slice).unwrap();
        assert_eq!(decoded, original);
        assert!(slice.is_empty());
    }

    #[test]
    fn game_profile_rejects_truncated_uuid() {
        let mut buf = bytes::BytesMut::new();
        buf.extend_from_slice(&[1u8; 8]); // only half a UUID
        let mut slice = &buf[..];
        assert!(GameProfile::decode(&mut slice).is_none());
    }

    #[test]
    fn game_profile_rejects_truncated_name() {
        let mut buf = bytes::BytesMut::new();
        buf.extend_from_slice(&[0u8; 16]); // UUID
        varint::write_varint(&mut buf, 100); // name length 100 but no bytes
        let mut slice = &buf[..];
        assert!(GameProfile::decode(&mut slice).is_none());
    }

    #[test]
    fn game_profile_rejects_truncated_property_value() {
        let mut buf = bytes::BytesMut::new();
        buf.extend_from_slice(&[0u8; 16]); // UUID
        varint::write_varint(&mut buf, 0); // name length 0
        varint::write_varint(&mut buf, 1); // one property
        varint::write_varint(&mut buf, 5); // prop name length 5
        buf.extend_from_slice(b"hello");
        varint::write_varint(&mut buf, 1000); // prop value length 1000 but no bytes
        let mut slice = &buf[..];
        assert!(GameProfile::decode(&mut slice).is_none());
    }

    #[test]
    fn game_profile_empty_properties() {
        let original = GameProfile {
            id: [0u8; 16],
            name: "Steve".to_string(),
            properties: Vec::new(),
        };
        let mut buf = bytes::BytesMut::new();
        original.encode(&mut buf);
        let mut slice = &buf[..];
        let decoded = GameProfile::decode(&mut slice).unwrap();
        assert_eq!(decoded, original);
    }
}
