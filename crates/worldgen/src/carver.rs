//! Carvers: cave and canyon generation.

#![warn(rust_2018_idioms)]

/// A carver carves out empty space in stone.
pub struct Carver;

impl Default for Carver {
    fn default() -> Self {
        Self::new()
    }
}

impl Carver {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carver_creates() {
        let _ = Carver::new();
    }
}
