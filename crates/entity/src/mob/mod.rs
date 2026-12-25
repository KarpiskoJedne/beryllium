//! Mob entity modules for Beryllium.
//!
//! Each mob type is its own module, toggleable via configuration.
//! Mobs extend the base Entity component model with AI behavior,
//! pathfinding, and combat capabilities.

pub mod creeper;
pub mod skeleton;
pub mod spider;
pub mod zombie;

/// Base mob statistics shared across all mob types.
#[derive(Debug, Clone, Copy)]
pub struct MobStats {
    pub max_health: f32,
    pub movement_speed: f32,
    pub attack_damage: f32,
    pub attack_range: f32,
    pub detection_range: f32,
    pub spawn_weight: f32,
}

impl Default for MobStats {
    fn default() -> Self {
        Self {
            max_health: 20.0,
            movement_speed: 0.25,
            attack_damage: 2.0,
            attack_range: 1.0,
            detection_range: 16.0,
            spawn_weight: 1.0,
        }
    }
}

/// Mob type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MobType {
    Zombie,
    Skeleton,
    Creeper,
    Spider,
    Player,
}

/// Mob AI state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobAIState {
    Idle,
    Wandering,
    ChasingPlayer,
    Attacking,
    Fleeing,
    Sleeping,
}

/// Mob component: stored in ECS for all mob entities.
#[derive(Debug, Clone)]
pub struct MobComponent {
    pub kind: MobType,
    pub stats: MobStats,
    pub health: f32,
    pub ai_state: MobAIState,
    pub target_entity: Option<beryllium_core::EntityId>,
    pub ticks_existed: u32,
}

impl MobComponent {
    pub fn new(kind: MobType, stats: MobStats) -> Self {
        Self {
            kind,
            stats,
            health: stats.max_health,
            ai_state: MobAIState::Idle,
            target_entity: None,
            ticks_existed: 0,
        }
    }
}

/// Base mob entity component data shared across all mob types.
pub struct MobEntityData {
    pub kind: MobType,
    pub stats: MobStats,
}
