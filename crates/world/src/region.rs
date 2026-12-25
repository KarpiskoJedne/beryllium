//! Region identifiers and region-owned chunk storage.
//!
//! Chunks are stored in an ECS `World` (one entity per chunk, with
//! `ChunkPos` + `Chunk` + `LruStamp` components) instead of a fixed slot
//! table. Lookups are O(chunks) but a region holds at most 64 chunks, so
//! this is effectively constant-time. The ECS storage generalizes to any
//! component type and removes the fixed 64-chunk cap.

use crate::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, Chunk};
use crate::chunk_pos::{ChunkPos, DirtyChunk, LruStamp};
use beryllium_core::ecs::{Component, World};
use beryllium_core::{BlockPos, EntityId, Region};

/// Chunks owned by a single region.
///
/// A region owns only chunks inside its `REGION_SIZE_CHUNKS × REGION_SIZE_CHUNKS`
/// bounds and rejects changes that fall outside or target unloaded chunks.
pub struct RegionWorld {
    pub region: Region,
    world: World,
    /// Monotonic access counter for LRU chunk eviction.
    access_clock: u64,
}

impl RegionWorld {
    pub fn new(region: Region) -> Self {
        Self {
            region,
            world: World::new(),
            access_clock: 0,
        }
    }

    /// Find the entity for a chunk at `(chunk_x, chunk_z)`, if loaded.
    fn find_chunk_entity(&self, chunk_x: i32, chunk_z: i32) -> Option<EntityId> {
        for (entity, pos) in self.world.query::<ChunkPos>().iter() {
            if pos.x == chunk_x && pos.z == chunk_z {
                return Some(*entity);
            }
        }
        None
    }

