//! Big-endian NBT codec (network / anonymous form).
//!
//! Minecraft's network NBT (`anonymousNbt` in the protocol specification)
//! omits the root compound's name: it starts with the root tag type byte
//! followed directly by the tag payload. Nested compound entries retain their
//! names as usual.
//!
//! This codec supports every NBT tag type and bounds-checks all lengths so a
//! malformed or truncated payload is rejected instead of panicking or
//! allocating unbounded memory. NBT is only used during login /
//! configuration and tests; the play hot path never touches it.

use bytes::{Buf, BufMut, BytesMut};

pub const TAG_END: u8 = 0;
pub const TAG_BYTE: u8 = 1;
pub const TAG_SHORT: u8 = 2;
pub const TAG_INT: u8 = 3;
pub const TAG_LONG: u8 = 4;
pub const TAG_FLOAT: u8 = 5;
pub const TAG_DOUBLE: u8 = 6;
pub const TAG_BYTE_ARRAY: u8 = 7;
pub const TAG_STRING: u8 = 8;
pub const TAG_LIST: u8 = 9;
pub const TAG_COMPOUND: u8 = 10;
pub const TAG_INT_ARRAY: u8 = 11;
pub const TAG_LONG_ARRAY: u8 = 12;

/// Maximum nesting depth accepted by the decoder.
pub const MAX_NBT_DEPTH: usize = 512;

/// Maximum length of a list, array or string accepted by the decoder.
const MAX_COLLECTION_LEN: usize = 1 << 22;

/// Error produced while decoding an NBT payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NbtError {
    /// Input ended before the payload was complete.
    UnexpectedEof,
    /// A tag type byte was outside `0..=12`.
    InvalidTagType(u8),
    /// A string or list was not valid UTF-8.
    InvalidUtf8,
    /// A list declared a negative or unreasonable length.
    InvalidLength,
    /// Nesting exceeded [`MAX_NBT_DEPTH`].
    DepthLimit,
    /// A list element did not have the declared element type.
    ListTypeMismatch,
}

impl std::fmt::Display for NbtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnexpectedEof => f.write_str("unexpected end of NBT input"),
            Self::InvalidTagType(tag) => write!(f, "invalid NBT tag type {tag}"),
            Self::InvalidUtf8 => f.write_str("invalid UTF-8 in NBT string"),
            Self::InvalidLength => f.write_str("invalid NBT collection length"),
            Self::DepthLimit => f.write_str("NBT nesting depth limit exceeded"),
            Self::ListTypeMismatch => f.write_str("NBT list element type mismatch"),
        }
    }
}

impl std::error::Error for NbtError {}

