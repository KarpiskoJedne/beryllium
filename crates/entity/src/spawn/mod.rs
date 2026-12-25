//! Mob spawning system for Beryllium.
//!
//! Light-based mob spawning: mobs spawn in dark areas based on
//! per-region mob caps and spawn weights.

use crate::mob::{MobComponent, MobStats, MobType, creeper, skeleton, spider, zombie};
use std::collections::HashMap;

/// Spawn rule for a mob type.
#[derive(Debug, Clone)]
pub struct SpawnRule {
    pub kind: MobType,
    pub max_light_level: u8,
    pub min_light_level: u8,
    pub spawn_chance: f32,
    pub max_per_chunk: usize,
}

/// Default spawn rules for each mob type.
pub fn default_spawn_rules() -> Vec<SpawnRule> {
    vec![
        SpawnRule {
            kind: MobType::Zombie,
            max_light_level: 7,
            min_light_level: 0,
            spawn_chance: 0.8,
            max_per_chunk: 2,
        },
        SpawnRule {
            kind: MobType::Skeleton,
            max_light_level: 7,
            min_light_level: 0,
            spawn_chance: 0.7,
            max_per_chunk: 2,
        },
        SpawnRule {
            kind: MobType::Creeper,
            max_light_level: 7,
            min_light_level: 0,
            spawn_chance: 0.4,
            max_per_chunk: 1,
        },
        SpawnRule {
            kind: MobType::Spider,
            max_light_level: 7,
            min_light_level: 0,
            spawn_chance: 0.5,
            max_per_chunk: 1,
        },
    ]
}

/// Mob spawn manager: tracks per-region mob counts and decides what to spawn.
pub struct MobSpawnManager {
    rules: Vec<SpawnRule>,
    region_mob_counts: HashMap<(i32, i32), HashMap<MobType, usize>>,
}

impl MobSpawnManager {
    pub fn new() -> Self {
        Self {
            rules: default_spawn_rules(),
            region_mob_counts: HashMap::new(),
        }
    }

    /// Register a mob spawn in a region.
    pub fn register_spawn(&mut self, region_x: i32, region_z: i32, kind: MobType) {
        self.region_mob_counts
            .entry((region_x, region_z))
            .or_default()
            .entry(kind)
            .and_modify(|c| *c += 1)
            .or_insert(1);
    }

    /// Check if a mob of the given type can spawn in this region chunk.
    pub fn can_spawn(&self, region_x: i32, region_z: i32, kind: MobType) -> bool {
        let region_counts = self.region_mob_counts.get(&(region_x, region_z));
        let current_count = region_counts.and_then(|c| c.get(&kind)).unwrap_or(&0);

        let rule = self.rules.iter().find(|r| r.kind == kind);
        match rule {
            Some(r) => *current_count < r.max_per_chunk,
            None => false,
        }
    }

    /// Get the spawn chance for a mob type.
    pub fn spawn_chance(&self, kind: MobType) -> f32 {
        self.rules
            .iter()
            .find(|r| r.kind == kind)
            .map(|r| r.spawn_chance)
            .unwrap_or(0.0)
    }

    /// Get the maximum light level for a mob type.
    pub fn max_light_level(&self, kind: MobType) -> u8 {
        self.rules
            .iter()
            .find(|r| r.kind == kind)
            .map(|r| r.max_light_level)
            .unwrap_or(7)
    }

    /// Get the total mob count in a region.
    pub fn total_mobs_in_region(&self, region_x: i32, region_z: i32) -> usize {
        self.region_mob_counts
            .get(&(region_x, region_z))
            .map(|c| c.values().sum())
            .unwrap_or(0)
    }

    /// Get total mob count across all regions.
    pub fn total_mobs(&self) -> usize {
        self.region_mob_counts
            .values()
            .map(|c| c.values().sum::<usize>())
            .sum()
    }

    /// Get a reference to all spawn rules.
    pub fn rules(&self) -> &[SpawnRule] {
        &self.rules
    }
}

impl Default for MobSpawnManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Create a mob component from a mob type.
pub fn create_mob(kind: MobType) -> MobComponent {
    match kind {
        MobType::Zombie => zombie::new_zombie(),
        MobType::Skeleton => skeleton::new_skeleton(),
        MobType::Creeper => creeper::new_creeper(),
        MobType::Spider => spider::new_spider(),
        MobType::Player => MobComponent::new(
            MobType::Player,
            MobStats {
                max_health: 20.0,
                movement_speed: 0.25,
                attack_damage: 1.0,
                attack_range: 1.0,
                detection_range: 0.0,
                spawn_weight: 0.0,
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_spawn_rules_returns_correct_rules() {
        let rules = default_spawn_rules();
        assert_eq!(rules.len(), 4);
        assert_eq!(rules[0].kind, MobType::Zombie);
        assert_eq!(rules[0].max_light_level, 7);
    }

    #[test]
    fn spawn_manager_can_spawn() {
        let mut manager = MobSpawnManager::new();
        assert!(manager.can_spawn(0, 0, MobType::Zombie));

        // Register spawns up to the limit
        for _ in 0..2 {
            manager.register_spawn(0, 0, MobType::Zombie);
        }
        assert!(!manager.can_spawn(0, 0, MobType::Zombie));
    }

    #[test]
    fn create_mob_zombie() {
        let mob = create_mob(MobType::Zombie);
        assert_eq!(mob.kind, MobType::Zombie);
        assert_eq!(mob.stats.max_health, 20.0);
    }

    #[test]
    fn create_mob_creeper() {
        let mob = create_mob(MobType::Creeper);
        assert_eq!(mob.kind, MobType::Creeper);
        assert_eq!(mob.stats.attack_damage, 0.0);
    }
}
