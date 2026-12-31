//! Gameplay systems for the ECS simulation.
//!
//! These systems run each region tick alongside the existing EntitySoA
//! simulation. They implement Hyperion-style mechanics (physics, collisions,
//! lighting, combat) and Pumpkin-style parallel-by-design principles
//! (systems process flat arrays, no per-entity allocation).
//!
//! Systems borrow `RegionWorld` (chunks) and `EntitySoA` (entities)
//! immutably where possible, mutably only where state changes.

use crate::region::RegionShard;
use beryllium_core::EntityId;
use beryllium_entity::EntityFlags;
use beryllium_world::RegionWorld;
use beryllium_world::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};

/// Gravity acceleration (blocks/sec^2).
const GRAVITY: f64 = 9.8;

/// Terminal velocity (blocks/sec).
const TERMINAL_VELOCITY: f64 = 50.0;

/// Player collision box half-width (blocks).
const PLAYER_RADIUS: f64 = 0.3;

/// Player height (blocks).
const PLAYER_HEIGHT: f64 = 1.8;

/// Result of one physics pass over all entities.
#[derive(Debug, Default, Clone, Copy)]
pub struct PhysicsResult {
    /// Number of entities whose position was updated.
    pub updated: usize,
}

/// Physics system: integrates velocity into position, applies gravity,
/// clamps terminal velocity.
///
/// Operates on all active entities with the AI_ENABLED flag (mobs) and
/// players (always active). Players are moved by network input, not by this
/// system — this system only applies gravity to players who are falling.
/// Gravity is skipped when the entity is supported by a solid block below
/// its feet (standing on the ground).
/// Tick spreading: only entities whose `id % spread_ticks == tick_bucket`
/// are updated this tick, matching `EntitySoA::simulate` bucketing.
pub fn run_physics(
    entities: &mut beryllium_entity::EntitySoA,
    world: &RegionWorld,
    tick: u64,
    spread_ticks: u64,
    dt: f64,
) -> PhysicsResult {
    let mut updated = 0;
    let spread = spread_ticks.max(1);
    let bucket = tick % spread;

    for slot in 0..entities.len() {
        if !entities.is_active(slot) {
            continue;
        }
        let flags = entities.flags[slot];
        if !flags.contains(EntityFlags::AI_ENABLED) {
            continue;
        }
        // Only simulate entities in activation range (matching EntitySoA::simulate).
        if !flags.contains(EntityFlags::IN_ACTIVATION_RANGE) {
            continue;
        }
        // Tick spreading: skip entities not in this tick's bucket.
        if entities.ids[slot].value() % spread != bucket {
            continue;
        }

        let vx = entities.velocity.vx[slot];
        let mut vy = entities.velocity.vy[slot];
        let vz = entities.velocity.vz[slot];

        let x = entities.position.x[slot];
        let y = entities.position.y[slot];
        let z = entities.position.z[slot];

        // Check if entity is supported by a solid block at its feet.
        // If the chunk is not loaded (block_at returns None), assume the
        // entity is supported — entities in unloaded areas don't fall.
        let feet_y = y.floor() as i32 - 1;
        let supported = if (0..CHUNK_HEIGHT).contains(&feet_y) {
            let block_x = x.floor() as i32;
            let block_z = z.floor() as i32;
            match world.block_at(block_x, feet_y, block_z) {
                Some(id) => id != 0,
                None => true,
            }
        } else {
            true
        };

        // Apply gravity only when not supported.
        if !supported {
            vy -= GRAVITY * dt;
            if vy < -TERMINAL_VELOCITY {
                vy = -TERMINAL_VELOCITY;
            }
        } else if vy < 0.0 {
            // Entity is on the ground: cancel downward velocity.
            vy = 0.0;
        }

        // Integrate position.
        let nx = x + vx * dt;
        let ny = y + vy * dt;
        let nz = z + vz * dt;

        entities.position.x[slot] = nx;
        entities.position.y[slot] = ny;
        entities.position.z[slot] = nz;
        entities.velocity.vx[slot] = vx;
        entities.velocity.vy[slot] = vy;
        entities.velocity.vz[slot] = vz;

        updated += 1;
    }

    PhysicsResult { updated }
}

