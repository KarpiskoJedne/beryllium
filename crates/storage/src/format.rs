//! Custom binary storage format specification (Phase 6).
//!
//! # On-disk layout
//!
//! ```text
//! <world root>/
//!   format.bin                 16-byte world format descriptor
//!   wal.log                    append-only write-ahead log (BWAL entries)
//!   chunks/r.<rx>.<rz>/c.<cx>.<cz>.brc   one fixed-header record per chunk
//! ```
//!
//! `format.bin` layout (big-endian):
//! `magic[4] = "BRST"`, `version u32`, `compression u8`, `reserved[3]`,
//! `chunk_record_header_size u32`.
//!
//! Each chunk record is one self-contained file (chunk-granular, no Anvil
//! 32×32 region file amplification). Its 34-byte header is big-endian:
//! `magic[4] = "BRCH"`, `version u32`, `compression u8`, `reserved u8`,
//! `chunk_x i32`, `chunk_z i32`, `block_count u32`, `uncompressed_len u32`,
//! `payload_len u32`, `checksum u32` (FNV-1a over the compressed payload).
//! The payload is the 16×16×256 block array (i32 little-endian) compressed
//! with None/LZ4/Zstd. Records are replaced copy-on-write (temp file + atomic
//! rename) and guarded by the WAL.

use beryllium_world::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use beryllium_world::{Chunk, Palette};
use std::io;

/// The on-disk storage format version.
pub const STORAGE_FORMAT_VERSION: u32 = 1;

/// World format descriptor magic.
pub const STORAGE_MAGIC: [u8; 4] = *b"BRST";
/// Chunk record magic.
pub const CHUNK_RECORD_MAGIC: [u8; 4] = *b"BRCH";
/// Filename of the world format descriptor.
pub const FORMAT_FILE: &str = "format.bin";
/// Filename of the write-ahead log.
pub const WAL_FILE: &str = "wal.log";
/// Directory containing per-chunk record files.
pub const CHUNKS_DIR: &str = "chunks";

/// Fixed chunk record header size in bytes.
pub const CHUNK_RECORD_HEADER_SIZE: usize = 34;
/// Number of blocks in one chunk.
pub const CHUNK_BLOCK_COUNT: usize = (CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH) as usize;
/// Raw uncompressed block-array size (i32 per block).
pub const CHUNK_RAW_BYTES: usize = CHUNK_BLOCK_COUNT * 4;
/// Upper bound accepted for a compressed record payload (defends against
/// corrupt length fields).
pub const MAX_CHUNK_PAYLOAD_BYTES: usize = CHUNK_RAW_BYTES * 2 + 1024;
/// Size of the serialized world format descriptor.
pub const FORMAT_FILE_SIZE: usize = 16;

/// Compression algorithm used for chunk records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Compression {
    None,
    #[default]
    Lz4,
    Zstd,
}

impl Compression {
    pub const fn tag(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Lz4 => 1,
            Self::Zstd => 2,
        }
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::None),
            1 => Some(Self::Lz4),
            2 => Some(Self::Zstd),
            _ => None,
        }
    }

    /// Compress raw block bytes using this algorithm.
    pub fn compress(self, raw: &[u8]) -> io::Result<Vec<u8>> {
        match self {
            Self::None => Ok(raw.to_vec()),
            Self::Lz4 => Ok(lz4_flex::block::compress_prepend_size(raw)),
            Self::Zstd => zstd::bulk::compress(raw, 1),
        }
    }

    /// Decompress `payload`, requiring exactly `expected_len` uncompressed
    /// bytes. Never allocates more than `expected_len`.
    pub fn decompress(self, payload: &[u8], expected_len: usize) -> io::Result<Vec<u8>> {
        if expected_len > CHUNK_RAW_BYTES {
            return Err(corrupt("uncompressed chunk length exceeds format limit"));
        }
        let out = match self {
            Self::None => {
                if payload.len() != expected_len {
                    return Err(corrupt("uncompressed payload length mismatch"));
                }
                return Ok(payload.to_vec());
            }
            Self::Lz4 => {
                let (declared, body) = lz4_flex::block::uncompressed_size(payload)
                    .map_err(|e| corrupt(format!("invalid LZ4 frame: {e}")))?;
                if declared != expected_len {
                    return Err(corrupt("LZ4 uncompressed size mismatch"));
                }
                lz4_flex::block::decompress(body, expected_len)
                    .map_err(|e| corrupt(format!("LZ4 decompression failed: {e}")))?
            }
            Self::Zstd => zstd::bulk::decompress(payload, expected_len)
                .map_err(|e| corrupt(format!("Zstd decompression failed: {e}")))?,
        };
        if out.len() != expected_len {
            return Err(corrupt("decompressed chunk length mismatch"));
        }
        Ok(out)
    }
}

