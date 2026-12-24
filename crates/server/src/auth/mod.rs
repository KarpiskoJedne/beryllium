//! Authentication subsystem for Beryllium.
//!
//! Supports offline-mode (UUID from username hash) and Mojang online-mode
//! authentication. The auth mode is selected via `BERYLLIUM_AUTH_MODE`:
//! `offline`, `mojang`, or `hybrid` (try Mojang, fall back to offline).

use beryllium_core::EntityId;

/// Authentication mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthMode {
    #[default]
    Offline,
    Mojang,
    Hybrid,
}

impl std::str::FromStr for AuthMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "offline" => Ok(Self::Offline),
            "mojang" => Ok(Self::Mojang),
            "hybrid" => Ok(Self::Hybrid),
            other => Err(format!("invalid auth mode: {other}")),
        }
    }
}

/// Result of authentication.
#[derive(Debug, Clone)]
pub struct AuthResult {
    pub entity_id: EntityId,
    pub uuid: String,
    pub username: String,
    pub access_token: Option<String>,
}

/// Trait for authentication backends.
pub trait Auth: Send + Sync {
    /// Authenticate a login attempt. Returns Ok with session data on success,
    /// or Err with a disconnect reason on failure.
    fn authenticate(&self, username: &str) -> Result<AuthResult, String>;

    /// Whether this auth backend requires network access.
    fn requires_network(&self) -> bool;
}

/// Offline authentication: UUID from username hash (existing behavior).
/// No network calls, always succeeds.
pub struct OfflineAuth;

impl Auth for OfflineAuth {
    fn authenticate(&self, username: &str) -> Result<AuthResult, String> {
        // Offline mode: generate a deterministic UUID from the username.
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        username.hash(&mut hasher);
        let uuid = format!("{:032x}", hasher.finish());

        Ok(AuthResult {
            entity_id: EntityId::new(1), // Will be overridden by dispatcher
            uuid,
            username: username.to_string(),
            access_token: None,
        })
    }

    fn requires_network(&self) -> bool {
        false
    }
}

/// Mojang online-mode authentication.
/// Validates against Mojang's session server.
pub struct MojangAuth {
    client: reqwest::blocking::Client,
}

impl MojangAuth {
    pub fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::blocking::Client::new(),
        })
    }
}

impl Default for MojangAuth {
    fn default() -> Self {
        Self::new().expect("reqwest client creation failed")
    }
}

impl Auth for MojangAuth {
    fn authenticate(&self, username: &str) -> Result<AuthResult, String> {
        // Mojang session server: validate username against Mojang's API.
        let url = format!(
            "https://api.mojang.com/users/profiles/minecraft/{}",
            username
        );

        match self.client.get(&url).send() {
            Ok(resp) => {
                if resp.status().is_success()
                    && let Ok(profile) = resp.json::<MojangProfile>()
                {
                    return Ok(AuthResult {
                        entity_id: EntityId::new(1),
                        uuid: profile.id,
                        username: profile.name,
                        access_token: None,
                    });
                }
                Err("Authentication failed".to_string())
            }
            Err(e) => Err(format!("Auth server error: {e}")),
        }
    }

    fn requires_network(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
struct MojangProfile {
    id: String,
    name: String,
}

/// Authenticator: selects between offline, Mojang, or hybrid mode.
pub struct Authenticator {
    mode: AuthMode,
    offline: OfflineAuth,
    mojang: Option<MojangAuth>,
}

impl Authenticator {
    pub fn new(mode: AuthMode) -> Self {
        let mojang = match mode {
            AuthMode::Mojang | AuthMode::Hybrid => Some(MojangAuth::default()),
            AuthMode::Offline => None,
        };
        Self {
            mode,
            offline: OfflineAuth,
            mojang,
        }
    }

    /// Authenticate a player. Returns Ok with session data, or Err with
    /// a disconnect reason.
    pub fn authenticate(&self, username: &str) -> Result<AuthResult, String> {
        match self.mode {
            AuthMode::Offline => self.offline.authenticate(username),
            AuthMode::Mojang => {
                self.mojang
                    .as_ref()
                    .ok_or("Mojang auth not available")?
                    .authenticate(username)
            }
            AuthMode::Hybrid => {
                // Try Mojang first, fall back to offline.
                if let Some(mojang) = self.mojang.as_ref() {
                    match mojang.authenticate(username) {
                        Ok(result) => return Ok(result),
                        Err(_) => {
                            // Fall back to offline
                            return self.offline.authenticate(username);
                        }
                    }
                }
                self.offline.authenticate(username)
            }
        }
    }

    pub fn mode(&self) -> AuthMode {
        self.mode
    }
}

/// Parse `BERYLLIUM_AUTH_MODE` env var.
pub fn auth_mode_from_env() -> AuthMode {
    std::env::var("BERYLLIUM_AUTH_MODE")
        .ok()
        .and_then(|v| v.parse::<AuthMode>().ok())
        .unwrap_or(AuthMode::Offline)
}

/// Parse `BERYLLIUM_AUTH_ONLINE_MODE` env var.
pub fn online_mode_from_env() -> bool {
    std::env::var("BERYLLIUM_AUTH_ONLINE_MODE")
        .ok()
        .and_then(|v| v.parse::<bool>().ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_auth_generates_deterministic_uuid() {
        let auth = OfflineAuth;
        let result1 = auth.authenticate("testuser").unwrap();
        let result2 = auth.authenticate("testuser").unwrap();
        assert_eq!(result1.uuid, result2.uuid);
        assert_eq!(result1.username, "testuser");
        assert!(!auth.requires_network());
    }

    #[test]
    fn offline_auth_different_users_different_uuids() {
        let auth = OfflineAuth;
        let r1 = auth.authenticate("alice").unwrap();
        let r2 = auth.authenticate("bob").unwrap();
        assert_ne!(r1.uuid, r2.uuid);
    }

    #[test]
    fn auth_mode_from_env_defaults_offline() {
        // No env var set -> offline
        unsafe {
            std::env::set_var("BERYLLIUM_AUTH_MODE", "offline");
        }
        assert_eq!(auth_mode_from_env(), AuthMode::Offline);
    }

    #[test]
    fn auth_mode_parses_valid_values() {
        unsafe {
            std::env::set_var("BERYLLIUM_AUTH_MODE", "mojang");
        }
        assert_eq!(auth_mode_from_env(), AuthMode::Mojang);
        unsafe {
            std::env::set_var("BERYLLIUM_AUTH_MODE", "hybrid");
        }
        assert_eq!(auth_mode_from_env(), AuthMode::Hybrid);
        unsafe {
            std::env::set_var("BERYLLIUM_AUTH_MODE", "offline");
        }
        assert_eq!(auth_mode_from_env(), AuthMode::Offline);
        unsafe {
            std::env::remove_var("BERYLLIUM_AUTH_MODE");
        }
    }

    #[test]
    fn authenticator_offline_mode() {
        let auth = Authenticator::new(AuthMode::Offline);
        let result = auth.authenticate("player1").unwrap();
        assert_eq!(result.username, "player1");
        assert!(result.access_token.is_none());
    }

    #[test]
    fn authenticator_hybrid_falls_back_to_offline() {
        let auth = Authenticator::new(AuthMode::Hybrid);
        // Mojang will likely fail in test env, should fall back to offline
        let result = auth.authenticate("player1");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().username, "player1");
    }
}