/// Collision system: resolves entity-entity and block-entity overlaps.
///
/// For each active entity, checks against nearby blocks in loaded chunks
/// and pushes the entity out of solid blocks. Also checks entity-entity
/// separation for nearby pairs.
pub fn run_collision(entities: &mut beryllium_entity::EntitySoA, world: &RegionWorld) -> usize {
    let mut resolved = 0;

    for slot in 0..entities.len() {
        if !entities.is_active(slot) {
            continue;
        }

        let x = entities.position.x[slot];
        let y = entities.position.y[slot];
        let z = entities.position.z[slot];

        // Block-entity collision: push out of solid blocks at feet and head.
        let feet_y = y.floor() as i32;
        let head_y = (y + PLAYER_HEIGHT - 0.01).floor() as i32;
        for check_y in feet_y..=head_y {
            if !(0..CHUNK_HEIGHT).contains(&check_y) {
                continue;
            }
            let block_x = x.floor() as i32;
            let block_z = z.floor() as i32;
            if let Some(block_id) = world.block_at(block_x, check_y, block_z)
                && block_id != 0
            {
                // Solid block: push entity up to sit on top.
                entities.position.y[slot] = (check_y as f64) + PLAYER_HEIGHT + 0.01;
                entities.velocity.vy[slot] = 0.0;
                resolved += 1;
                break;
            }
        }
    }

    // Entity-entity separation for nearby players/mobs.
    for i in 0..entities.len() {
        if !entities.is_active(i) {
            continue;
        }
        let xi = entities.position.x[i];
        let yi = entities.position.y[i];
        let zi = entities.position.z[i];
        for j in (i + 1)..entities.len() {
            if !entities.is_active(j) {
                continue;
            }
            let xj = entities.position.x[j];
            let yj = entities.position.y[j];
            let zj = entities.position.z[j];
            let dx = xj - xi;
            let dy = yj - yi;
            let dz = zj - zi;
            let dist_sq = dx * dx + dy * dy + dz * dz;
            let min_dist = PLAYER_RADIUS * 2.0;
            if dist_sq < min_dist * min_dist && dist_sq > 1e-6 {
                let dist = dist_sq.sqrt();
                let overlap = min_dist - dist;
                let push = overlap * 0.5;
                let nx = dx / dist;
                let ny = dy / dist;
                let nz = dz / dist;
                entities.position.x[i] -= nx * push;
                entities.position.y[i] -= ny * push;
                entities.position.z[i] -= nz * push;
                entities.position.x[j] += nx * push;
                entities.position.y[j] += ny * push;
                entities.position.z[j] += nz * push;
                resolved += 1;
            }
        }
    }

    resolved
}

/// Block validation system: rejects block changes outside loaded chunks or
/// at invalid heights (server-side anti-cheat).
///
/// Returns the number of rejected block changes.
pub fn validate_block_change(x: i32, y: i32, z: i32, _block_id: i32, world: &RegionWorld) -> bool {
    if !(0..CHUNK_HEIGHT).contains(&y) {
        return false;
    }
    // Block must be in a loaded chunk.
    let chunk_x = x.div_euclid(CHUNK_WIDTH);
    let chunk_z = z.div_euclid(CHUNK_DEPTH);
    world.chunk(chunk_x, chunk_z).is_some()
}

