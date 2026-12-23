//! Spatial region identifiers for sharded simulation.
//!
//! A region owns a fixed square of chunks and is simulated by exactly one
//! thread. Coordinates are region-grid coordinates (not chunk or block
//! coordinates), using Euclidean division so negative coordinates map
//! consistently.

use crate::math::BlockPos;

/// Number of chunks along one edge of a region.
pub const REGION_SIZE_CHUNKS: i32 = 8;

/// Width of a chunk in blocks (16×16 horizontal).
pub const CHUNK_SIZE_BLOCKS: i32 = 16;

/// Number of blocks along one edge of a region.
pub const REGION_SIZE_BLOCKS: i32 = REGION_SIZE_CHUNKS * CHUNK_SIZE_BLOCKS;

/// A region-grid cell `(x, z)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Region {
    pub x: i32,
    pub z: i32,
}

impl Region {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// Region containing the given chunk coordinate.
    pub fn from_chunk(chunk_x: i32, chunk_z: i32) -> Self {
        Self {
            x: chunk_x.div_euclid(REGION_SIZE_CHUNKS),
            z: chunk_z.div_euclid(REGION_SIZE_CHUNKS),
        }
    }

    /// Region containing the given block position.
    pub fn from_block(pos: BlockPos) -> Self {
        Self {
            x: pos.x.div_euclid(REGION_SIZE_BLOCKS),
            z: pos.z.div_euclid(REGION_SIZE_BLOCKS),
        }
    }

    pub fn contains_chunk(self, chunk_x: i32, chunk_z: i32) -> bool {
        Self::from_chunk(chunk_x, chunk_z) == self
    }

    pub fn contains_block(self, pos: BlockPos) -> bool {
        Self::from_block(pos) == self
    }

    /// Chunk coordinates of this region's minimum-corner chunk.
    pub const fn chunk_origin(self) -> (i32, i32) {
        (self.x * REGION_SIZE_CHUNKS, self.z * REGION_SIZE_CHUNKS)
    }

    /// Stable pack of the region grid coordinates for profiler snapshots.
    pub const fn packed_id(self) -> u64 {
        ((self.x as u32 as u64) << 32) | (self.z as u32 as u64)
    }
}

impl std::fmt::Display for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "region({}, {})", self.x, self.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_partition_chunks_and_blocks() {
        assert_eq!(Region::from_chunk(0, 0), Region::new(0, 0));
        assert_eq!(Region::from_chunk(7, 7), Region::new(0, 0));
        assert_eq!(Region::from_chunk(8, 0), Region::new(1, 0));
        assert_eq!(Region::from_chunk(-1, -1), Region::new(-1, -1));

        let pos = BlockPos::new(127, 64, 127);
        assert_eq!(Region::from_block(pos), Region::new(0, 0));
        assert_eq!(
            Region::from_block(BlockPos::new(128, 64, 0)),
            Region::new(1, 0)
        );
        assert_eq!(
            Region::from_block(BlockPos::new(-1, 64, 0)),
            Region::new(-1, 0)
        );
        assert!(Region::new(0, 0).contains_block(pos));
        assert!(!Region::new(0, 0).contains_block(BlockPos::new(128, 64, 0)));
    }

    #[test]
    fn packed_region_id_is_unique_for_signed_grid() {
        assert_ne!(Region::new(0, 0).packed_id(), Region::new(1, 0).packed_id());
        assert_ne!(
            Region::new(-1, 0).packed_id(),
            Region::new(0, -1).packed_id()
        );
        assert_eq!(
            Region::new(-1, 2).packed_id(),
            Region::new(-1, 2).packed_id()
        );
    }

    #[test]
    fn chunk_origin_matches_region_grid() {
        assert_eq!(Region::new(0, 0).chunk_origin(), (0, 0));
        assert_eq!(Region::new(2, -1).chunk_origin(), (16, -8));
    }
}
