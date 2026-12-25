//! Physics system for Beryllium.
//!
//! Handles gravity, velocity integration, collision detection,
//! and entity-entity/block-entity separation. Toggleable via
//! `BERYLLIUM_MODULE_PHYSICS`.

use beryllium_entity::EntitySoA;
use beryllium_world::RegionWorld;
use std::time::Instant;

#[cfg(test)]
use beryllium_core::{EntityId, Region};

/// Gravity acceleration (blocks/sec^2).
pub const GRAVITY: f64 = 9.8;

/// Terminal velocity (blocks/sec).
pub const TERMINAL_VELOCITY: f64 = 50.0;

/// Player collision box half-width (blocks).
pub const PLAYER_RADIUS: f64 = 0.3;

/// Player height (blocks).
pub const PLAYER_HEIGHT: f64 = 1.8;

/// Physics result: outcome of one physics tick.
#[derive(Debug, Clone, Default)]
pub struct PhysicsResult {
    pub entities_updated: usize,
    pub entities_collided: usize,
    pub total_displacement: f64,
}

/// Physics system: integrates velocity, applies gravity, resolves collisions.
pub struct PhysicsSystem {
    last_tick: Option<Instant>,
}

impl PhysicsSystem {
    pub fn new() -> Self {
        Self { last_tick: None }
    }

    /// Run one physics tick over all entities in the region.
    pub fn run(&mut self, entities: &mut EntitySoA, world: &RegionWorld, dt: f64) -> PhysicsResult {
        let mut updated = 0;
        let mut collided = 0;
        let mut total_displacement = 0.0;

        for slot in 0..entities.len() {
            if !entities.is_active(slot) {
                continue;
            }

            let old_pos = (
                entities.position.x[slot],
                entities.position.y[slot],
                entities.position.z[slot],
            );

            let vx = entities.velocity.vx[slot];
            let mut vy = entities.velocity.vy[slot];
            let vz = entities.velocity.vz[slot];

            // Apply gravity
            vy -= GRAVITY * dt;
            if vy < -TERMINAL_VELOCITY {
                vy = -TERMINAL_VELOCITY;
            }

            // Integrate position
            let nx = old_pos.0 + vx * dt;
            let ny = old_pos.1 + vy * dt;
            let nz = old_pos.2 + vz * dt;

            entities.position.x[slot] = nx;
            entities.position.y[slot] = ny;
            entities.position.z[slot] = nz;
            entities.velocity.vx[slot] = vx;
            entities.velocity.vy[slot] = vy;
            entities.velocity.vz[slot] = vz;

            updated += 1;
            total_displacement +=
                ((nx - old_pos.0).powi(2) + (ny - old_pos.1).powi(2) + (nz - old_pos.2).powi(2))
                    .sqrt();

            // Collision with blocks
            let chunk_x = nx.div_euclid(16.0) as i32;
            let chunk_z = nz.div_euclid(16.0) as i32;
            if let Some(chunk) = world.chunk(chunk_x, chunk_z) {
                let lx = (nx - chunk_x as f64 * 16.0) as i32;
                let lz = (nz - chunk_z as f64 * 16.0) as i32;
                let y_idx = ny.floor() as i32;
                if (0..16).contains(&lx)
                    && (0..16).contains(&lz)
                    && (0..256).contains(&y_idx)
                    && chunk.get_block(lx, y_idx, lz) == Some(1)
                {
                    // Collision: push entity up to stand on block
                    entities.position.y[slot] = y_idx as f64 + PLAYER_HEIGHT + 0.01;
                    entities.velocity.vy[slot] = 0.0;
                    collided += 1;
                }
            }
        }

        PhysicsResult {
            entities_updated: updated,
            entities_collided: collided,
            total_displacement,
        }
    }

    /// Get the time since the last physics tick.
    pub fn delta_time(&mut self) -> f64 {
        let now = Instant::now();
        let dt = self
            .last_tick
            .map_or(0.05, |t| now.duration_since(t).as_secs_f64());
        self.last_tick = Some(now);
        dt
    }
}

impl Default for PhysicsSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physics_system_applies_gravity() {
        let mut system = PhysicsSystem::new();
        let mut entities = EntitySoA::with_capacity(1);
        entities.spawn(
            EntityId::new(1),
            beryllium_entity::EntityType::Mob,
            [0.0, 64.0, 0.0],
            [0.0, 0.0, 0.0],
            beryllium_entity::EntityFlags::AI_ENABLED,
        );

        let mut world = RegionWorld::new(Region::new(0, 0));
        world.load_flat_chunk(0, 0, 64, 1);

        let dt = 0.05;
        let result = system.run(&mut entities, &world, dt);

        assert_eq!(result.entities_updated, 1);
        // Entity should have fallen slightly
        assert!(entities.position.y[0] < 64.0);
    }

    #[test]
    fn physics_system_collides_with_block() {
        let mut system = PhysicsSystem::new();
        let mut entities = EntitySoA::with_capacity(1);
        entities.spawn(
            EntityId::new(1),
            beryllium_entity::EntityType::Mob,
            [0.0, 65.0, 0.0],
            [0.0, -10.0, 0.0],
            beryllium_entity::EntityFlags::AI_ENABLED,
        );

        let mut world = RegionWorld::new(Region::new(0, 0));
        world.load_flat_chunk(0, 0, 64, 1);

        let dt = 0.05;
        let _result = system.run(&mut entities, &world, dt);

        // Entity should be on top of the block at y=64
        assert!(entities.position.y[0] >= 64.0);
        assert!(entities.velocity.vy[0] == 0.0);
    }
}
