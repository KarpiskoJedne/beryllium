//! Decorators: trees, plants, ores.

#![warn(rust_2018_idioms)]

/// A decorator places features in chunks.
pub struct Decorator;

impl Default for Decorator {
    fn default() -> Self {
        Self::new()
    }
}

impl Decorator {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorator_creates() {
        let _ = Decorator::new();
    }
}
