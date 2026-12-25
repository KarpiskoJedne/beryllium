//! Spider mob - can climb walls and is neutral in daylight.
//! Becomes hostile when attacked or in darkness.

use super::{MobStats, MobType};

/// Spider statistics.
pub const SPIDER_STATS: MobStats = MobStats {
    max_health: 20.0,
    movement_speed: 0.25,
    attack_damage: 2.0,
    attack_range: 1.0,
    detection_range: 16.0,
    spawn_weight: 0.5,
};

/// Create a new Spider mob component.
pub fn new_spider() -> super::MobComponent {
    super::MobComponent::new(MobType::Spider, SPIDER_STATS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spider_stats_defaults() {
        assert_eq!(SPIDER_STATS.max_health, 20.0);
        assert_eq!(SPIDER_STATS.spawn_weight, 0.5);
    }
}
