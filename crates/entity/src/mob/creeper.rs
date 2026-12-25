//! Creeper mob - stealthy explosive that sneaks up on players.
//! Explodes when close, deals area damage.

use super::{MobStats, MobType};

/// Creeper statistics.
pub const CREEPER_STATS: MobStats = MobStats {
    max_health: 20.0,
    movement_speed: 0.25,
    attack_damage: 0.0,
    attack_range: 0.0,
    detection_range: 16.0,
    spawn_weight: 0.4,
};

/// Create a new Creeper mob component.
pub fn new_creeper() -> super::MobComponent {
    super::MobComponent::new(MobType::Creeper, CREEPER_STATS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creeper_stats_defaults() {
        assert_eq!(CREEPER_STATS.max_health, 20.0);
        assert_eq!(CREEPER_STATS.attack_damage, 0.0);
    }
}