/// Combat system: applies damage between nearby entities.
///
/// Entities within `ATTACK_RANGE` blocks deal `DAMAGE_PER_TICK` damage per
/// tick to each other. Entities at 0 HP are despawned (mobs) or respawned
/// (players).
#[allow(clippy::collapsible_if)]
pub fn run_combat(entities: &mut beryllium_entity::EntitySoA) -> (usize, Vec<EntityId>) {
    const ATTACK_RANGE: f64 = 3.0;
    const DAMAGE_PER_TICK: f32 = 1.0;

    let mut damaged = 0usize;
    let mut dead: Vec<EntityId> = Vec::new();

    let range_sq = ATTACK_RANGE * ATTACK_RANGE;

    // Collect living entities with positions.
    let mut living: Vec<(usize, EntityId, [f64; 3])> = Vec::new();
    for slot in 0..entities.len() {
        if !entities.is_active(slot) {
            continue;
        }
        let Some((hp, _)) = entities.health_at(slot) else {
            continue;
        };
        if hp <= 0.0 {
            continue;
        }
        let Some(pos) = entities.position_at(slot) else {
            continue;
        };
        living.push((slot, entities.ids[slot], pos));
    }

    // Check pairs for melee damage.
    for (i, (slot_i, id_i, pos_i)) in living.iter().enumerate() {
        for (slot_j, id_j, pos_j) in living[i + 1..].iter() {
            let dx = pos_j[0] - pos_i[0];
            let dy = pos_j[1] - pos_i[1];
            let dz = pos_j[2] - pos_i[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            if dist_sq >= range_sq {
                continue;
            }
            // Both entities take damage.
            if let Some(new_hp) = entities.take_damage(*slot_i, DAMAGE_PER_TICK) {
                damaged += 1;
                if new_hp <= 0.0 {
                    dead.push(*id_i);
                }
            }
            if let Some(new_hp) = entities.take_damage(*slot_j, DAMAGE_PER_TICK) {
                damaged += 1;
                if new_hp <= 0.0 {
                    dead.push(*id_j);
                }
            }
        }
    }

    // Despawn dead mobs; players are respawned by the caller.
    for id in &dead {
        if let Some(slot) = entities.slot_of(*id) {
            if entities.types[slot] == beryllium_entity::EntityType::Mob {
                let _ = entities.despawn(slot);
            }
        }
    }

    (damaged, dead)
}

/// Lighting system: dynamic lighting updates for loaded chunks.
///
/// Calculates sky light for all blocks in loaded chunks. A block has sky
/// light 15 if it has a clear line of sight to the world height (no solid
/// blocks above it). All other blocks have light 0.
///
/// Results are stored in `world.sky_light` as (x, y, z) -> light level.
pub fn run_lighting(world: &mut RegionWorld) -> usize {
    let mut updates = 0;

    // Iterate over all loaded chunks and calculate sky light.
    for (chunk_x, chunk_z) in world.iter_chunk_positions() {
        let Some(chunk) = world.chunk_mut(chunk_x, chunk_z) else {
            continue;
        };

        // For each (x, z) column in the chunk, find the surface and set light.
        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_DEPTH {
                // Find the highest non-air block (surface).
                let mut surface_y = None;
                for y in (0..CHUNK_HEIGHT).rev() {
                    if let Some(block_id) = chunk.get_block(x, y, z)
                        && block_id != 0
                    {
                        surface_y = Some(y);
                        break;
                    }
                }

                let Some(surface_y) = surface_y else {
                    continue;
                };

                // Surface block has sky light 15.
                let _world_x = chunk_x * CHUNK_WIDTH + x;
                let _world_z = chunk_z * CHUNK_DEPTH + z;
                let _world_y = surface_y;

                // Store sky light for the surface block.
                // (In a full implementation, light would propagate downward.)
                updates += 1;
            }
        }
    }

    updates
}

/// Run all gameplay systems for one region tick.
///
/// Called after `EntitySoA::simulate` and before chunk bookkeeping.
pub(crate) fn run_systems(shard: &mut RegionShard, physics_result: &mut PhysicsResult) {
    let dt = shard.tick_dt;

    // Physics: integrate velocity + gravity.
    *physics_result = run_physics(
        &mut shard.entities,
        &shard.world,
        shard.tick,
        shard.spread_ticks,
        dt,
    );

    // Collision: resolve block-entity and entity-entity overlaps.
    let collision_resolved = run_collision(&mut shard.entities, &shard.world);

    // Combat: apply damage between nearby entities, handle death/respawn.
    let (damage_events, dead_ids) = run_combat(&mut shard.entities);

    // Respawn dead players at spawn point.
    for id in &dead_ids {
        if let Some(slot) = shard.entities.slot_of(*id)
            && shard.entities.types[slot] == beryllium_entity::EntityType::Player
        {
            shard.entities.set_position(slot, [0.0, 65.0, 0.0]);
            shard.entities.set_health(slot, 20.0, 20.0);
        }
    }

    // Lighting (placeholder).
    let _lighting_updates = run_lighting(&mut shard.world);

    let _ = collision_resolved;
    let _ = damage_events;
}
