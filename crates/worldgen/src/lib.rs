//! World generation: noise, terrain, biomes, structures, carvers, decorators.

#![warn(rust_2018_idioms)]

pub mod biome;
pub mod carver;
pub mod decorator;
pub mod noise;
pub mod structure;

pub use biome::Biome;
pub use carver::Carver;
pub use decorator::Decorator;
pub use noise::NoiseGenerator;
pub use structure::Structure;

/// World generation configuration.
#[derive(Debug, Clone)]
pub struct WorldGenConfig {
    pub seed: u64,
    pub noise_scale: f64,
    pub sea_level: i32,
}

impl Default for WorldGenConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            noise_scale: 1.0,
            sea_level: 63,
        }
    }
}

/// World generator: produces chunks from configuration.
pub struct WorldGen {
    config: WorldGenConfig,
    noise: NoiseGenerator,
}

impl WorldGen {
    pub fn new(config: WorldGenConfig) -> Self {
        Self {
            noise: NoiseGenerator::new(config.seed),
            config: config.clone(),
        }
    }

    pub fn generate(&self, chunk_x: i32, chunk_z: i32) -> beryllium_world::Chunk {
        let _ = &self.config; // config used for future terrain generation
        let _ = &self.noise; // noise used for future terrain generation
        let mut chunk = beryllium_world::Chunk::new(chunk_x, chunk_z);
        // Flat stone platform at y=64 for now; real terrain comes from noise.
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 64, z, 1); // stone
            }
        }
        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worldgen_flat_platform() {
        let config = WorldGenConfig::default();
        let world_gen = WorldGen::new(config);
        let chunk = world_gen.generate(0, 0);
        assert_eq!(chunk.get_block(0, 64, 0), Some(1));
        assert_eq!(chunk.get_block(0, 63, 0), Some(0));
    }
}
