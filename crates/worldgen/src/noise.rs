//! Noise generation for terrain.

#![warn(rust_2018_idioms)]

/// Simple noise generator for terrain heightmaps.
pub struct NoiseGenerator {
    seed: u64,
}

impl NoiseGenerator {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    pub fn noise2d(&self, x: f64, z: f64) -> f64 {
        // Simple deterministic noise based on seed and position
        let n = ((x * 12.9898 + z * 78.233 + self.seed as f64) * 43758.5453).fract();
        n * 2.0 - 1.0
    }

    pub fn height_at(&self, chunk_x: i32, chunk_z: i32, x: i32, z: i32) -> i32 {
        let world_x = chunk_x * 16 + x;
        let world_z = chunk_z * 16 + z;
        let n = self.noise2d(world_x as f64 * 0.1, world_z as f64 * 0.1);
        (64.0 + n * 8.0) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_deterministic() {
        let n1 = NoiseGenerator::new(42);
        let n2 = NoiseGenerator::new(42);
        assert_eq!(n1.noise2d(0.0, 0.0), n2.noise2d(0.0, 0.0));
    }

    #[test]
    fn noise_differs_by_seed() {
        let n1 = NoiseGenerator::new(1);
        let n2 = NoiseGenerator::new(2);
        assert_ne!(n1.noise2d(0.0, 0.0), n2.noise2d(0.0, 0.0));
    }
}