/// Storage format descriptor written to `format.bin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageFormat {
    pub version: u32,
    pub compression: Compression,
    /// Fixed header size of each per-chunk record. Kept in the descriptor so
    /// future versions can extend records while detecting layout changes.
    pub chunk_record_size: usize,
}

impl Default for StorageFormat {
    fn default() -> Self {
        Self {
            version: STORAGE_FORMAT_VERSION,
            compression: Compression::default(),
            chunk_record_size: CHUNK_RECORD_HEADER_SIZE,
        }
    }
}

impl StorageFormat {
    pub fn encode_file(&self) -> [u8; FORMAT_FILE_SIZE] {
        let mut out = [0u8; FORMAT_FILE_SIZE];
        out[0..4].copy_from_slice(&STORAGE_MAGIC);
        out[4..8].copy_from_slice(&self.version.to_be_bytes());
        out[8] = self.compression.tag();
        // 9..12 reserved zero bytes
        out[12..16].copy_from_slice(&(self.chunk_record_size as u32).to_be_bytes());
        out
    }

    pub fn decode_file(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() != FORMAT_FILE_SIZE {
            return Err(corrupt("invalid format descriptor length"));
        }
        if bytes[0..4] != STORAGE_MAGIC {
            return Err(corrupt("invalid storage format magic"));
        }
        let version = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if version != STORAGE_FORMAT_VERSION {
            return Err(corrupt(format!(
                "unsupported storage format version {version}"
            )));
        }
        let compression = Compression::from_tag(bytes[8])
            .ok_or_else(|| corrupt("unknown compression tag in format descriptor"))?;
        let chunk_record_size =
            u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        if chunk_record_size != CHUNK_RECORD_HEADER_SIZE {
            return Err(corrupt("unsupported chunk record header size"));
        }
        Ok(Self {
            version,
            compression,
            chunk_record_size,
        })
    }
}

/// FNV-1a 32-bit checksum used for record and WAL integrity checks.
pub fn checksum32(bytes: &[u8]) -> u32 {
    let mut hash = 0x811c_9dc5u32;
    for &byte in bytes {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn corrupt(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// Encode a complete chunk record (header + compressed block payload).
pub fn encode_chunk_record(chunk: &Chunk, compression: Compression) -> io::Result<Vec<u8>> {
    if chunk.blocks.len() != CHUNK_BLOCK_COUNT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "chunk block array has unexpected length",
        ));
    }

    let mut raw = Vec::with_capacity(CHUNK_RAW_BYTES);
    for &state in &chunk.blocks {
        raw.extend_from_slice(&state.to_le_bytes());
    }
    let payload = compression.compress(&raw)?;
    if payload.len() > MAX_CHUNK_PAYLOAD_BYTES {
        return Err(corrupt("compressed chunk record exceeds format limit"));
    }
    let checksum = checksum32(&payload);

    let mut record = Vec::with_capacity(CHUNK_RECORD_HEADER_SIZE + payload.len());
    record.extend_from_slice(&CHUNK_RECORD_MAGIC);
    record.extend_from_slice(&STORAGE_FORMAT_VERSION.to_be_bytes());
    record.push(compression.tag());
    record.push(0);
    record.extend_from_slice(&chunk.chunk_x.to_be_bytes());
    record.extend_from_slice(&chunk.chunk_z.to_be_bytes());
    record.extend_from_slice(&(CHUNK_BLOCK_COUNT as u32).to_be_bytes());
    record.extend_from_slice(&(CHUNK_RAW_BYTES as u32).to_be_bytes());
    record.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    record.extend_from_slice(&checksum.to_be_bytes());
    record.extend_from_slice(&payload);
    debug_assert_eq!(record.len(), CHUNK_RECORD_HEADER_SIZE + payload.len());
    Ok(record)
}

