//! Skeleton mob - ranged archer that burns in daylight.
//! Shoots arrows at players from a distance.

use super::{MobStats, MobType};

/// Skeleton statistics.
pub const SKELETON_STATS: MobStats = MobStats {
    max_health: 20.0,
    movement_speed: 0.25,
    attack_damage: 2.0,
    attack_range: 8.0,
    detection_range: 16.0,
    spawn_weight: 0.7,
};

/// Create a new Skeleton mob component.
pub fn new_skeleton() -> super::MobComponent {
    super::MobComponent::new(MobType::Skeleton, SKELETON_STATS)
}

/// Check if a skeleton burns in daylight at the given light level.
pub fn burns_in_daylight(light_level: u8) -> bool {
    light_level > 7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skeleton_stats_defaults() {
        assert_eq!(SKELETON_STATS.max_health, 20.0);
        assert_eq!(SKELETON_STATS.attack_range, 8.0);
    }

    #[test]
    fn skeleton_burns_in_daylight() {
        assert!(burns_in_daylight(8));
        assert!(!burns_in_daylight(7));
    }
}
