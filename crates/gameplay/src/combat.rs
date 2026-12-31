//! Combat system: applies damage between nearby entities.

#![warn(rust_2018_idioms)]

/// Combat system.
pub struct CombatSystem;

impl CombatSystem {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CombatSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_system_creates() {
        let _ = CombatSystem::new();
    }
}
