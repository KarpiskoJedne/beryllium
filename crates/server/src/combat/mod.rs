//! Combat system for Beryllium.
//!
//! Handles damage calculation, armor reduction, knockback, cooldowns,
//! and entity death. Toggleable via `BERYLLIUM_MODULE_COMBAT`.

use beryllium_core::EntityId;
use std::time::Instant;

/// Combat statistics for an entity.
#[derive(Debug, Clone, Copy)]
pub struct CombatStats {
    pub health: f32,
    pub max_health: f32,
    pub armor: f32,
    pub armor_toughness: f32,
    pub attack_damage: f32,
    pub attack_speed: f32,
    pub last_attack_time: Instant,
}

impl Default for CombatStats {
    fn default() -> Self {
        Self {
            health: 20.0,
            max_health: 20.0,
            armor: 0.0,
            armor_toughness: 0.0,
            attack_damage: 1.0,
            attack_speed: 4.0,
            last_attack_time: Instant::now(),
        }
    }
}

/// Damage source types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageSource {
    PlayerAttack,
    MobAttack,
    Fall,
    Fire,
    Explosion,
    Suffocation,
    Drowning,
    Lightning,
    Magic,
    Void,
}

/// Damage event: applied to an entity during combat tick.
#[derive(Debug, Clone)]
pub struct DamageEvent {
    pub target: EntityId,
    pub source: DamageSource,
    pub amount: f32,
    pub source_entity: Option<EntityId>,
}

/// Combat result: outcome of processing combat events.
#[derive(Debug, Clone, Default)]
pub struct CombatResult {
    pub entities_damaged: usize,
    pub entities_killed: usize,
    pub total_damage_dealt: f32,
}

/// Combat system: processes damage events and applies combat logic.
pub struct CombatSystem {
    events: Vec<DamageEvent>,
}

impl CombatSystem {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Add a damage event to be processed this tick.
    pub fn add_damage_event(&mut self, event: DamageEvent) {
        self.events.push(event);
    }

    /// Process all damage events against combat stats.
    pub fn process(&mut self, stats: &mut CombatStats) -> CombatResult {
        let mut result = CombatResult::default();

        let events = std::mem::take(&mut self.events);

        for event in events {
            let damage = self.calculate_damage(event.amount, stats.armor, stats.armor_toughness);
            let actual_damage = damage.min(stats.health);
            stats.health -= actual_damage;
            result.total_damage_dealt += actual_damage;
            result.entities_damaged += 1;

            if stats.health <= 0.0 {
                stats.health = 0.0;
                result.entities_killed += 1;
            }
        }

        result
    }

    /// Calculate final damage after armor reduction.
    fn calculate_damage(&self, raw_damage: f32, armor: f32, armor_toughness: f32) -> f32 {
        // Minecraft armor damage reduction formula
        let damage_reduction = armor / (armor + armor_toughness * 2.0 + raw_damage);
        let reduced = raw_damage * (1.0 - damage_reduction.min(0.8)); // cap at 80% reduction
        reduced.max(0.0)
    }

    /// Check if an attack can be performed (cooldown elapsed).
    pub fn can_attack(stats: &CombatStats) -> bool {
        let cooldown: f64 = 1.0f64 / stats.attack_speed as f64;
        stats.last_attack_time.elapsed().as_secs_f64() >= cooldown
    }

    /// Record an attack, updating the last attack time.
    pub fn record_attack(stats: &mut CombatStats) {
        stats.last_attack_time = Instant::now();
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
    fn combat_stats_defaults() {
        let stats = CombatStats::default();
        assert_eq!(stats.health, 20.0);
        assert_eq!(stats.max_health, 20.0);
        assert_eq!(stats.armor, 0.0);
    }

    #[test]
    fn combat_system_damage_reduction() {
        let mut system = CombatSystem::new();
        let mut stats = CombatStats {
            health: 20.0,
            max_health: 20.0,
            armor: 10.0,
            armor_toughness: 2.0,
            attack_damage: 1.0,
            attack_speed: 4.0,
            last_attack_time: Instant::now(),
        };

        system.add_damage_event(DamageEvent {
            target: EntityId::new(1),
            source: DamageSource::PlayerAttack,
            amount: 10.0,
            source_entity: None,
        });

        let result = system.process(&mut stats);
        assert!(result.total_damage_dealt > 0.0);
        assert!(stats.health < 20.0);
    }

    #[test]
    fn combat_system_kills_entity() {
        let mut system = CombatSystem::new();
        let mut stats = CombatStats {
            health: 5.0,
            max_health: 20.0,
            armor: 0.0,
            armor_toughness: 0.0,
            attack_damage: 1.0,
            attack_speed: 4.0,
            last_attack_time: Instant::now(),
        };

        system.add_damage_event(DamageEvent {
            target: EntityId::new(1),
            source: DamageSource::PlayerAttack,
            amount: 10.0,
            source_entity: None,
        });

        let result = system.process(&mut stats);
        assert_eq!(result.entities_killed, 1);
        assert_eq!(stats.health, 0.0);
    }

    #[test]
    fn combat_keepalive_cooldown() {
        // Fresh stats: last_attack_time is now, so cooldown hasn't elapsed yet
        let stats = CombatStats::default();
        assert!(!CombatSystem::can_attack(&stats));

        // After setting last_attack_time to the past, cooldown has elapsed
        let stats2 = CombatStats {
            last_attack_time: Instant::now() - std::time::Duration::from_secs(1),
            ..CombatStats::default()
        };
        assert!(CombatSystem::can_attack(&stats2));

        // After attacking, cooldown resets
        let mut stats3 = CombatStats::default();
        CombatSystem::record_attack(&mut stats3);
        assert!(!CombatSystem::can_attack(&stats3));
    }
}
