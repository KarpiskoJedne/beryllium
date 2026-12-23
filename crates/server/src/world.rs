//! In-memory world state for the Phase 4 vertical slice.
//!
//! Phase 4 owns one mutable spawn chunk so block changes can be applied in
//! place. Region sharding (Phase 5) will replace this with per-region chunk
//! ownership.

use beryllium_core::BlockPos;
use beryllium_protocol::packets::{BlockChange, MapChunk};
use beryllium_world::Chunk;
use beryllium_world::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use bytes::BytesMut;

/// In-memory world state owned by the simulation thread.
pub struct WorldState {
    /// The single mutable spawn chunk (chunk 0,0) for Phase 4.
    pub spawn_chunk: Chunk,
}

impl WorldState {
    /// Build a flat stone platform at y=64 in chunk (0, 0).
    pub fn new() -> Self {
        let mut chunk = Chunk::new(0, 0);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                chunk.set_block(x, 64, z, 1);
            }
        }
        Self { spawn_chunk: chunk }
    }

    /// Apply a block change in place (no reallocation).
    ///
    /// Returns `false` when the position is outside the loaded spawn chunk.
    pub fn apply_block_change(&mut self, change: &BlockChange) -> bool {
        let chunk_x = change.x.div_euclid(CHUNK_WIDTH);
        let chunk_z = change.z.div_euclid(CHUNK_DEPTH);
        if chunk_x != self.spawn_chunk.chunk_x || chunk_z != self.spawn_chunk.chunk_z {
            return false;
        }
        let (lx, ly, lz) = Chunk::to_local(
            BlockPos::new(change.x, change.y, change.z),
            chunk_x,
            chunk_z,
        );
        self.apply_local_block(lx, ly, lz, change.block_id)
    }

    fn apply_local_block(&mut self, lx: i32, y: i32, lz: i32, block_id: i32) -> bool {
        if !(0..CHUNK_WIDTH).contains(&lx)
            || !(0..CHUNK_HEIGHT).contains(&y)
            || !(0..CHUNK_DEPTH).contains(&lz)
        {
            return false;
        }
        if self.spawn_chunk.get_block(lx, y, lz).is_none() {
            return false;
        }
        self.spawn_chunk.set_block(lx, y, lz, block_id);
        true
    }

    /// Read a block at world coordinates, if it is inside the loaded chunk.
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        let chunk_x = x.div_euclid(CHUNK_WIDTH);
        let chunk_z = z.div_euclid(CHUNK_DEPTH);
        if chunk_x != self.spawn_chunk.chunk_x || chunk_z != self.spawn_chunk.chunk_z {
            return None;
        }
        let (lx, ly, lz) = Chunk::to_local(BlockPos::new(x, y, z), chunk_x, chunk_z);
        self.spawn_chunk.get_block(lx, ly, lz)
    }

    /// Encode the spawn chunk payload (without the outer packet frame).
    pub fn encode_map_chunk_payload(&self) -> BytesMut {
        // Simplified placeholder encoding: palette [air, stone]. Per-block
        // section serialization is completed with the storage phase.
        MapChunk::encode(self.spawn_chunk.chunk_x, self.spawn_chunk.chunk_z, &[0, 1])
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
            x: CHUNK_WIDTH,
            y: 64,
            z: 0,
            block_id: 0,
        };
        assert!(!world.apply_block_change(&out_of_chunk));

        let out_of_height = BlockChange {
            x: 0,
            y: CHUNK_HEIGHT,
            z: 0,
            block_id: 0,
        };
        assert!(!world.apply_block_change(&out_of_height));
    }
}
