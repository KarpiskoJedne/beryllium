//! entities, players, collisions, simplified AI and pathfinding

#![warn(rust_2018_idioms)]

pub mod ai;
pub mod components;
pub mod mob;
pub mod pool;
pub mod soa;
pub mod spawn;

pub use ai::pathfinding::{PathRequest, PathResult, PathfindingWorkerPool};
pub use ai::{AIAction, AIBehavior, FleeAI, FollowPlayerAI, WanderAI};
pub use components::{EntityFlagsComponent, EntityTypeComponent, Owner, Position, Velocity};
pub use mob::{MobAIState, MobComponent, MobStats, MobType, creeper, skeleton, spider, zombie};
pub use pool::EntityPool;
pub use soa::{EntityFlags, EntitySoA, EntityType, TickStats};
pub use spawn::{MobSpawnManager, SpawnRule, create_mob};

#[cfg(test)]
mod tests {
    #[test]
    fn entity_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
