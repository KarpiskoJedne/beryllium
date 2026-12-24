//! entities, players, collisions, simplified AI and pathfinding

#![warn(rust_2018_idioms)]

pub mod ai;
pub mod components;
pub mod mob;
pub mod pool;
pub mod spawn;
pub mod soa;

pub use ai::{AIAction, AIBehavior, FleeAI, FollowPlayerAI, WanderAI};
pub use ai::pathfinding::{PathRequest, PathResult, PathfindingWorkerPool};
pub use components::{EntityFlagsComponent, EntityTypeComponent, Owner, Position, Velocity};
pub use mob::{MobAIState, MobComponent, MobStats, MobType, zombie, skeleton, creeper, spider};
pub use pool::EntityPool;
pub use spawn::{create_mob, MobSpawnManager, SpawnRule};
pub use soa::{EntityFlags, EntitySoA, EntityType, TickStats};

#[cfg(test)]
mod tests {
    #[test]
    fn entity_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
