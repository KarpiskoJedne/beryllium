//! Chunk position component for ECS storage.
//!
//! Tags a chunk entity with its (x, z) chunk coordinates so the ECS world
//! can look up chunks by position instead of a fixed slot table.

/// Chunk coordinates within a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
}

/// LRU access stamp component for chunk eviction ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LruStamp(pub u64);

/// Marker component: chunk is dirty and needs to be snapshotted to storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyChunk;