/// An owned NBT tag value.
#[derive(Debug, Clone, PartialEq)]
pub enum NbtTag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List {
        element_type: u8,
        items: Vec<NbtTag>,
    },
    Compound(Vec<(String, NbtTag)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtTag {
    /// NBT tag type id for this value.
    pub fn tag_type(&self) -> u8 {
        match self {
            Self::End => TAG_END,
            Self::Byte(_) => TAG_BYTE,
            Self::Short(_) => TAG_SHORT,
            Self::Int(_) => TAG_INT,
            Self::Long(_) => TAG_LONG,
            Self::Float(_) => TAG_FLOAT,
            Self::Double(_) => TAG_DOUBLE,
            Self::ByteArray(_) => TAG_BYTE_ARRAY,
            Self::String(_) => TAG_STRING,
            Self::List { .. } => TAG_LIST,
            Self::Compound(_) => TAG_COMPOUND,
            Self::IntArray(_) => TAG_INT_ARRAY,
            Self::LongArray(_) => TAG_LONG_ARRAY,
        }
    }

    /// Build a list whose element type is inferred from the first item
    /// (`TAG_END` for an empty list).
    pub fn list(items: Vec<NbtTag>) -> Self {
        let element_type = items.first().map_or(TAG_END, Self::tag_type);
        Self::List {
            element_type,
            items,
        }
    }

    /// Look up a key in a compound tag.
    pub fn get(&self, key: &str) -> Option<&NbtTag> {
        match self {
            Self::Compound(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// Encode this value as an anonymous network NBT root (tag type byte
    /// followed by the payload, without a root name).
    pub fn encode_anonymous(&self, out: &mut BytesMut) {
        out.put_u8(self.tag_type());
        self.write_payload(out);
    }

    /// Encode the payload of this tag without its type byte.
    pub fn write_payload(&self, out: &mut BytesMut) {
        match self {
            Self::End => {}
            Self::Byte(value) => out.put_i8(*value),
            Self::Short(value) => out.put_i16(*value),
            Self::Int(value) => out.put_i32(*value),
            Self::Long(value) => out.put_i64(*value),
            Self::Float(value) => out.put_f32(*value),
            Self::Double(value) => out.put_f64(*value),
            Self::ByteArray(bytes) => {
                out.put_i32(bytes.len() as i32);
                out.extend_from_slice(bytes);
            }
            Self::String(value) => write_string(out, value),
            Self::List {
                element_type,
                items,
            } => {
                let actual = items.first().map_or(TAG_END, Self::tag_type);
                out.put_u8(if items.is_empty() {
                    *element_type
                } else {
                    actual
                });
                out.put_i32(items.len() as i32);
                for item in items {
                    item.write_payload(out);
                }
            }
            Self::Compound(entries) => {
                for (name, value) in entries {
                    out.put_u8(value.tag_type());
                    write_string(out, name);
                    value.write_payload(out);
                }
                out.put_u8(TAG_END);
            }
            Self::IntArray(values) => {
                out.put_i32(values.len() as i32);
                for value in values {
                    out.put_i32(*value);
                }
            }
            Self::LongArray(values) => {
                out.put_i32(values.len() as i32);
                for value in values {
                    out.put_i64(*value);
                }
            }
        }
    }

    /// Decode an anonymous network NBT root from `buf`.
    pub fn decode_anonymous(buf: &mut &[u8]) -> Result<Self, NbtError> {
        let tag = read_u8(buf)?;
        Self::decode_payload(tag, buf, 0)
    }

    /// Decode a tag payload of the given type. Used both for the root and for
    /// nested list elements.
    pub fn decode_payload(tag: u8, buf: &mut &[u8], depth: usize) -> Result<Self, NbtError> {
        if depth > MAX_NBT_DEPTH {
            return Err(NbtError::DepthLimit);
        }
        match tag {
            TAG_END => Ok(Self::End),
            TAG_BYTE => Ok(Self::Byte(read_u8(buf)? as i8)),
            TAG_SHORT => Ok(Self::Short(read_i16(buf)?)),
            TAG_INT => Ok(Self::Int(read_i32(buf)?)),
            TAG_LONG => Ok(Self::Long(read_i64(buf)?)),
            TAG_FLOAT => Ok(Self::Float(f32::from_bits(read_u32(buf)?))),
            TAG_DOUBLE => Ok(Self::Double(f64::from_bits(read_u64(buf)?))),
            TAG_BYTE_ARRAY => {
                let len = read_len(buf)?;
                if buf.len() < len {
                    return Err(NbtError::UnexpectedEof);
                }
                let bytes = buf[..len].to_vec();
                buf.advance(len);
                Ok(Self::ByteArray(bytes))
            }
            TAG_STRING => Ok(Self::String(read_string(buf)?)),
            TAG_LIST => {
                let element_type = read_u8(buf)?;
                if element_type > TAG_LONG_ARRAY {
                    return Err(NbtError::InvalidTagType(element_type));
                }
                let len = read_len(buf)?;
                if element_type == TAG_END && len > 0 {
                    return Err(NbtError::ListTypeMismatch);
                }
                if len > buf.len() {
                    // Each element needs at least one byte except TAG_END.
                    return Err(NbtError::UnexpectedEof);
                }
                let mut items = Vec::with_capacity(len);
                for _ in 0..len {
                    items.push(Self::decode_payload(element_type, buf, depth + 1)?);
                }
                Ok(Self::List {
                    element_type,
                    items,
                })
            }
            TAG_COMPOUND => {
                let mut entries = Vec::new();
                loop {
                    let entry_type = read_u8(buf)?;
                    if entry_type == TAG_END {
                        break;
                    }
                    if entry_type > TAG_LONG_ARRAY {
                        return Err(NbtError::InvalidTagType(entry_type));
                    }
                    let name = read_string(buf)?;
                    let value = Self::decode_payload(entry_type, buf, depth + 1)?;
                    entries.push((name, value));
                }
                Ok(Self::Compound(entries))
            }
            TAG_INT_ARRAY => {
                let len = read_len(buf)?;
                if buf.len() < len.saturating_mul(4) {
                    return Err(NbtError::UnexpectedEof);
                }
                let mut values = Vec::with_capacity(len);
                for _ in 0..len {
                    values.push(read_i32(buf)?);
                }
                Ok(Self::IntArray(values))
            }
            TAG_LONG_ARRAY => {
                let len = read_len(buf)?;
                if buf.len() < len.saturating_mul(8) {
                    return Err(NbtError::UnexpectedEof);
                }
                let mut values = Vec::with_capacity(len);
                for _ in 0..len {
                    values.push(read_i64(buf)?);
                }
                Ok(Self::LongArray(values))
            }
            other => Err(NbtError::InvalidTagType(other)),
        }
    }
}

fn write_string(out: &mut BytesMut, value: &str) {
    out.put_u16(value.len() as u16);
    out.extend_from_slice(value.as_bytes());
}

fn read_u8(buf: &mut &[u8]) -> Result<u8, NbtError> {
    if buf.is_empty() {
        return Err(NbtError::UnexpectedEof);
    }
    let value = buf[0];
    buf.advance(1);
    Ok(value)
}

fn read_i16(buf: &mut &[u8]) -> Result<i16, NbtError> {
    let bytes = take::<2>(buf)?;
    Ok(i16::from_be_bytes(bytes))
}

fn read_i32(buf: &mut &[u8]) -> Result<i32, NbtError> {
    let bytes = take::<4>(buf)?;
    Ok(i32::from_be_bytes(bytes))
}

fn read_u32(buf: &mut &[u8]) -> Result<u32, NbtError> {
    let bytes = take::<4>(buf)?;
    Ok(u32::from_be_bytes(bytes))
}

fn read_i64(buf: &mut &[u8]) -> Result<i64, NbtError> {
    let bytes = take::<8>(buf)?;
    Ok(i64::from_be_bytes(bytes))
}

fn read_u64(buf: &mut &[u8]) -> Result<u64, NbtError> {
    let bytes = take::<8>(buf)?;
    Ok(u64::from_be_bytes(bytes))
}

fn take<const N: usize>(buf: &mut &[u8]) -> Result<[u8; N], NbtError> {
    if buf.len() < N {
        return Err(NbtError::UnexpectedEof);
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&buf[..N]);
    buf.advance(N);
    Ok(out)
}

fn read_len(buf: &mut &[u8]) -> Result<usize, NbtError> {
    let len = read_i32(buf)?;
    if len < 0 {
        return Err(NbtError::InvalidLength);
    }
    let len = len as usize;
    if len > MAX_COLLECTION_LEN {
        return Err(NbtError::InvalidLength);
    }
    Ok(len)
}

fn read_string(buf: &mut &[u8]) -> Result<String, NbtError> {
    let len = take::<2>(buf)?;
    let len = usize::from(u16::from_be_bytes(len));
    if buf.len() < len {
        return Err(NbtError::UnexpectedEof);
    }
    let value = std::str::from_utf8(&buf[..len])
        .map_err(|_| NbtError::InvalidUtf8)?
        .to_string();
    buf.advance(len);
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NbtTag {
        NbtTag::Compound(vec![
            ("byte".into(), NbtTag::Byte(-7)),
            ("short".into(), NbtTag::Short(1234)),
            ("int".into(), NbtTag::Int(-123_456)),
            ("long".into(), NbtTag::Long(9_000_000_000)),
            ("float".into(), NbtTag::Float(1.5)),
            ("double".into(), NbtTag::Double(-2.25)),
            ("bytes".into(), NbtTag::ByteArray(vec![1, 2, 3, 255])),
            ("string".into(), NbtTag::String("hello \u{1F600}".into())),
            (
                "list".into(),
                NbtTag::List {
                    element_type: TAG_INT,
                    items: vec![NbtTag::Int(1), NbtTag::Int(2)],
                },
            ),
            (
                "compounds".into(),
                NbtTag::list(vec![
                    NbtTag::Compound(vec![("a".into(), NbtTag::Byte(1))]),
                    NbtTag::Compound(vec![]),
                ]),
            ),
            ("ints".into(), NbtTag::IntArray(vec![-1, 0, 1])),
            ("longs".into(), NbtTag::LongArray(vec![i64::MIN, i64::MAX])),
            (
                "empty".into(),
                NbtTag::List {
                    element_type: TAG_END,
                    items: Vec::new(),
                },
            ),
        ])
    }

    #[test]
    fn anonymous_roundtrip_all_tag_types() {
        let original = sample();
        let mut buf = BytesMut::new();
        original.encode_anonymous(&mut buf);

        let mut slice = &buf[..];
        let decoded = NbtTag::decode_anonymous(&mut slice).unwrap();
        assert!(slice.is_empty());
        assert_eq!(decoded, original);
    }

    #[test]
    fn anonymous_root_has_no_name() {
        let tag = NbtTag::Compound(vec![("x".into(), NbtTag::Int(5))]);
        let mut buf = BytesMut::new();
        tag.encode_anonymous(&mut buf);
        // root type (compound) + entry type (int) + u16 name len + "x" +
        // i32 value + end.
        assert_eq!(buf.len(), 1 + 1 + 2 + 1 + 4 + 1);
        assert_eq!(buf[0], TAG_COMPOUND);
    }

    #[test]
    fn rejects_truncated_payloads() {
        let mut buf = BytesMut::new();
        sample().encode_anonymous(&mut buf);
        for cut in 0..buf.len() {
            let mut slice = &buf[..cut];
            assert!(
                NbtTag::decode_anonymous(&mut slice).is_err(),
                "cut={cut} should fail"
            );
        }
    }

    #[test]
    fn rejects_invalid_tag_type_and_negative_length() {
        let mut slice: &[u8] = &[99];
        assert_eq!(
            NbtTag::decode_anonymous(&mut slice),
            Err(NbtError::InvalidTagType(99))
        );

        let mut bytes = vec![TAG_LIST, TAG_INT];
        bytes.extend_from_slice(&(-1i32).to_be_bytes());
        let mut slice = &bytes[..];
        assert_eq!(
            NbtTag::decode_anonymous(&mut slice),
            Err(NbtError::InvalidLength)
        );
    }

    #[test]
    fn rejects_end_list_with_items() {
        let mut bytes = vec![TAG_LIST, TAG_END];
        bytes.extend_from_slice(&1i32.to_be_bytes());
        let mut slice = &bytes[..];
        assert_eq!(
            NbtTag::decode_anonymous(&mut slice),
            Err(NbtError::ListTypeMismatch)
        );
    }

    #[test]
    fn list_infers_element_type() {
        let tag = NbtTag::list(vec![NbtTag::String("a".into())]);
        match tag {
            NbtTag::List { element_type, .. } => assert_eq!(element_type, TAG_STRING),
            _ => panic!("expected list"),
        }
    }
}
