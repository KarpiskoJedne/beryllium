//! Fluids system.

#![warn(rust_2018_idioms)]

/// Fluid type identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FluidType {
    Water,
    Lava,
}

/// Fluid system: manages fluid flow and interactions.
pub struct FluidSystem;

impl Default for FluidSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl FluidSystem {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluid_types() {
        assert_eq!(FluidType::Water as u8, 0);
        assert_eq!(FluidType::Lava as u8, 1);
    }
}
