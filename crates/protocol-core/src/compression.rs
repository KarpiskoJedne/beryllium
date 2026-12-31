//! Packet compression for Minecraft protocol.
//!
//! Minecraft uses zlib (deflate) compression for packets above a size
//! threshold. The threshold is negotiated during login; a threshold of -1
//! disables compression. This module provides bounds-checked encode/decode.

use bytes::BytesMut;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::{Read, Write};

/// Compression threshold: packets larger than this are compressed.
/// `-1` disables compression entirely.
pub const COMPRESSION_DISABLED: i32 = -1;

/// Compress a payload if it exceeds the threshold.
///
/// Returns `Some(compressed_bytes)` when compression was applied, or
/// `None` when the payload is below the threshold or compression is
/// disabled.
pub fn compress(payload: &[u8], threshold: i32) -> Option<BytesMut> {
    if threshold < 0 || payload.len() <= threshold as usize {
        return None;
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(payload).ok()?;
    let compressed = encoder.finish().ok()?;

    if compressed.len() >= payload.len() {
        // Compression made it larger; skip.
        return None;
    }

    let mut out = BytesMut::new();
    out.reserve(compressed.len());
    out.extend_from_slice(&compressed);
    Some(out)
}

/// Decompress a payload that was compressed with [`compress`].
///
/// Returns `None` if the payload is truncated or invalid.
pub fn decompress(compressed: &[u8], expected_uncompressed_len: usize) -> Option<BytesMut> {
    let mut decoder = ZlibDecoder::new(compressed);
    let mut out = Vec::with_capacity(expected_uncompressed_len);
    decoder.read_to_end(&mut out).ok()?;
    if out.len() != expected_uncompressed_len {
        return None;
    }
    let mut bytes = BytesMut::new();
    bytes.extend_from_slice(&out);
    Some(bytes)
}

/// Compute the compressed length prefix for framing.
///
/// Minecraft frames compressed packets as:
///   - VarInt(data_length)  // uncompressed length, or 0 if compressed body follows
///   - VarInt(packet_length)  // compressed body length
///   - compressed body
///
/// When `data_length > 0`, the packet is uncompressed and `data_length` is
/// the packet body length. When `data_length == 0`, the packet is compressed
/// and the next VarInt is the compressed body length.
pub fn write_compressed_frame(buf: &mut BytesMut, uncompressed_len: i32, compressed_body: &[u8]) {
    crate::varint::write_varint(buf, uncompressed_len);
    crate::varint::write_varint(buf, compressed_body.len() as i32);
    buf.extend_from_slice(compressed_body);
}

/// Write an uncompressed frame.
pub fn write_uncompressed_frame(buf: &mut BytesMut, body: &[u8]) {
    crate::varint::write_varint(buf, body.len() as i32);
    buf.extend_from_slice(body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_roundtrip() {
        // Large enough payload that zlib compression is beneficial.
        let payload = b"hello world, this is a test payload for compression. ".repeat(10);
        let compressed = compress(&payload, 16).expect("compress");
        assert!(compressed.len() < payload.len());

        let decompressed = decompress(&compressed, payload.len()).expect("decompress");
        assert_eq!(&decompressed[..], payload);
    }

    #[test]
    fn compress_below_threshold_returns_none() {
        let payload = b"small";
        let result = compress(payload, 100);
        assert!(result.is_none());
    }

    #[test]
    fn compress_disabled_returns_none() {
        let payload = b"any payload";
        let result = compress(payload, COMPRESSION_DISABLED);
        assert!(result.is_none());
    }

    #[test]
    fn decompress_rejects_wrong_length() {
        let payload = b"test payload test payload test payload test payload";
        let compressed = compress(payload, 1).unwrap();
        let result = decompress(&compressed, 999);
        assert!(result.is_none());
    }
}
