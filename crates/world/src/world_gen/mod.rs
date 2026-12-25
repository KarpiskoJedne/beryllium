//! World generation module for Beryllium.
//!
//! Provides pluggable chunk generation strategies. The world generation
//! type is configured via `BERYLLIUM_WORLD_GEN` env var:
//! `flat`, `noise`, `biome`, or `none`.
//!
//! All generators run asynchronously on background threads; simulation
//! never blocks on chunk generation.

use crate::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, Chunk};

/// World generation type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorldGenType {
    #[default]
    Flat,
    Noise,
    Biome,
    None,
}

impl std::str::FromStr for WorldGenType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "flat" => Ok(Self::Flat),
            "noise" => Ok(Self::Noise),
            "biome" => Ok(Self::Biome),
            "none" => Ok(Self::None),
            other => Err(format!("invalid world gen type: {other}")),
        }
    }
}

/// Trait for world generation. Implement this to add new chunk generators.
pub trait WorldGen: Send + Sync {
    /// Generate a chunk at the given coordinates. Returns None if the chunk
    /// should remain unloaded.
    fn generate(&self, chunk_x: i32, chunk_z: i32) -> Option<Chunk>;

    /// Whether this generator requires async execution (true for noise/biome).
    fn is_async(&self) -> bool {
        false
    }
}

/// Flat stone platform generator (existing behavior).
pub struct FlatGen {
    height: i32,
    block_id: i32,
}

impl FlatGen {
    pub fn new(height: i32, block_id: i32) -> Self {
        Self { height, block_id }
    }
}

impl Default for FlatGen {
    fn default() -> Self {
        Self::new(64, 1) // stone at y=64
    }
}

impl WorldGen for FlatGen {
    fn generate(&self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        let mut chunk = Chunk::new(chunk_x, chunk_z);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                chunk.set_block(x, self.height, z, self.block_id);
            }
        }
        Some(chunk)
    }
}

/// Noise-based chunk generator using simple gradient noise.
pub struct NoiseGen {
    seed: u64,
    height: i32,
    scale: f64,
    octaves: u32,
}

impl NoiseGen {
    pub fn new(seed: u64, height: i32, scale: f64, octaves: u32) -> Self {
        Self {
            seed,
            height,
            scale,
            octaves,
        }
    }

    fn noise(&self, x: f64, z: f64) -> f64 {
        // Simple gradient noise using hash-based pseudo-random values
        let mut n = 0.0;
        for octave in 0..self.octaves {
            let amp = 0.5f64.powi(octave as i32);
            let nx = (x as i64).wrapping_add(self.seed as i64 * octave as i64);
            let nz = (z as i64).wrapping_add(self.seed as i64 * octave as i64);
            let hash = ((nx * 1271) ^ (nz * 773)) as f64;
            let hash = hash.sin() * 43758.5453;
            n += hash.fract() * amp;
        }
        n
    }
}

impl WorldGen for NoiseGen {
    fn generate(&self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        let mut chunk = Chunk::new(chunk_x, chunk_z);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                let wx = chunk_x * CHUNK_WIDTH + x;
                let wz = chunk_z * CHUNK_DEPTH + z;
                let noise_val = self.noise(wx as f64 * self.scale, wz as f64 * self.scale);
                let surface_y = (self.height as f64 + noise_val * 10.0) as i32;
                for y in 0..CHUNK_HEIGHT {
                    let block_id = if y > surface_y {
                        0 // air
                    } else {
                        1 // stone (surface or below)
                    };
                    chunk.set_block(x, y, z, block_id);
                }
            }
        }
        Some(chunk)
    }

    fn is_async(&self) -> bool {
        true
    }
}

/// Biome-based chunk generator with temperature/humidity zones.
pub struct BiomeGen {
    seed: u64,
    height: i32,
    scale: f64,
}

impl BiomeGen {
    pub fn new(seed: u64, height: i32, scale: f64) -> Self {
        Self {
            seed,
            height,
            scale,
        }
    }

    fn noise(&self, x: f64, z: f64) -> f64 {
        let nx = (x as i64).wrapping_add(self.seed as i64);
        let nz = (z as i64).wrapping_add(self.seed as i64);
        let hash = ((nx * 1271) ^ (nz * 773)) as f64;
        hash.sin() * 43758.5453
    }

