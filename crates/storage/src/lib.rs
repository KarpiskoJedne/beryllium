//! Custom binary world storage: per-chunk records (None/LZ4/Zstd), CoW/WAL,
//! io_uring-backed background I/O threads.

#![warn(rust_2018_idioms)]

pub mod backend;
pub mod format;
pub mod store;
pub mod wal;

pub use backend::{AnvilBackend, BrstBackend, IoContext, StorageBackend, StorageStats};
pub use format::{
    CHUNK_RECORD_HEADER_SIZE, Compression, StorageFormat, checksum32, decode_chunk_record,
    encode_chunk_record,
};
pub use store::{
    LoadedChunk, Storage, StorageConfig, StorageError, StorageHandle, chunk_record_relative_path,
};
