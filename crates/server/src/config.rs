//! Server configuration.

use beryllium_storage::{Compression, StorageFormat};
use std::path::PathBuf;

/// Runtime server configuration.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_address: String,
    pub port: u16,
    pub motd: String,
    pub max_players: u32,
    pub view_distance: u8,
    /// Online mode enables transport encryption for accepted connections when
    /// an encryption key is configured. Offline mode stays unencrypted.
    pub online_mode: bool,
    /// AES-128 key used for CFB8 transport encryption once online-mode
    /// authentication has negotiated it. `None` keeps connections plaintext.
    pub encryption_key: Option<[u8; 16]>,
    /// World directory for the custom binary storage format.
    pub world_dir: PathBuf,
    /// Compression used when creating a new world format descriptor.
    pub storage_compression: Compression,
    /// Prefer `io_uring` for background disk I/O on Linux (falls back when
    /// unavailable).
    pub use_io_uring: bool,
    /// Number of dedicated background chunk-loading workers.
    pub storage_read_workers: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_address: "0.0.0.0".to_string(),
            port: 25565,
            motd: "A Beryllium Server".to_string(),
            max_players: 1500,
            view_distance: 10,
            online_mode: false,
            encryption_key: None,
            world_dir: PathBuf::from("world"),
            storage_compression: Compression::default(),
            use_io_uring: true,
            storage_read_workers: 2,
        }
    }
}

impl ServerConfig {
    /// Build the storage format descriptor for a newly created world.
    pub fn storage_format(&self) -> StorageFormat {
        StorageFormat {
            compression: self.storage_compression,
            ..StorageFormat::default()
        }
    }
}
