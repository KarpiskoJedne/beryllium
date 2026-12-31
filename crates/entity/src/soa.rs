//! Structure-of-Arrays entity storage for cache-friendly iteration.
//!
//! Hot simulation loops iterate component vectors linearly by slot index; no
//! per-entity objects are allocated. Slots are reused through a free list and a
//! fixed-capacity `EntitySoA` never grows during ticks.

use crate::pool::EntityPool;
use beryllium_core::EntityId;
use std::collections::HashMap;
use std::ops::BitOr;

/// Component storage: positions (x, y, z).
#[derive(Debug, Default)]
pub struct Position {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

impl Position {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            x: Vec::with_capacity(capacity),
            y: Vec::with_capacity(capacity),
            z: Vec::with_capacity(capacity),
        }
    }
}

/// Component storage: velocities (vx, vy, vz).
#[derive(Debug, Default)]
pub struct Velocity {
    pub vx: Vec<f64>,
    pub vy: Vec<f64>,
    pub vz: Vec<f64>,
}

impl Velocity {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            vx: Vec::with_capacity(capacity),
            vy: Vec::with_capacity(capacity),
            vz: Vec::with_capacity(capacity),
        }
    }
}

/// Entity type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    Player,
    Mob,
    Item,
    Projectile,
}

/// Component storage: entity health (current HP out of max).
#[derive(Debug, Default)]
pub struct Health {
    pub current: Vec<f32>,
    pub max: Vec<f32>,
}

impl Health {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            current: Vec::with_capacity(capacity),
            max: Vec::with_capacity(capacity),
        }
    }
}

/// Bitmask describing per-entity simulation flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct EntityFlags(pub u32);

impl EntityFlags {
    pub const NONE: Self = Self(0);
    pub const ON_GROUND: Self = Self(1 << 0);
    pub const AI_ENABLED: Self = Self(1 << 1);
    pub const IN_ACTIVATION_RANGE: Self = Self(1 << 2);
    pub const PENDING_REMOVE: Self = Self(1 << 3);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for EntityFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// Statistics returned by one entity simulation pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TickStats {
    /// Number of entities inside a player's activation range.
    pub active: usize,
    /// Number of active entities updated this tick.
    pub updated: usize,
    /// Active entities deferred to another tick by tick spreading.
    pub pending_spread: usize,
    /// Entities that slept because no player is nearby.
    pub sleeping: usize,
}

/// SoA entity storage: one Vec per component for cache-friendly iteration.
#[derive(Debug)]
pub struct EntitySoA {
    pub ids: Vec<EntityId>,
    pub types: Vec<EntityType>,
    pub position: Position,
    pub velocity: Velocity,
    pub health: Health,
    pub flags: Vec<EntityFlags>,
    pub active: Vec<bool>,
    free_slots: Vec<usize>,
    slot_by_id: HashMap<EntityId, usize>,
    active_count: usize,
    max_entities: usize,
}

impl Default for EntitySoA {
    fn default() -> Self {
        Self::new()
    }
}

impl EntitySoA {
    pub fn new() -> Self {
        Self {
            ids: Vec::new(),
            types: Vec::new(),
            position: Position::default(),
            velocity: Velocity::default(),
            health: Health::default(),
            flags: Vec::new(),
            active: Vec::new(),
            free_slots: Vec::new(),
            slot_by_id: HashMap::new(),
            active_count: 0,
            max_entities: usize::MAX,
        }
    }

