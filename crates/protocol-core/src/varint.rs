//! Minecraft VarInt encoding/decoding (zero-copy where possible).

use bytes::BufMut;

/// Encode a VarInt into a buffer, returning the number of bytes written.
pub fn write_varint(buf: &mut impl BufMut, mut value: i32) -> usize {
    let mut written = 0;
    loop {
        if (value & !0x7F) == 0 {
            buf.put_u8(value as u8);
            return written + 1;
        }
        buf.put_u8(((value & 0x7F) | 0x80) as u8);
        value = (value as u32 >> 7) as i32;
        written += 1;
    }
}

/// Decode a VarInt from a slice, returning (value, bytes_consumed).
pub fn read_varint(buf: &[u8]) -> Option<(i32, usize)> {
    let mut value: u32 = 0;
    for (i, &byte) in buf.iter().enumerate().take(5) {
        value |= ((byte & 0x7F) as u32) << (7 * i);
        if (byte & 0x80) == 0 {
            return Some((value as i32, i + 1));
        }
    }
    None
}

/// Read a VarInt from `buf` and advance `buf` past the consumed bytes.
pub fn read_varint_advance(buf: &mut &[u8]) -> Option<i32> {
    let (value, consumed) = read_varint(buf)?;
    *buf = &buf[consumed..];
    Some(value)
}

/// Return the encoded length of a VarInt.
pub fn varint_len(value: i32) -> usize {
    let mut len = 1;
    let mut v = value as u32;
    while (v & !0x7F) != 0 {
        v >>= 7;
        len += 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for v in [0, 1, 127, 128, 16383, 16384, -1, i32::MAX, i32::MIN] {
            let mut buf = Vec::new();
            let n = write_varint(&mut buf, v);
            let (decoded, consumed) = read_varint(&buf).unwrap();
            assert_eq!(decoded, v);
            assert_eq!(n, consumed);
            assert_eq!(n, varint_len(v));
        }
    }
}
