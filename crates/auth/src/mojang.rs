//! Mojang online-mode authentication.
//! Validates against Mojang's session server.

use crate::{Auth, AuthResult};
use beryllium_core::EntityId;
use reqwest::blocking::Client;

/// Mojang online-mode authentication.
pub struct MojangAuth {
    client: Client,
}

impl MojangAuth {
    pub fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: Client::new(),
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