    /// Create a fixed-capacity store. Spawning beyond `capacity` returns
    /// `None` rather than reallocating.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            ids: Vec::with_capacity(capacity),
            types: Vec::with_capacity(capacity),
            position: Position::with_capacity(capacity),
            velocity: Velocity::with_capacity(capacity),
            health: Health::with_capacity(capacity),
            flags: Vec::with_capacity(capacity),
            active: Vec::with_capacity(capacity),
            free_slots: Vec::with_capacity(capacity),
            slot_by_id: HashMap::with_capacity(capacity),
            active_count: 0,
            max_entities: capacity,
        }
    }

    /// Number of allocated slots (including freed slots awaiting reuse).
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active_count == 0
    }

    pub fn active_count(&self) -> usize {
        self.active_count
    }

    pub fn capacity(&self) -> usize {
        self.ids.capacity()
    }

    pub fn max_entities(&self) -> usize {
        self.max_entities
    }

    pub fn is_active(&self, index: usize) -> bool {
        self.active.get(index).copied().unwrap_or(false)
    }

    pub fn slot_of(&self, id: EntityId) -> Option<usize> {
        self.slot_by_id.get(&id).copied()
    }

    /// Count active entities of a given type without allocating.
    pub fn count_type(&self, kind: EntityType) -> usize {
        let mut count = 0;
        for slot in 0..self.ids.len() {
            if self.active[slot] && self.types[slot] == kind {
                count += 1;
            }
        }
        count
    }

    /// Approximate heap bytes owned by the SoA component vectors.
    ///
    /// Iterates no entity data: only capacities and fixed element sizes are
    /// summed, so this is safe to sample from the region tick profiler.
    pub fn ram_bytes(&self) -> u64 {
        let bytes = |capacity: usize, element: usize| (capacity * element) as u64;
        let fixed = bytes(self.ids.capacity(), std::mem::size_of::<EntityId>())
            + bytes(self.types.capacity(), std::mem::size_of::<EntityType>())
            + bytes(self.flags.capacity(), std::mem::size_of::<EntityFlags>())
            + bytes(self.active.capacity(), std::mem::size_of::<bool>())
            + bytes(self.free_slots.capacity(), std::mem::size_of::<usize>())
            + bytes(self.position.x.capacity(), std::mem::size_of::<f64>())
            + bytes(self.position.y.capacity(), std::mem::size_of::<f64>())
            + bytes(self.position.z.capacity(), std::mem::size_of::<f64>())
            + bytes(self.velocity.vx.capacity(), std::mem::size_of::<f64>())
            + bytes(self.velocity.vy.capacity(), std::mem::size_of::<f64>())
            + bytes(self.velocity.vz.capacity(), std::mem::size_of::<f64>())
            + bytes(self.health.current.capacity(), std::mem::size_of::<f32>())
            + bytes(self.health.max.capacity(), std::mem::size_of::<f32>());
        // `slot_by_id` stores capacity entries; HashMap overhead is estimated
        // at 2× (key + value) per bucket slot for profiling purposes.
        let map_entry = std::mem::size_of::<EntityId>() + std::mem::size_of::<usize>();
        let map = bytes(self.slot_by_id.capacity(), map_entry * 2);
        fixed.saturating_add(map)
    }

    pub fn position_at(&self, slot: usize) -> Option<[f64; 3]> {
        if slot >= self.ids.len() || !self.active[slot] {
            return None;
        }
        Some([
            self.position.x[slot],
            self.position.y[slot],
            self.position.z[slot],
        ])
    }

    pub fn velocity_at(&self, slot: usize) -> Option<[f64; 3]> {
        if slot >= self.ids.len() || !self.active[slot] {
            return None;
        }
        Some([
            self.velocity.vx[slot],
            self.velocity.vy[slot],
            self.velocity.vz[slot],
        ])
    }

    pub fn set_position(&mut self, slot: usize, pos: [f64; 3]) -> bool {
        if slot >= self.ids.len() || !self.active[slot] {
            return false;
        }
        self.position.x[slot] = pos[0];
        self.position.y[slot] = pos[1];
        self.position.z[slot] = pos[2];
        true
    }

    pub fn set_velocity(&mut self, slot: usize, vel: [f64; 3]) -> bool {
        if slot >= self.ids.len() || !self.active[slot] {
            return false;
        }
        self.velocity.vx[slot] = vel[0];
        self.velocity.vy[slot] = vel[1];
        self.velocity.vz[slot] = vel[2];
        true
    }

    /// Get current and max health for an entity slot.
    pub fn health_at(&self, slot: usize) -> Option<(f32, f32)> {
        if slot >= self.ids.len() || !self.active[slot] {
            return None;
        }
        Some((self.health.current[slot], self.health.max[slot]))
    }

    /// Set health for an entity slot.
    pub fn set_health(&mut self, slot: usize, current: f32, max: f32) -> bool {
        if slot >= self.ids.len() || !self.active[slot] {
            return false;
        }
        self.health.current[slot] = current.clamp(0.0, max);
        self.health.max[slot] = max;
        true
    }

    /// Apply damage to an entity slot. Returns new current HP, or None if
    /// the entity is dead or not found.
    pub fn take_damage(&mut self, slot: usize, amount: f32) -> Option<f32> {
        if slot >= self.ids.len() || !self.active[slot] {
            return None;
        }
        let new_hp = (self.health.current[slot] - amount).max(0.0);
        self.health.current[slot] = new_hp;
        Some(new_hp)
    }

    /// Whether an entity slot is dead (health at 0).
    pub fn is_dead(&self, slot: usize) -> bool {
        match self.health_at(slot) {
            None => true,
            Some((hp, _)) => hp <= 0.0,
        }
    }

    /// Insert an entity, reusing a freed slot when possible.
    pub fn spawn(
        &mut self,
        id: EntityId,
        kind: EntityType,
        pos: [f64; 3],
        vel: [f64; 3],
        flags: EntityFlags,
    ) -> Option<usize> {
        if self.slot_by_id.contains_key(&id) {
            return None;
        }

        let slot = if let Some(slot) = self.free_slots.pop() {
            self.ids[slot] = id;
            self.types[slot] = kind;
            self.position.x[slot] = pos[0];
            self.position.y[slot] = pos[1];
            self.position.z[slot] = pos[2];
            self.velocity.vx[slot] = vel[0];
            self.velocity.vy[slot] = vel[1];
            self.velocity.vz[slot] = vel[2];
            self.flags[slot] = flags;
            self.active[slot] = true;
            self.health.current[slot] = 20.0;
            self.health.max[slot] = 20.0;
            slot
        } else {
            if self.ids.len() >= self.max_entities {
                return None;
            }
            let slot = self.ids.len();
            self.ids.push(id);
            self.types.push(kind);
            self.position.x.push(pos[0]);
            self.position.y.push(pos[1]);
            self.position.z.push(pos[2]);
            self.velocity.vx.push(vel[0]);
            self.velocity.vy.push(vel[1]);
            self.velocity.vz.push(vel[2]);
            self.flags.push(flags);
            self.active.push(true);
            self.health.current.push(20.0);
            self.health.max.push(20.0);
            slot
        };

        self.slot_by_id.insert(id, slot);
        self.active_count += 1;
        Some(slot)
    }

    /// Allocate an ID from `pool` and insert the entity.
    pub fn spawn_from_pool(
        &mut self,
        pool: &mut EntityPool,
        kind: EntityType,
        pos: [f64; 3],
        vel: [f64; 3],
        flags: EntityFlags,
    ) -> Option<(EntityId, usize)> {
        // Check capacity before allocating an ID so backpressure does not
        // perturb the pool free list.
        if self.free_slots.is_empty() && self.ids.len() >= self.max_entities {
            return None;
        }
        let id = pool.allocate();
        match self.spawn(id, kind, pos, vel, flags) {
            Some(slot) => Some((id, slot)),
            None => {
                pool.deallocate(id);
                None
            }
        }
    }

    /// Remove an entity by slot, returning its ID and freeing the slot for
    /// reuse without reallocating.
    pub fn despawn(&mut self, slot: usize) -> Option<EntityId> {
        if slot >= self.ids.len() || !self.active[slot] {
            return None;
        }
        let id = self.ids[slot];
        self.active[slot] = false;
        self.flags[slot] = EntityFlags::NONE;
        self.velocity.vx[slot] = 0.0;
        self.velocity.vy[slot] = 0.0;
        self.velocity.vz[slot] = 0.0;
        self.slot_by_id.remove(&id);
        self.free_slots.push(slot);
        self.active_count -= 1;
        Some(id)
    }

    pub fn despawn_by_id(&mut self, id: EntityId) -> Option<EntityId> {
        let slot = self.slot_of(id)?;
        self.despawn(slot)
    }

    /// Remove an entity and return its ID to the pool.
    pub fn despawn_to_pool(&mut self, id: EntityId, pool: &mut EntityPool) -> bool {
        let Some(slot) = self.slot_of(id) else {
            return false;
        };
        if self.despawn(slot).is_some() {
            pool.deallocate(id);
            true
        } else {
            false
        }
    }

    /// Update activation flags: active when any player is within
    /// `activation_range` blocks (3D squared distance).
    pub fn update_activation(
        &mut self,
        player_positions: &[[f64; 3]],
        activation_range: f64,
    ) -> usize {
        let range_sq = activation_range * activation_range;
        let mut active = 0;
        for slot in 0..self.ids.len() {
            if !self.active[slot] {
                continue;
            }
            // Players are observers: always active without scanning the
            // player list (keeps activation O(entities) at 1,500+ players).
            let near = self.types[slot] == EntityType::Player || {
                let x = self.position.x[slot];
                let y = self.position.y[slot];
                let z = self.position.z[slot];
                player_positions.iter().any(|player| {
                    let dx = player[0] - x;
                    let dy = player[1] - y;
                    let dz = player[2] - z;
                    dx * dx + dy * dy + dz * dz <= range_sq
                })
            };
            let mut flags = self.flags[slot];
            if near {
                flags.insert(EntityFlags::IN_ACTIVATION_RANGE);
                active += 1;
            } else {
                flags.remove(EntityFlags::IN_ACTIVATION_RANGE);
            }
            self.flags[slot] = flags;
        }
        active
    }

    /// Run activation culling, tick spreading, and velocity integration without
    /// allocating.
    ///
    /// Only entities in a player's activation range are updated. Ticks are
    /// spread across `spread_ticks` buckets keyed by entity ID so updates are
    /// staggered instead of all running on the same tick.
    pub fn simulate(
        &mut self,
        tick: u64,
        dt: f64,
        spread_ticks: u64,
        player_positions: &[[f64; 3]],
        activation_range: f64,
    ) -> TickStats {
        let active = self.update_activation(player_positions, activation_range);
        let spread = spread_ticks.max(1);
        let bucket = tick % spread;
        let mut updated = 0;
        let mut pending_spread = 0;

        for slot in 0..self.ids.len() {
            if !self.active[slot] {
                continue;
            }
            if !self.flags[slot].contains(EntityFlags::IN_ACTIVATION_RANGE) {
                continue;
            }
            if self.ids[slot].value() % spread != bucket {
                pending_spread += 1;
                continue;
            }
            self.position.x[slot] += self.velocity.vx[slot] * dt;
            self.position.y[slot] += self.velocity.vy[slot] * dt;
            self.position.z[slot] += self.velocity.vz[slot] * dt;
            updated += 1;
        }

        TickStats {
            active,
            updated,
            pending_spread,
            sleeping: self.active_count.saturating_sub(active),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_reuses_slots_without_reallocating() {
        let mut pool = EntityPool::with_capacity(8);
        let mut soa = EntitySoA::with_capacity(4);
        let cap_before = soa.capacity();
        assert_eq!(cap_before, 4);

        let mut ids = Vec::new();
        for index in 0..4 {
            let (id, slot) = soa
                .spawn_from_pool(
                    &mut pool,
                    EntityType::Mob,
                    [index as f64, 64.0, 0.0],
                    [0.0; 3],
                    EntityFlags::AI_ENABLED,
                )
                .unwrap();
            assert_eq!(slot, index);
            ids.push(id);
        }
        assert_eq!(soa.active_count(), 4);
        assert!(
            soa.spawn_from_pool(
                &mut pool,
                EntityType::Mob,
                [0.0; 3],
                [0.0; 3],
                EntityFlags::NONE
            )
            .is_none()
        );

        // Despawn two and respawn: slots and IDs are reused without growth.
        let removed = soa.despawn_to_pool(ids[1], &mut pool);
        assert!(removed);
        assert!(soa.despawn_to_pool(ids[3], &mut pool));
        assert_eq!(soa.active_count(), 2);
        assert_eq!(pool.free_len(), 2);

        let (reused_id, reused_slot) = soa
            .spawn_from_pool(
                &mut pool,
                EntityType::Item,
                [9.0, 64.0, 9.0],
                [0.0; 3],
                EntityFlags::NONE,
            )
            .unwrap();
        assert_eq!(reused_slot, 3);
        assert_eq!(reused_id, ids[3]);
        assert_eq!(soa.capacity(), cap_before);
        assert_eq!(soa.len(), 4);
        assert_eq!(soa.active_count(), 3);
    }

    #[test]
    fn activation_culls_far_entities_and_spreads_ticks() {
        let mut soa = EntitySoA::with_capacity(8);
        let near_even = soa
            .spawn(
                EntityId::new(10),
                EntityType::Mob,
                [0.0, 64.0, 0.0],
                [1.0, 0.0, 0.0],
                EntityFlags::AI_ENABLED,
            )
            .unwrap();
        let near_odd = soa
            .spawn(
                EntityId::new(11),
                EntityType::Mob,
                [1.0, 64.0, 0.0],
                [1.0, 0.0, 0.0],
                EntityFlags::AI_ENABLED,
            )
            .unwrap();
        let far = soa
            .spawn(
                EntityId::new(12),
                EntityType::Mob,
                [100.0, 64.0, 0.0],
                [1.0, 0.0, 0.0],
                EntityFlags::AI_ENABLED,
            )
            .unwrap();

        let players = [[0.0, 64.0, 0.0]];
        let stats = soa.simulate(0, 1.0, 2, &players, 10.0);
        assert_eq!(stats.active, 2);
        assert_eq!(stats.updated, 1);
        assert_eq!(stats.pending_spread, 1);
        assert_eq!(stats.sleeping, 1);
        assert_eq!(soa.position_at(near_even), Some([1.0, 64.0, 0.0]));
        assert_eq!(soa.position_at(near_odd), Some([1.0, 64.0, 0.0]));
        assert_eq!(soa.position_at(far), Some([100.0, 64.0, 0.0]));
        assert!(soa.flags[near_even].contains(EntityFlags::IN_ACTIVATION_RANGE));
        assert!(!soa.flags[far].contains(EntityFlags::IN_ACTIVATION_RANGE));

        let stats = soa.simulate(1, 1.0, 2, &players, 10.0);
        assert_eq!(stats.active, 2);
        assert_eq!(stats.updated, 1);
        assert_eq!(soa.position_at(near_even), Some([1.0, 64.0, 0.0]));
        assert_eq!(soa.position_at(near_odd), Some([2.0, 64.0, 0.0]));
        assert_eq!(soa.position_at(far), Some([100.0, 64.0, 0.0]));

        let empty: [[f64; 3]; 0] = [];
        let stats = soa.simulate(2, 1.0, 2, &empty, 10.0);
        assert_eq!(stats.active, 0);
        assert_eq!(stats.updated, 0);
        assert_eq!(stats.sleeping, 3);
    }
}
