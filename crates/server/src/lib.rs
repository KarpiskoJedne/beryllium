//! entry point, configuration, region and network orchestration

#![warn(rust_2018_idioms)]

pub mod config;
pub mod tick;
pub mod world;

pub use config::ServerConfig;
pub use tick::{SPAWN_POSITION, run_tick, within_interest};
pub use world::WorldState;

#[cfg(test)]
mod tests {
    #[test]
    fn server_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
