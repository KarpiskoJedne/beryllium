//! Write-ahead log for crash-safe chunk writes (placeholder; Phase 6).

/// A single WAL entry describing a pending chunk mutation.
#[derive(Debug, Clone)]
pub struct WalEntry {
    pub seq: u64,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub data: Vec<u8>,
}
