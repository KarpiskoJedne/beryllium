//! In-memory world state for single-region tick tests.
//!
//! Region sharding owns per-region `RegionWorld` instances on dedicated
//! simulation threads; this wrapper exposes the spawn region for the Phase 4
//! network tick compatibility path.

use beryllium_core::{BlockPos, Region};
use beryllium_protocol::packets::{BlockChange, MapChunk};
use beryllium_world::RegionWorld;
use bytes::BytesMut;

/// Spawn region (region grid 0,0; chunks 0..8 × 0..8).
pub const SPAWN_REGION: Region = Region::new(0, 0);

/// In-memory world state owned by the simulation thread.
pub struct WorldState {
    /// Region containing the spawn chunk (0, 0).
    pub spawn_region: RegionWorld,
}

impl WorldState {
    /// Build a flat stone platform at y=64 in chunk (0, 0).
    pub fn new() -> Self {
        let mut spawn_region = RegionWorld::new(SPAWN_REGION);
        let loaded = spawn_region.load_flat_chunk(0, 0, 64, 1);
        debug_assert!(loaded, "spawn chunk must lie inside spawn region");
        Self { spawn_region }
    }

    /// Apply a block change in place (no reallocation).
    ///
    /// Returns `false` when the position is outside the loaded spawn chunk.
    pub fn apply_block_change(&mut self, change: &BlockChange) -> bool {
        self.spawn_region
            .apply_block_change(change.x, change.y, change.z, change.block_id)
    }

    /// Read a block at world coordinates, if it is inside a loaded chunk.
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        self.spawn_region.block_at(x, y, z)
    }

    /// Encode the spawn chunk payload (without the outer packet frame).
    pub fn encode_map_chunk_payload(&self) -> BytesMut {
        // Simplified placeholder encoding: palette [air, stone]. Per-block
        // section serialization is completed with the storage phase.
        let (chunk_x, chunk_z) = self
            .spawn_region
            .chunk(0, 0)
            .map(|chunk| (chunk.chunk_x, chunk.chunk_z))
            .unwrap_or((0, 0));
        MapChunk::encode(chunk_x, chunk_z, &[0, 1])
    }

    /// Region containing a block position.
    pub fn region_at(&self, pos: BlockPos) -> Region {
        Region::from_block(pos)
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_applies_block_change_in_place() {
        let mut world = WorldState::new();
        assert_eq!(world.block_at(3, 64, 7), Some(1));

        let changed = world.apply_block_change(&BlockChange {
            x: 3,
            y: 64,
            z: 7,
            block_id: 0,
        });
        assert!(changed);
        assert_eq!(world.block_at(3, 64, 7), Some(0));
    }

    #[test]
    fn world_rejects_block_change_outside_loaded_chunk() {
        let mut world = WorldState::new();
        let out_of_chunk = BlockChange {
            x: 16,
            y: 64,
            z: 0,
            block_id: 0,
        };
        assert!(!world.apply_block_change(&out_of_chunk));

        let out_of_height = BlockChange {
            x: 0,
            y: 256,
            z: 0,
            block_id: 0,
        };
        assert!(!world.apply_block_change(&out_of_height));
    }
}
