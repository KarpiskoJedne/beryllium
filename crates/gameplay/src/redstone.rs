//! Redstone system.

#![warn(rust_2018_idioms)]

/// Redstone signal strength (0-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalStrength(pub u8);

impl SignalStrength {
    pub const MAX: SignalStrength = SignalStrength(15);
    pub const ZERO: SignalStrength = SignalStrength(0);
}

/// Redstone system: manages signal propagation.
pub struct RedstoneSystem;

impl Default for RedstoneSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl RedstoneSystem {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_strength_bounds() {
        assert_eq!(SignalStrength::MAX.0, 15);
        assert_eq!(SignalStrength::ZERO.0, 0);
    }
}
