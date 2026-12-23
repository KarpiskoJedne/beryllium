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

    /// Load configuration from `BERYLLIUM_*` environment variables.
    ///
    /// Unset or invalid values keep the compiled defaults (and invalid values
    /// are logged as warnings by the caller through the returned error list
    /// when [`ServerConfig::from_env_checked`] is used). This keeps Docker
    /// Compose/Kubernetes deployments configurable without editing code.
    pub fn from_env() -> Self {
        let (config, warnings) = Self::from_env_checked();
        for warning in warnings {
            eprintln!("beryllium config warning: {warning}");
        }
        config
    }

    /// Parse `BERYLLIUM_*` environment variables and report invalid entries.
    pub fn from_env_checked() -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut warnings = Vec::new();

        if let Ok(value) = std::env::var("BERYLLIUM_BIND_ADDRESS") {
            if value.trim().is_empty() {
                warnings.push("BERYLLIUM_BIND_ADDRESS is empty; keeping default".into());
            } else {
                config.bind_address = value;
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_PORT") {
            match value.trim().parse::<u16>() {
                Ok(port) if port > 0 => config.port = port,
                _ => warnings.push(format!("invalid BERYLLIUM_PORT={value}; keeping default")),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_MOTD") {
            config.motd = value;
        }
        if let Ok(value) = std::env::var("BERYLLIUM_MAX_PLAYERS") {
            match value.trim().parse::<u32>() {
                Ok(max) => config.max_players = max,
                Err(_) => warnings.push(format!(
                    "invalid BERYLLIUM_MAX_PLAYERS={value}; keeping default"
                )),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_VIEW_DISTANCE") {
            match value.trim().parse::<u8>() {
                Ok(distance) if (2..=32).contains(&distance) => {
                    config.view_distance = distance;
                }
                _ => warnings.push(format!(
                    "invalid BERYLLIUM_VIEW_DISTANCE={value} (expected 2..=32); keeping default"
                )),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_ONLINE_MODE") {
            match parse_bool(&value) {
                Some(enabled) => config.online_mode = enabled,
                None => warnings.push(format!(
                    "invalid BERYLLIUM_ONLINE_MODE={value}; keeping default"
                )),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_ENCRYPTION_KEY") {
            match parse_hex_key(&value) {
                Some(key) => config.encryption_key = Some(key),
                None => warnings.push(
                    "invalid BERYLLIUM_ENCRYPTION_KEY (expected 32 hex chars); keeping unset"
                        .into(),
                ),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_WORLD_DIR") {
            if value.trim().is_empty() {
                warnings.push("BERYLLIUM_WORLD_DIR is empty; keeping default".into());
            } else {
                config.world_dir = PathBuf::from(value);
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_STORAGE_COMPRESSION") {
            match value.trim().to_ascii_lowercase().as_str() {
                "none" => config.storage_compression = Compression::None,
                "lz4" => config.storage_compression = Compression::Lz4,
                "zstd" | "zstd-fast" | "zstdfast" => config.storage_compression = Compression::Zstd,
                _ => warnings.push(format!(
                    "invalid BERYLLIUM_STORAGE_COMPRESSION={value}; keeping default"
                )),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_USE_IO_URING") {
            match parse_bool(&value) {
                Some(enabled) => config.use_io_uring = enabled,
                None => warnings.push(format!(
                    "invalid BERYLLIUM_USE_IO_URING={value}; keeping default"
                )),
            }
        }
        if let Ok(value) = std::env::var("BERYLLIUM_STORAGE_READ_WORKERS") {
            match value.trim().parse::<usize>() {
                Ok(workers) if workers > 0 => config.storage_read_workers = workers,
                _ => warnings.push(format!(
                    "invalid BERYLLIUM_STORAGE_READ_WORKERS={value}; keeping default"
                )),
            }
        }

        (config, warnings)
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_hex_key(value: &str) -> Option<[u8; 16]> {
    let value = value.trim();
    if value.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for (index, chunk) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let pair = std::str::from_utf8(chunk).ok()?;
        key[index] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_helpers_validate_values() {
        assert_eq!(parse_bool("TRUE"), Some(true));
        assert_eq!(parse_bool("0"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(
            parse_hex_key("00112233445566778899aabbccddeeff"),
            Some([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff,
            ])
        );
        assert_eq!(parse_hex_key("short"), None);
        assert_eq!(parse_hex_key("zz112233445566778899aabbccddeeff"), None);
    }
}
