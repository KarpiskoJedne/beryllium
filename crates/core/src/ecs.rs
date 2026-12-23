//! Entity-Component-System (ECS) foundation for the simulation.
//!
//! This is a table-based ECS: each component type has its own column
//! (`Vec<Option<Box<dyn Any + Send>>>`), indexed by entity slot. Entities are
//! `EntityId`s mapped to slots. Systems run over eager queries that collect
//! matching `(entity, component)` pairs, avoiding borrow-checker conflicts
//! between component columns.
//!
//! Designed to replace `RegionWorld` (chunks) and `EntitySoA` (entities)
//! with a single archetype-free storage that generalizes to any component
//! type. Zero dependencies on higher layers.

use crate::ids::EntityId;
use std::any::{Any, TypeId};
use std::collections::HashMap;

/// Marker trait for component types.
///
/// Implement for any type you want to store in a `World`. No methods
/// required — `Send + Sync + 'static` is sufficient.
pub trait Component: Send + Sync + 'static {}

impl<T: Send + Sync + 'static> Component for T {}

/// A slot in the world's component columns. Entities map to slots; slots
/// map back to entities (or `None` when the slot is free).
type Slot = usize;

/// A column of component values for a single type, indexed by slot.
///
/// `None` means the entity at that slot does not have this component.
struct Column {
    data: Vec<Option<Box<dyn Any + Send>>>,
}

impl Column {
    fn new() -> Self {
        Self { data: Vec::new() }
    }

    fn ensure_slot(&mut self, slot: Slot) {
        if self.data.len() <= slot {
            self.data.resize_with(slot + 1, || None);
        }
    }

    fn get<T: Component>(&self, slot: Slot) -> Option<&T> {
        self.data
            .get(slot)
            .and_then(|opt| opt.as_ref())
            .and_then(|boxed| boxed.downcast_ref::<T>())
    }

    fn get_mut<T: Component>(&mut self, slot: Slot) -> Option<&mut T> {
        self.data
            .get_mut(slot)
            .and_then(|opt| opt.as_mut())
            .and_then(|boxed| boxed.downcast_mut::<T>())
    }

    fn insert<T: Component>(&mut self, slot: Slot, value: T) {
        self.ensure_slot(slot);
        self.data[slot] = Some(Box::new(value));
    }

    fn remove<T: Component>(&mut self, slot: Slot) -> Option<T> {
        let val = self.data.get_mut(slot)?.take()?;
        let boxed: Box<dyn Any + Send> = val;
        boxed.downcast::<T>().ok().map(|boxed| *boxed)
    }
}

/// The ECS world: storage for all components and entities.
///
/// Entities are `EntityId`s; each entity occupies a slot shared across all
/// component columns. Component columns grow lazily as entities acquire
/// components.
pub struct World {
    next_id: u64,
    free_ids: Vec<u64>,
    /// `entity_id -> slot`
    entity_to_slot: HashMap<EntityId, Slot>,
    /// `slot -> entity_id` (`None` = free slot)
    slot_to_entity: Vec<Option<EntityId>>,
    /// `TypeId -> column`
    columns: HashMap<TypeId, Column>,
    next_slot: Slot,
}

