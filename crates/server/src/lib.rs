//! entry point, configuration, region and network orchestration

#![warn(rust_2018_idioms)]

pub mod config;

pub use config::ServerConfig;

#[cfg(test)]
mod tests {
    #[test]
    fn server_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