/// Parse a chunk record header and return `(chunk_x, chunk_z, payload_start)`.
pub fn record_header(bytes: &[u8]) -> io::Result<(i32, i32, usize)> {
    if bytes.len() < CHUNK_RECORD_HEADER_SIZE {
        return Err(corrupt("truncated chunk record header"));
    }
    if bytes[0..4] != CHUNK_RECORD_MAGIC {
        return Err(corrupt("invalid chunk record magic"));
    }
    let version = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != STORAGE_FORMAT_VERSION {
        return Err(corrupt(format!(
            "unsupported chunk record version {version}"
        )));
    }
    if Compression::from_tag(bytes[8]).is_none() {
        return Err(corrupt("unknown compression tag in chunk record"));
    }
    let chunk_x = i32::from_be_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]);
    let chunk_z = i32::from_be_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
    let block_count = u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]) as usize;
    if block_count != CHUNK_BLOCK_COUNT {
        return Err(corrupt("chunk record block count mismatch"));
    }
    let uncompressed_len =
        u32::from_be_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]) as usize;
    if uncompressed_len != CHUNK_RAW_BYTES {
        return Err(corrupt("chunk record uncompressed length mismatch"));
    }
    let payload_len = u32::from_be_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]) as usize;
    if payload_len > MAX_CHUNK_PAYLOAD_BYTES
        || bytes.len() != CHUNK_RECORD_HEADER_SIZE + payload_len
    {
        return Err(corrupt("chunk record payload length mismatch"));
    }
    Ok((chunk_x, chunk_z, CHUNK_RECORD_HEADER_SIZE))
}

/// Decode a complete chunk record back into a `Chunk`, verifying magic,
/// version, lengths and checksum before decompressing.
pub fn decode_chunk_record(bytes: &[u8]) -> io::Result<Chunk> {
    let (chunk_x, chunk_z, payload_start) = record_header(bytes)?;
    let compression = Compression::from_tag(bytes[8])
        .ok_or_else(|| corrupt("unknown compression tag in chunk record"))?;
    let payload = &bytes[payload_start..];
    let expected_checksum = u32::from_be_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);
    if checksum32(payload) != expected_checksum {
        return Err(corrupt("chunk record checksum mismatch"));
    }
    let raw = compression.decompress(payload, CHUNK_RAW_BYTES)?;
    let (chunks, remainder) = raw.as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(corrupt("chunk block payload is not 4-byte aligned"));
    }
    let mut blocks = Vec::with_capacity(CHUNK_BLOCK_COUNT);
    for chunk in chunks {
        blocks.push(i32::from_le_bytes(*chunk));
    }
    Ok(Chunk {
        chunk_x,
        chunk_z,
        blocks,
        palette: Palette::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_chunk() -> Chunk {
        let mut chunk = Chunk::new(-3, 7);
        chunk.set_block(0, 0, 0, 1);
        chunk.set_block(5, 64, 9, 42);
        chunk.set_block(15, 255, 15, 7);
        chunk
    }

    #[test]
    fn format_descriptor_roundtrip() {
        for compression in [Compression::None, Compression::Lz4, Compression::Zstd] {
            let format = StorageFormat {
                compression,
                ..StorageFormat::default()
            };
            let bytes = format.encode_file();
            assert_eq!(bytes[0..4], STORAGE_MAGIC);
            assert_eq!(StorageFormat::decode_file(&bytes).unwrap(), format);
        }
        let mut bad = StorageFormat::default().encode_file();
        bad[0] = b'X';
        assert!(StorageFormat::decode_file(&bad).is_err());
    }

    #[test]
    fn chunk_record_roundtrip_all_compressions() {
        let chunk = sample_chunk();
        for compression in [Compression::None, Compression::Lz4, Compression::Zstd] {
            let record = encode_chunk_record(&chunk, compression).unwrap();
            assert_eq!(record[0..4], CHUNK_RECORD_MAGIC);
            assert_eq!(record[8], compression.tag());
            let (cx, cz, _) = record_header(&record).unwrap();
            assert_eq!((cx, cz), (-3, 7));
            if compression != Compression::None {
                assert!(
                    record.len() < CHUNK_RECORD_HEADER_SIZE + CHUNK_RAW_BYTES,
                    "{compression:?} did not shrink flat chunk data"
                );
            }
            let decoded = decode_chunk_record(&record).unwrap();
            assert_eq!(decoded.chunk_x, -3);
            assert_eq!(decoded.chunk_z, 7);
            assert_eq!(decoded.blocks, chunk.blocks);
            assert_eq!(decoded.get_block(5, 64, 9), Some(42));
        }
    }

    #[test]
    fn corrupt_records_are_rejected() {
        let chunk = sample_chunk();
        let record = encode_chunk_record(&chunk, Compression::Lz4).unwrap();

        let mut bad_magic = record.clone();
        bad_magic[0] = 0;
        assert!(decode_chunk_record(&bad_magic).is_err());

        let mut bad_payload = record.clone();
        let last = bad_payload.len() - 1;
        bad_payload[last] ^= 0xff;
        assert!(decode_chunk_record(&bad_payload).is_err());

        assert!(decode_chunk_record(&record[..CHUNK_RECORD_HEADER_SIZE - 1]).is_err());
        let mut trailing = record.clone();
        trailing.push(0);
        assert!(decode_chunk_record(&trailing).is_err());
    }
}
