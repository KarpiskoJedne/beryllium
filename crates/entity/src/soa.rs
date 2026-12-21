//! Structure-of-Arrays entity storage for cache-friendly iteration.

use beryllium_core::EntityId;

/// Component storage: positions (x, y, z).
#[derive(Debug, Default)]
pub struct Position {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

/// Component storage: velocities (vx, vy, vz).
#[derive(Debug, Default)]
pub struct Velocity {
    pub vx: Vec<f64>,
    pub vy: Vec<f64>,
    pub vz: Vec<f64>,
}

/// Entity type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    Player,
    Mob,
    Item,
    Projectile,
}

/// SoA entity storage: one Vec per component for cache-friendly iteration.
#[derive(Debug, Default)]
pub struct EntitySoA {
    pub ids: Vec<EntityId>,
    pub types: Vec<EntityType>,
    pub position: Position,
    pub velocity: Velocity,
    pub active: Vec<bool>,
}

impl EntitySoA {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn is_active(&self, index: usize) -> bool {
        self.active.get(index).copied().unwrap_or(false)
    }
}