impl World {
    /// Create an empty world.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            free_ids: Vec::new(),
            entity_to_slot: HashMap::new(),
            slot_to_entity: Vec::new(),
            columns: HashMap::new(),
            next_slot: 0,
        }
    }

    /// Create a new entity and return its `EntityId`.
    pub fn spawn(&mut self) -> EntityId {
        let id = if let Some(id) = self.free_ids.pop() {
            id
        } else {
            let id = self.next_id;
            self.next_id += 1;
            id
        };
        let slot = if let Some(slot) = self.slot_to_entity.iter().position(|e| e.is_none()) {
            slot
        } else {
            let slot = self.next_slot;
            self.next_slot += 1;
            slot
        };
        if self.slot_to_entity.len() <= slot {
            self.slot_to_entity.resize(slot + 1, None);
        }
        self.slot_to_entity[slot] = Some(EntityId::new(id));
        self.entity_to_slot.insert(EntityId::new(id), slot);
        EntityId::new(id)
    }

    /// Despawn an entity, removing all its components and freeing its slot.
    pub fn despawn(&mut self, id: EntityId) -> bool {
        let Some(slot) = self.entity_to_slot.remove(&id) else {
            return false;
        };
        self.slot_to_entity[slot] = None;
        // Remove all components for this slot.
        for column in self.columns.values_mut() {
            if let Some(data) = column.data.get_mut(slot) {
                *data = None;
            }
        }
        self.free_ids.push(id.value());
        true
    }

    /// Check whether an entity is alive.
    pub fn is_alive(&self, id: EntityId) -> bool {
        self.entity_to_slot.contains_key(&id)
    }

    /// Add a component to an entity.
    pub fn add_component<T: Component>(&mut self, id: EntityId, value: T) -> bool {
        let slot = match self.entity_to_slot.get(&id) {
            Some(&slot) => slot,
            None => return false,
        };
        self.columns
            .entry(TypeId::of::<T>())
            .or_insert_with(Column::new)
            .insert::<T>(slot, value);
        true
    }

    /// Remove a component from an entity, returning it if present.
    pub fn remove_component<T: Component>(&mut self, id: EntityId) -> Option<T> {
        let slot = self.entity_to_slot.get(&id)?;
        self.columns.get_mut(&TypeId::of::<T>())?.remove::<T>(*slot)
    }

    /// Get a reference to a component on an entity.
    pub fn get<T: Component>(&self, id: EntityId) -> Option<&T> {
        let slot = self.entity_to_slot.get(&id)?;
        self.columns.get(&TypeId::of::<T>())?.get::<T>(*slot)
    }

    /// Get a mutable reference to a component on an entity.
    pub fn get_mut<T: Component>(&mut self, id: EntityId) -> Option<&mut T> {
        let slot = self.entity_to_slot.get(&id)?;
        self.columns
            .get_mut(&TypeId::of::<T>())?
            .get_mut::<T>(*slot)
    }

    /// Number of alive entities.
    pub fn len(&self) -> usize {
        self.entity_to_slot.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entity_to_slot.is_empty()
    }

    /// Iterate all alive entity IDs.
    pub fn entities(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.entity_to_slot.keys().copied()
    }

    /// Internal: slot for an entity, if alive.
    #[allow(dead_code)]
    fn slot_of(&self, id: EntityId) -> Option<Slot> {
        self.entity_to_slot.get(&id).copied()
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// A read-only query over entities that have component `T`.
///
/// Collects results eagerly into a vector, so the borrow on the world
/// ends when the query is dropped.
pub struct Query<'a, T: Component> {
    items: Vec<(EntityId, &'a T)>,
}

impl<'a, T: Component> Query<'a, T> {
    pub(crate) fn new(items: Vec<(EntityId, &'a T)>) -> Self {
        Self { items }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (EntityId, &'a T)> {
        self.items.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

/// A system: a unit of work that runs over the world.
///
/// Systems borrow the world mutably during `run`. Queries collected inside
/// `run` are dropped before `run` returns, so the borrow ends cleanly.
pub trait System: Send + Sync {
    /// Human-readable system name (for tracing/profiling).
    fn name(&self) -> &str;

    /// Run one invocation of the system.
    fn run(&mut self, world: &mut World);
}

/// A schedule: an ordered list of systems run each tick.
pub struct Schedule {
    systems: Vec<Box<dyn System>>,
}

impl Schedule {
    pub fn new() -> Self {
        Self {
            systems: Vec::new(),
        }
    }

    pub fn add_system<S: System + 'static>(&mut self, system: S) {
        self.systems.push(Box::new(system));
    }

    pub fn run(&mut self, world: &mut World) {
        for system in self.systems.iter_mut() {
            system.run(world);
        }
    }

    pub fn len(&self) -> usize {
        self.systems.len()
    }

    pub fn is_empty(&self) -> bool {
        self.systems.is_empty()
    }
}

impl Default for Schedule {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    /// Query all entities with component `T` (read-only).
    pub fn query<T: Component>(&self) -> Query<'_, T> {
        let items = match self.columns.get(&TypeId::of::<T>()) {
            Some(column) => {
                let mut out = Vec::new();
                for (slot, data) in column.data.iter().enumerate() {
                    if let Some(boxed) = data
                        && let Some(entity_id) = self.slot_to_entity.get(slot).and_then(|e| *e)
                        && let Some(comp) = boxed.downcast_ref::<T>()
                    {
                        out.push((entity_id, comp));
                    }
                }
                out
            }
            None => Vec::new(),
        };
        Query::new(items)
    }

    /// Invoke `f` for each entity with component `T`, passing a mutable
    /// reference. Only one `&mut T` is active at a time, so this avoids
    /// borrow-checker conflicts between component columns.
    pub fn for_each_mut<T: Component, F: FnMut(EntityId, &mut T)>(&mut self, mut f: F) {
        let type_id = TypeId::of::<T>();
        if let Some(column) = self.columns.get_mut(&type_id) {
            // Collect slot/entity pairs first so the immutable borrow of
            // `slot_to_entity` ends before we start mutably borrowing
            // `column.data` in the loop below.
            let slot_entities: Vec<(Slot, EntityId)> = self
                .slot_to_entity
                .iter()
                .enumerate()
                .filter_map(|(slot, e)| e.map(|id| (slot, id)))
                .collect();
            for (slot, entity_id) in slot_entities {
                if let Some(comp) = column
                    .data
                    .get_mut(slot)
                    .and_then(|opt| opt.as_mut())
                    .and_then(|boxed| boxed.downcast_mut::<T>())
                {
                    f(entity_id, comp);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Position {
        x: f64,
        y: f64,
        z: f64,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Velocity {
        vx: f64,
        vy: f64,
        vz: f64,
    }

    struct MoveSystem;

    impl System for MoveSystem {
        fn name(&self) -> &str {
            "move"
        }

        fn run(&mut self, world: &mut World) {
            // Collect entity IDs first so the query borrow ends before
            // we mutably borrow the world again.
            let entities: Vec<EntityId> = world
                .query::<Position>()
                .iter()
                .map(|(entity, _pos)| *entity)
                .collect();
            for entity in entities {
                // Copy velocity values so the immutable borrow ends
                // before we mutably borrow position.
                let vel = world.get::<Velocity>(entity).copied();
                if let Some(vel) = vel
                    && let Some(pos) = world.get_mut::<Position>(entity)
                {
                    pos.x += vel.vx;
                    pos.y += vel.vy;
                    pos.z += vel.vz;
                }
            }
        }
    }

    #[test]
    fn spawn_and_add_component() {
        let mut world = World::new();
        let e = world.spawn();
        assert!(world.is_alive(e));
        world.add_component(
            e,
            Position {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
        );
        assert_eq!(
            world.get::<Position>(e),
            Some(&Position {
                x: 1.0,
                y: 2.0,
                z: 3.0
            })
        );
    }

    #[test]
    fn query_returns_matching_entities() {
        let mut world = World::new();
        let e1 = world.spawn();
        let _e2 = world.spawn();
        world.add_component(
            e1,
            Position {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        );
        // e2 has no Position
        let q = world.query::<Position>();
        assert_eq!(q.len(), 1);
        assert_eq!(q.iter().next().unwrap().0, e1);
    }

    #[test]
    fn despawn_removes_components() {
        let mut world = World::new();
        let e = world.spawn();
        world.add_component(
            e,
            Position {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
        );
        assert!(world.is_alive(e));
        assert!(world.despawn(e));
        assert!(!world.is_alive(e));
        assert!(world.get::<Position>(e).is_none());
    }

    #[test]
    fn system_runs_in_schedule() {
        let mut world = World::new();
        let e = world.spawn();
        world.add_component(
            e,
            Position {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        );
        world.add_component(
            e,
            Velocity {
                vx: 1.0,
                vy: 0.0,
                vz: 0.0,
            },
        );
        let mut schedule = Schedule::new();
        schedule.add_system(MoveSystem);
        schedule.run(&mut world);
        assert_eq!(
            world.get::<Position>(e),
            Some(&Position {
                x: 1.0,
                y: 0.0,
                z: 0.0
            })
        );
    }

    #[test]
    fn for_each_mut_provides_write_access() {
        let mut world = World::new();
        let e = world.spawn();
        world.add_component(
            e,
            Position {
                x: 5.0,
                y: 5.0,
                z: 5.0,
            },
        );
        world.for_each_mut::<Position, _>(|_, pos| {
            pos.x = 10.0;
        });
        assert_eq!(
            world.get::<Position>(e),
            Some(&Position {
                x: 10.0,
                y: 5.0,
                z: 5.0
            })
        );
    }
}
