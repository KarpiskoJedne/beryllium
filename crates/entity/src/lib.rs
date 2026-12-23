//! entities, players, collisions, simplified AI and pathfinding

#![warn(rust_2018_idioms)]

pub mod ai;
pub mod components;
pub mod pool;
pub mod soa;

pub use ai::{PathRequest, PathResult, PathfindingWorkerPool, simplified_path};
pub use components::{EntityFlagsComponent, EntityTypeComponent, Owner, Position, Velocity};
pub use pool::EntityPool;
pub use soa::{EntityFlags, EntitySoA, EntityType, TickStats};

#[cfg(test)]
mod tests {
    #[test]
    fn entity_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
