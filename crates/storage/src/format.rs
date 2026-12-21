//! Custom storage format specification (placeholder; implemented in Phase 6).

/// The on-disk storage format version.
pub const STORAGE_FORMAT_VERSION: u32 = 1;

/// Compression algorithm used for chunk records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Compression {
    #[default]
    None,
    Lz4,
    Zstd,
}

/// Storage format descriptor written to the file header.
#[derive(Debug, Clone)]
pub struct StorageFormat {
    pub version: u32,
    pub compression: Compression,
    pub chunk_record_size: usize,
}

impl Default for StorageFormat {
    fn default() -> Self {
        Self {
            version: STORAGE_FORMAT_VERSION,
            compression: Compression::default(),
            chunk_record_size: 0,
        }
    }
}
