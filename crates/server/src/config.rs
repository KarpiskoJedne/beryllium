//! Server configuration.

/// Runtime server configuration.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_address: String,
    pub port: u16,
    pub motd: String,
    pub max_players: u32,
    pub view_distance: u8,
    pub online_mode: bool,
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
        }
    }
}
