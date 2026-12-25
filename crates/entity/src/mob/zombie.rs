//! Zombie mob - shambling undead that burns in daylight.
//! Burns in sunlight, attacks players on sight.

use super::{MobStats, MobType};

/// Zombie statistics.
pub const ZOMBIE_STATS: MobStats = MobStats {
    max_health: 20.0,
    movement_speed: 0.23,
    attack_damage: 2.0,
    attack_range: 1.0,
    detection_range: 16.0,
    spawn_weight: 0.8,
};

/// Create a new Zombie mob component.
pub fn new_zombie() -> super::MobComponent {
    super::MobComponent::new(MobType::Zombie, ZOMBIE_STATS)
}

/// Check if a zombie should burn in daylight at the given light level.
pub fn burns_in_daylight(light_level: u8) -> bool {
    light_level > 7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zombie_stats_defaults() {
        assert_eq!(ZOMBIE_STATS.max_health, 20.0);
        assert_eq!(ZOMBIE_STATS.movement_speed, 0.23);
    }

    #[test]
    fn zombie_burns_in_daylight() {
        assert!(burns_in_daylight(8));
        assert!(!burns_in_daylight(7));
    }
}
