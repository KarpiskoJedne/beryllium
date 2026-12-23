//! Region identifiers and region-owned chunk storage.

use crate::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, Chunk};
use beryllium_core::region::REGION_SIZE_CHUNKS;
use beryllium_core::{BlockPos, Region};

/// Number of chunk slots owned by one region (8×8 chunks).
const REGION_CHUNK_SLOTS: usize = (REGION_SIZE_CHUNKS * REGION_SIZE_CHUNKS) as usize;

/// A unique numeric identifier for a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RegionId(pub u64);

impl RegionId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for RegionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Chunks owned by a single region.
///
/// The slot table is fixed-size (one slot per chunk in the region grid), so
/// lookups do not allocate or hash. A region owns only chunks inside its
/// `REGION_SIZE_CHUNKS × REGION_SIZE_CHUNKS` bounds and rejects changes that
/// fall outside or target unloaded chunks.
#[derive(Debug)]
pub struct RegionWorld {
    pub region: Region,
    chunks: Vec<Option<Chunk>>,
    /// Monotonic access counter for LRU chunk eviction.
    access_clock: u64,
    /// Last access stamp per chunk slot (parallel to `chunks`).
    last_used: Vec<u64>,
}

impl RegionWorld {
    pub fn new(region: Region) -> Self {
        Self {
            region,
            chunks: (0..REGION_CHUNK_SLOTS).map(|_| None).collect(),
            access_clock: 0,
            last_used: vec![0; REGION_CHUNK_SLOTS],
        }
    }

    fn touch_slot(&mut self, slot: usize) {
        self.access_clock = self.access_clock.saturating_add(1);
        self.last_used[slot] = self.access_clock;
    }

    /// Mark a resident chunk as recently used (updates its LRU stamp).
    pub fn touch_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let Some(slot) = self.chunk_slot(chunk_x, chunk_z) else {
            return false;
        };
        if self.chunks[slot].is_none() {
            return false;
        }
        self.touch_slot(slot);
        true
    }

    fn chunk_slot(&self, chunk_x: i32, chunk_z: i32) -> Option<usize> {
        if !self.region.contains_chunk(chunk_x, chunk_z) {
            return None;
        }
        let (origin_x, origin_z) = self.region.chunk_origin();
        let local_x = chunk_x - origin_x;
        let local_z = chunk_z - origin_z;
        Some((local_z * REGION_SIZE_CHUNKS + local_x) as usize)
    }

    /// Insert a generated chunk if its coordinates belong to this region.
    pub fn insert_chunk(&mut self, chunk: Chunk) -> bool {
        let Some(slot) = self.chunk_slot(chunk.chunk_x, chunk.chunk_z) else {
            return false;
        };
        self.chunks[slot] = Some(chunk);
        self.touch_slot(slot);
        true
    }

    /// Create and insert a flat layer of `block_id` at height `y`.
    pub fn load_flat_chunk(&mut self, chunk_x: i32, chunk_z: i32, y: i32, block_id: i32) -> bool {
        let Some(slot) = self.chunk_slot(chunk_x, chunk_z) else {
            return false;
        };
        if !(0..CHUNK_HEIGHT).contains(&y) {
            return false;
        }
        let mut chunk = Chunk::new(chunk_x, chunk_z);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                chunk.set_block(x, y, z, block_id);
            }
        }
        self.chunks[slot] = Some(chunk);
        self.touch_slot(slot);
        true
    }

    pub fn chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        let slot = self.chunk_slot(chunk_x, chunk_z)?;
        self.chunks[slot].as_ref()
    }

    pub fn chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        let slot = self.chunk_slot(chunk_x, chunk_z)?;
        if self.chunks[slot].is_some() {
            self.touch_slot(slot);
        }
        self.chunks[slot].as_mut()
    }

    /// Remove and return a resident chunk (used by LRU eviction).
    pub fn remove_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        let slot = self.chunk_slot(chunk_x, chunk_z)?;
        self.last_used[slot] = 0;
        self.chunks[slot].take()
    }

    /// Coordinates of the least-recently-used resident chunk whose position is
    /// not protected by `protect` (typically the players' view distance).
    pub fn lru_victim<F>(&self, protect: F) -> Option<(i32, i32)>
    where
        F: Fn(i32, i32) -> bool,
    {
        let mut victim: Option<(u64, usize, i32, i32)> = None;
        for slot in 0..self.chunks.len() {
            let Some(chunk) = self.chunks[slot].as_ref() else {
                continue;
            };
            let (chunk_x, chunk_z) = (chunk.chunk_x, chunk.chunk_z);
            if protect(chunk_x, chunk_z) {
                continue;
            }
            let stamp = self.last_used[slot];
            let candidate = (stamp, slot, chunk_x, chunk_z);
            if victim.is_none_or(|current| (candidate.0, candidate.1) < (current.0, current.1)) {
                victim = Some(candidate);
            }
        }
        victim.map(|(_, _, chunk_x, chunk_z)| (chunk_x, chunk_z))
    }

    /// LRU access stamp of a resident chunk, if loaded.
    pub fn chunk_last_used(&self, chunk_x: i32, chunk_z: i32) -> Option<u64> {
        let slot = self.chunk_slot(chunk_x, chunk_z)?;
        self.chunks[slot].as_ref()?;
        Some(self.last_used[slot])
    }

    pub fn loaded_chunks(&self) -> usize {
        self.chunks.iter().filter(|chunk| chunk.is_some()).count()
    }

    /// Approximate heap bytes owned by this region's resident chunks.
    ///
    /// Counts the fixed slot table, LRU stamp table and each loaded chunk's
    /// block/palette buffers. Iterates the flat slot table without allocating.
    pub fn ram_bytes(&self) -> u64 {
        let table = (self.chunks.capacity() * std::mem::size_of::<Option<Chunk>>()) as u64;
        let stamps = (self.last_used.capacity() * std::mem::size_of::<u64>()) as u64;
        let chunks: u64 = self
            .chunks
            .iter()
            .filter_map(Option::as_ref)
            .map(Chunk::heap_bytes)
            .sum();
        table.saturating_add(stamps).saturating_add(chunks)
    }

    /// Read a block inside this region's loaded chunks.
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        let chunk_x = x.div_euclid(CHUNK_WIDTH);
        let chunk_z = z.div_euclid(CHUNK_DEPTH);
        let chunk = self.chunk(chunk_x, chunk_z)?;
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
        let Some(chunk) = self.chunk_mut(chunk_x, chunk_z) else {
            return false;
        };
        let (lx, ly, lz) = Chunk::to_local(BlockPos::new(x, y, z), chunk_x, chunk_z);
        if chunk.get_block(lx, ly, lz).is_none() {
            return false;
        }
        chunk.set_block(lx, ly, lz, block_id);
        true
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
