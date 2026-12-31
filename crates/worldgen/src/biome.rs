//! Biome definitions.

#![warn(rust_2018_idioms)]

/// A biome with temperature, humidity, and other properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biome {
    pub id: u32,
    pub name: &'static str,
    pub temperature: f64,
    pub humidity: f64,
    pub has_precipitation: bool,
}

impl Biome {
    pub const PLAINS: Biome = Biome {
        id: 1,
        name: "plains",
        temperature: 0.8,
        humidity: 0.4,
        has_precipitation: true,
    };

    pub const DESERT: Biome = Biome {
        id: 2,
        name: "desert",
        temperature: 2.0,
        humidity: 0.0,
        has_precipitation: false,
    };

    pub const TAIGA: Biome = Biome {
        id: 3,
        name: "taiga",
        temperature: -0.5,
        humidity: 0.8,
        has_precipitation: true,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biomes_have_different_temps() {
        const { assert!(Biome::DESERT.temperature > Biome::TAIGA.temperature) };
    }
}