    /// Mark a resident chunk as recently used (updates its LRU stamp).
    pub fn touch_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let Some(entity) = self.find_chunk_entity(chunk_x, chunk_z) else {
            return false;
        };
        self.access_clock = self.access_clock.saturating_add(1);
        if let Some(stamp) = self.world.get_mut::<LruStamp>(entity) {
            stamp.0 = self.access_clock;
        }
        true
    }

    /// Create and insert a flat layer of `block_id` at height `y`.
    pub fn load_flat_chunk(&mut self, chunk_x: i32, chunk_z: i32, y: i32, block_id: i32) -> bool {
        if !self.region.contains_chunk(chunk_x, chunk_z) {
            return false;
        }
        if !(0..CHUNK_HEIGHT).contains(&y) {
            return false;
        }
        if self.find_chunk_entity(chunk_x, chunk_z).is_some() {
            return false;
        }
        let mut chunk = Chunk::new(chunk_x, chunk_z);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                chunk.set_block(x, y, z, block_id);
            }
        }
        self.access_clock = self.access_clock.saturating_add(1);
        let entity = self.world.spawn();
        self.world
            .add_component(entity, ChunkPos::new(chunk_x, chunk_z));
        self.world.add_component(entity, chunk);
        self.world
            .add_component(entity, LruStamp(self.access_clock));
        true
    }

    pub fn chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        let entity = self.find_chunk_entity(chunk_x, chunk_z)?;
        self.world.get::<Chunk>(entity)
    }

    pub fn chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        // Find the entity first so the immutable query borrow ends before
        // we mutably borrow the world again.
        let entity = self.find_chunk_entity(chunk_x, chunk_z)?;
        self.access_clock = self.access_clock.saturating_add(1);
        if let Some(stamp) = self.world.get_mut::<LruStamp>(entity) {
            stamp.0 = self.access_clock;
        }
        self.world.get_mut::<Chunk>(entity)
    }

    /// Insert a generated chunk if its coordinates belong to this region.
    pub fn insert_chunk(&mut self, chunk: Chunk) -> bool {
        if !self.region.contains_chunk(chunk.chunk_x, chunk.chunk_z) {
            return false;
        }
        if self
            .find_chunk_entity(chunk.chunk_x, chunk.chunk_z)
            .is_some()
        {
            return false;
        }
        self.access_clock = self.access_clock.saturating_add(1);
        let entity = self.world.spawn();
        self.world
            .add_component(entity, ChunkPos::new(chunk.chunk_x, chunk.chunk_z));
        self.world.add_component(entity, chunk);
        self.world
            .add_component(entity, LruStamp(self.access_clock));
        true
    }

    /// Remove and return a resident chunk (used by LRU eviction).
    pub fn remove_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        let entity = self.find_chunk_entity(chunk_x, chunk_z)?;
        let chunk = self.world.remove_component::<Chunk>(entity)?;
        self.world.remove_component::<ChunkPos>(entity);
        self.world.remove_component::<LruStamp>(entity);
        self.world.despawn(entity);
        Some(chunk)
    }

    /// Coordinates of the least-recently-used resident chunk whose position is
    /// not protected by `protect` (typically the players' view distance).
    pub fn lru_victim<F>(&self, protect: F) -> Option<(i32, i32)>
    where
        F: Fn(i32, i32) -> bool,
    {
        let mut victim: Option<(u64, i32, i32)> = None; // (stamp, x, z)
        for (entity, _chunk) in self.world.query::<Chunk>().iter() {
            let pos = self.world.get::<ChunkPos>(*entity)?;
            if protect(pos.x, pos.z) {
                continue;
            }
            let stamp = self.world.get::<LruStamp>(*entity)?.0;
            let candidate = (stamp, pos.x, pos.z);
            if victim.is_none_or(|current| candidate < current) {
                victim = Some(candidate);
            }
        }
        victim.map(|(_, x, z)| (x, z))
    }

    /// Iterate over all loaded chunk positions.
    pub fn iter_chunk_positions(&self) -> Vec<(i32, i32)> {
        self.world
            .query::<ChunkPos>()
            .iter()
            .map(|(_, pos)| (pos.x, pos.z))
            .collect()
    }

    /// LRU access stamp of a resident chunk, if loaded.
    pub fn chunk_last_used(&self, chunk_x: i32, chunk_z: i32) -> Option<u64> {
        let entity = self.find_chunk_entity(chunk_x, chunk_z)?;
        self.world.get::<LruStamp>(entity).map(|s| s.0)
    }

    pub fn loaded_chunks(&self) -> usize {
        self.world.query::<Chunk>().len()
    }

    /// Approximate heap bytes owned by this region's resident chunks.
    ///
    /// Counts each chunk's block/palette buffers plus the per-chunk ECS
    /// component overhead (`ChunkPos` + `LruStamp` = 16 bytes per chunk).
    /// Iterates the ECS query without allocating.
    pub fn ram_bytes(&self) -> u64 {
        let chunk_count = self.world.query::<Chunk>().len() as u64;
        let component_overhead = chunk_count * 16; // ChunkPos(8) + LruStamp(8)
        let chunks: u64 = self
            .world
            .query::<Chunk>()
            .iter()
            .map(|(_, chunk)| chunk.heap_bytes())
            .sum();
        chunks.saturating_add(component_overhead)
    }

    /// Read a block inside this region's loaded chunks.
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        let chunk_x = x.div_euclid(CHUNK_WIDTH);
        let chunk_z = z.div_euclid(CHUNK_DEPTH);
        let entity = self.find_chunk_entity(chunk_x, chunk_z)?;
        let chunk = self.world.get::<Chunk>(entity)?;
        let (lx, ly, lz) = Chunk::to_local(BlockPos::new(x, y, z), chunk_x, chunk_z);
        chunk.get_block(lx, ly, lz)
    }

    /// Apply a block change in place if the position is in a loaded chunk.
    pub fn apply_block_change(&mut self, x: i32, y: i32, z: i32, block_id: i32) -> bool {
        if !(0..CHUNK_HEIGHT).contains(&y) {
            return false;
        }
        let chunk_x = x.div_euclid(CHUNK_WIDTH);
        let chunk_z = z.div_euclid(CHUNK_DEPTH);
        let Some(entity) = self.find_chunk_entity(chunk_x, chunk_z) else {
            return false;
        };

        // Touch the chunk (update LRU stamp)
        self.access_clock = self.access_clock.saturating_add(1);
        if let Some(stamp) = self.world.get_mut::<LruStamp>(entity) {
            stamp.0 = self.access_clock;
        }

        let Some(chunk) = self.world.get_mut::<Chunk>(entity) else {
            return false;
        };
        let (lx, ly, lz) = Chunk::to_local(BlockPos::new(x, y, z), chunk_x, chunk_z);
        if chunk.get_block(lx, ly, lz).is_none() {
            return false;
        }
        chunk.set_block(lx, ly, lz, block_id);
        // Mark the chunk dirty for background save.
        self.world.add_component(entity, DirtyChunk);
        true
    }

    /// Mark a resident chunk as dirty (needs background save).
    pub fn mark_dirty(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let Some(entity) = self.find_chunk_entity(chunk_x, chunk_z) else {
            return false;
        };
        if self.world.get::<DirtyChunk>(entity).is_some() {
            return true;
        }
        self.world.add_component(entity, DirtyChunk);
        true
    }

    /// Check whether a resident chunk is dirty.
    pub fn is_dirty(&self, chunk_x: i32, chunk_z: i32) -> bool {
        let Some(entity) = self.find_chunk_entity(chunk_x, chunk_z) else {
            return false;
        };
        self.world.get::<DirtyChunk>(entity).is_some()
    }

    /// Clear the dirty flag on a resident chunk (after it has been saved).
    pub fn clear_dirty(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let Some(entity) = self.find_chunk_entity(chunk_x, chunk_z) else {
            return false;
        };
        self.world.remove_component::<DirtyChunk>(entity);
        true
    }

    /// Entities of all dirty chunks, for round-robin snapshot saving.
    pub fn dirty_chunk_entities(&self) -> Vec<EntityId> {
        self.world
            .query::<DirtyChunk>()
            .iter()
            .map(|(entity, _)| *entity)
            .collect()
    }
}