    fn temperature(&self, x: f64, z: f64) -> f64 {
        self.noise(x * 0.01, z * 0.01)
    }

    fn humidity(&self, x: f64, z: f64) -> f64 {
        self.noise(x * 0.01 + 1000.0, z * 0.01 + 1000.0)
    }
}

impl WorldGen for BiomeGen {
    fn generate(&self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        let mut chunk = Chunk::new(chunk_x, chunk_z);
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                let wx = chunk_x * CHUNK_WIDTH + x;
                let wz = chunk_z * CHUNK_DEPTH + z;
                let temp = self.temperature(wx as f64, wz as f64);
                let humid = self.humidity(wx as f64, wz as f64);
                let noise_val = self.noise(wx as f64 * 0.1, wz as f64 * 0.1);
                let surface_y = (self.height as f64 + noise_val * 8.0 * self.scale) as i32;

                // Determine biome surface block based on temperature/humidity
                let surface_block = if temp > 0.5 && humid > 0.5 {
                    1 // jungle: grass
                } else if temp > 0.2 && humid < -0.2 {
                    2 // desert: sand
                } else {
                    1 // grass (taiga/plains)
                };

                for y in 0..CHUNK_HEIGHT {
                    let block_id = if y > surface_y {
                        0 // air
                    } else if y == surface_y {
                        surface_block
                    } else {
                        1 // stone
                    };
                    chunk.set_block(x, y, z, block_id);
                }
            }
        }
        Some(chunk)
    }

    fn is_async(&self) -> bool {
        true
    }
}

/// World generator manager: selects and manages the active generator.
pub struct WorldGenManager {
    generator: Box<dyn WorldGen>,
}

impl WorldGenManager {
    pub fn new(gen_type: WorldGenType, seed: u64, height: i32, _ore_density: f64) -> Self {
        let generator: Box<dyn WorldGen> = match gen_type {
            WorldGenType::Flat => Box::new(FlatGen::new(height, 1)),
            WorldGenType::Noise => Box::new(NoiseGen::new(seed, height, 0.01, 4)),
            WorldGenType::Biome => Box::new(BiomeGen::new(seed, height, 0.1)),
            WorldGenType::None => Box::new(NullGen),
        };
        Self { generator }
    }

    /// Generate a chunk at the given coordinates. Returns None if no chunk
    /// should be generated (e.g., WorldGenType::None).
    pub fn generate(&self, chunk_x: i32, chunk_z: i32) -> Option<Chunk> {
        self.generator.generate(chunk_x, chunk_z)
    }

    /// Whether this generator is async.
    pub fn is_async(&self) -> bool {
        self.generator.is_async()
    }
}

/// Null generator: produces no chunks.
struct NullGen;

impl WorldGen for NullGen {
    fn generate(&self, _chunk_x: i32, _chunk_z: i32) -> Option<Chunk> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_gen_creates_flat_chunk() {
        let generator = FlatGen::new(64, 1);
        let chunk = generator.generate(0, 0).unwrap();
        assert_eq!(chunk.get_block(0, 64, 0), Some(1));
        assert_eq!(chunk.get_block(0, 63, 0), Some(0)); // air below surface
    }

    #[test]
    fn noise_gen_is_async() {
        let generator = NoiseGen::new(12345, 64, 0.01, 4);
        assert!(generator.is_async());
    }

    #[test]
    fn biome_gen_is_async() {
        let generator = BiomeGen::new(12345, 64, 0.1);
        assert!(generator.is_async());
    }

    #[test]
    fn world_gen_type_from_str() {
        assert_eq!("flat".parse::<WorldGenType>().unwrap(), WorldGenType::Flat);
        assert_eq!(
            "noise".parse::<WorldGenType>().unwrap(),
            WorldGenType::Noise
        );
        assert_eq!(
            "biome".parse::<WorldGenType>().unwrap(),
            WorldGenType::Biome
        );
        assert_eq!("none".parse::<WorldGenType>().unwrap(), WorldGenType::None);
        assert!("invalid".parse::<WorldGenType>().is_err());
    }

    #[test]
    fn null_gen_returns_none() {
        let generator = NullGen;
        assert!(generator.generate(0, 0).is_none());
    }
}
