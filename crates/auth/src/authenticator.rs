//! Authenticator: selects between offline, Mojang, or hybrid mode.

use crate::mojang::MojangAuth;
use crate::offline::OfflineAuth;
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

/// Authentication error type.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("authentication failed: {0}")]
    Failed(String),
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
            AuthMode::Mojang => self
                .mojang
                .as_ref()
                .ok_or("Mojang auth not available")?
                .authenticate(username),
            AuthMode::Hybrid => {
                if let Some(mojang) = self.mojang.as_ref() {
                    match mojang.authenticate(username) {
                        Ok(result) => return Ok(result),
                        Err(_) => {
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
#[allow(dead_code)]
pub fn auth_mode_from_env() -> AuthMode {
    std::env::var("BERYLLIUM_AUTH_MODE")
        .ok()
        .and_then(|v| v.parse::<AuthMode>().ok())
        .unwrap_or(AuthMode::Offline)
}

/// Parse an auth-mode string, returning `None` for unknown values.
#[allow(dead_code)]
pub fn parse_auth_mode(value: &str) -> Option<AuthMode> {
    value.parse::<AuthMode>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offline_uuid;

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
    fn offline_uuid_matches_vanilla_md5_v3() {
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        let uuid = offline_uuid("testuser");
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "3");
        let variant = u8::from_str_radix(&uuid[19..20], 16).unwrap();
        assert_eq!(variant & 0b1100, 0b1000);
    }

    #[test]
    fn auth_mode_parses_valid_values() {
        assert_eq!(super::parse_auth_mode("offline"), Some(AuthMode::Offline));
        assert_eq!(super::parse_auth_mode("mojang"), Some(AuthMode::Mojang));
        assert_eq!(super::parse_auth_mode("HYBRID"), Some(AuthMode::Hybrid));
        assert_eq!(super::parse_auth_mode("invalid"), None);
    }
}
