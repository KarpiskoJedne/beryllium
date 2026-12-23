//! A 16x16x256 chunk with flat block storage and bitmask palette.

use crate::palette::Palette;
use beryllium_core::BlockPos;

/// Chunk dimensions.
pub const CHUNK_WIDTH: i32 = 16;
pub const CHUNK_HEIGHT: i32 = 256;
pub const CHUNK_DEPTH: i32 = 16;

/// A section of a chunk (16x16x16).
pub const SECTION_SIZE: i32 = 16;

/// A flat chunk: block states stored in a contiguous array with a palette.
#[derive(Debug, Clone)]
pub struct Chunk {
    pub chunk_x: i32,
    pub chunk_z: i32,
    /// Flat block-state index array: [y][z][x] flattened, len = 16*256*16.
    pub blocks: Vec<i32>,
    pub palette: Palette,
}

impl Chunk {
    pub fn new(chunk_x: i32, chunk_z: i32) -> Self {
        Self {
            chunk_x,
            chunk_z,
            blocks: vec![0; (CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH) as usize],
            palette: Palette::new(),
        }
    }

    /// Index into the flat block array from block position within the chunk.
    pub const fn index(x: i32, y: i32, z: i32) -> usize {
        ((y * CHUNK_DEPTH + z) * CHUNK_WIDTH + x) as usize
    }

    pub fn set_block(&mut self, x: i32, y: i32, z: i32, state: i32) {
        if !(0..CHUNK_WIDTH).contains(&x)
            || !(0..CHUNK_HEIGHT).contains(&y)
            || !(0..CHUNK_DEPTH).contains(&z)
        {
            return;
        }
        let idx = Self::index(x, y, z);
        self.blocks[idx] = state;
    }

    pub fn get_block(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        if !(0..CHUNK_WIDTH).contains(&x)
            || !(0..CHUNK_HEIGHT).contains(&y)
            || !(0..CHUNK_DEPTH).contains(&z)
        {
            return None;
        }
        let idx = Self::index(x, y, z);
        Some(self.blocks[idx])
    }

    /// Approximate heap bytes owned by this chunk (block array + palette).
    pub fn heap_bytes(&self) -> u64 {
        let blocks = (self.blocks.capacity() * std::mem::size_of::<i32>()) as u64;
        let palette = (self.palette.states.capacity() * std::mem::size_of::<i32>()) as u64;
        blocks.saturating_add(palette)
    }

    /// Convert a world BlockPos to chunk-local coordinates.
    pub fn to_local(pos: BlockPos, chunk_x: i32, chunk_z: i32) -> (i32, i32, i32) {
        let lx = pos.x - chunk_x * CHUNK_WIDTH;
        let lz = pos.z - chunk_z * CHUNK_DEPTH;
        (lx, pos.y, lz)
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_set_get() {
        let mut chunk = Chunk::new(0, 0);
        chunk.set_block(1, 64, 2, 42);
        assert_eq!(chunk.get_block(1, 64, 2), Some(42));
        assert_eq!(chunk.get_block(0, 0, 0), Some(0));
    }

    #[test]
    fn chunk_bounds() {
        let mut chunk = Chunk::new(0, 0);
        chunk.set_block(16, 64, 0, 1); // out of bounds x
        assert_eq!(chunk.get_block(16, 64, 0), None);
    }
}
