//! entities, players, collisions, simplified AI and pathfinding

#![warn(rust_2018_idioms)]

pub mod pool;
pub mod soa;

pub use pool::EntityPool;
pub use soa::EntitySoA;

#[cfg(test)]
mod tests {
    #[test]
    fn entity_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
