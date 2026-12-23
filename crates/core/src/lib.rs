//! Shared types, IDs, allocators, profiler, math.
//! Zero dependencies on higher layers.

#![warn(rust_2018_idioms)]

pub mod ecs;
pub mod ids;
pub mod math;
pub mod profiler;
pub mod queue;
pub mod region;
pub mod session;
pub mod tick;

pub use ecs::{Component, Query, Schedule, System, World};
pub use ids::EntityId;
pub use math::BlockPos;
pub use profiler::{CountingAllocator, ProfileSummary, Profiler, TickSnapshot};

#[cfg(test)]
#[global_allocator]
static TEST_GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;
pub use queue::BoundedQueue;
pub use region::Region;
pub use session::PlayerSession;
pub use tick::TickRate;

#[cfg(test)]
mod tests {
    #[test]
    fn core_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