/// Generic component accessors for `RegionWorld`, delegating to the inner ECS
/// world. Used by `RegionShard` for dirty-chunk tracking and chunk position
/// lookups.
impl RegionWorld {
    /// Get a reference to a component on a chunk entity.
    pub fn get_component<T: Component>(&self, entity: EntityId) -> Option<&T> {
        self.world.get(entity)
    }

    /// Get a mutable reference to a component on a chunk entity.
    pub fn get_component_mut<T: Component>(&mut self, entity: EntityId) -> Option<&mut T> {
        self.world.get_mut(entity)
    }

    /// Remove a component from a chunk entity, returning it if present.
    pub fn remove_component<T: Component>(&mut self, entity: EntityId) -> Option<T> {
        self.world.remove_component(entity)
    }
}

impl Default for RegionWorld {
    fn default() -> Self {
        Self::new(Region::new(0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_world_applies_edits_in_place() {
        let mut world = RegionWorld::new(Region::new(0, 0));
        assert!(world.load_flat_chunk(0, 0, 64, 1));
        assert_eq!(world.loaded_chunks(), 1);
        assert_eq!(world.block_at(3, 64, 7), Some(1));
        assert!(world.apply_block_change(3, 64, 7, 9));
        assert_eq!(world.block_at(3, 64, 7), Some(9));
    }

    #[test]
    fn region_world_rejects_foreign_chunks_and_unloaded_blocks() {
        let mut world = RegionWorld::new(Region::new(0, 0));
        assert!(!world.load_flat_chunk(8, 0, 64, 1));
        let mut foreign = Chunk::new(8, 0);
        foreign.set_block(0, 0, 0, 1);
        assert!(!world.insert_chunk(foreign));
        assert!(!world.apply_block_change(0, 64, 0, 2));
        assert_eq!(world.block_at(0, 64, 0), None);

        assert!(world.load_flat_chunk(0, 0, 64, 1));
        assert!(!world.apply_block_change(16, 64, 0, 2));
        assert!(!world.apply_block_change(0, 256, 0, 2));
    }

    #[test]
    fn region_world_tracks_lru_and_removes_victims() {
        let mut world = RegionWorld::new(Region::new(0, 0));
        assert!(world.load_flat_chunk(0, 0, 64, 1));
        assert!(world.load_flat_chunk(1, 0, 64, 1));
        assert!(world.load_flat_chunk(2, 0, 64, 1));

        // Touch (0, 0) via an in-place edit so (1, 0) becomes least recent.
        assert!(world.apply_block_change(0, 64, 0, 5));
        assert!(world.touch_chunk(2, 0));
        assert_eq!(world.lru_victim(|_, _| false), Some((1, 0)));
        assert_eq!(world.lru_victim(|cx, cz| (cx, cz) == (1, 0)), Some((0, 0)));

        let removed = world.remove_chunk(1, 0).expect("victim removed");
        assert_eq!(removed.chunk_x, 1);
        assert!(!world.remove_chunk(1, 0).is_some());
        assert_eq!(world.loaded_chunks(), 2);
        assert!(world.chunk(1, 0).is_none());
    }

    #[test]
    fn region_slots_cover_negative_regions() {
        let mut world = RegionWorld::new(Region::new(-1, -1));
        assert!(world.load_flat_chunk(-1, -1, 64, 1));
        assert_eq!(world.block_at(-1, 64, -1), Some(1));
        assert_eq!(world.block_at(0, 64, 0), None);
    }
}
