//! ECS component types for entities.
//!
//! These components are stored in the ECS `World` (in `core`) and used by
//! gameplay systems in `server`. Keeping them in `entity` avoids a
//! dependency cycle: `server` depends on both `entity` and `world`, while
//! `entity` depends only on `core`.
//!
//! The `Component` trait has a blanket impl in `core` for all
//! `Send + Sync + 'static` types, so no manual impls are needed here.

use beryllium_core::EntityId;

/// Entity position in world coordinates (blocks).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Position {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

/// Entity velocity in blocks per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Velocity {
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
}

impl Velocity {
    pub const fn new(vx: f64, vy: f64, vz: f64) -> Self {
        Self { vx, vy, vz }
    }
}

/// Entity type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityTypeComponent {
    pub kind: super::soa::EntityType,
}

/// Entity simulation flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntityFlagsComponent {
    pub flags: super::soa::EntityFlags,
}

/// Owner entity ID for projectiles, items, etc. (used for collision filtering).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    pub owner_id: EntityId,
}

/// Entity health: current hit points out of max.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub const fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn is_alive(self) -> bool {
        self.current > 0.0
    }

    pub fn take_damage(self, amount: f32) -> Self {
        Self {
            current: (self.current - amount).max(0.0),
            max: self.max,
        }
    }

    pub fn heal(self, amount: f32) -> Self {
        Self {
            current: (self.current + amount).min(self.max),
            max: self.max,
        }
    }
}
