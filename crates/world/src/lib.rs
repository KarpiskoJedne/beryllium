//! chunks (16x16x16), palettes, collision bitmasks, regions/shards
//! (zero dependency on `protocol`!)

#![warn(rust_2018_idioms)]

pub mod chunk;
pub mod chunk_pos;
pub mod palette;
pub mod region;
pub mod world_gen;
pub mod async_gen;

pub use beryllium_core::Region;
pub use chunk::Chunk;
pub use chunk_pos::{ChunkPos, LruStamp};
pub use palette::Palette;
pub use region::RegionWorld;
pub use world_gen::{WorldGen, WorldGenManager, WorldGenType};
pub use async_gen::AsyncChunkGenerator;

#[cfg(test)]
mod tests {
    #[test]
    fn world_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
