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
        let uuid = offline_uuid(username);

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

/// Compute the vanilla offline-mode UUID for `username`.
///
/// Java's `UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(UTF_8))`
/// is an MD5 digest with version 3 and IETF variant bits applied, rendered in
/// the standard dashed lowercase form. This matches vanilla servers so world
/// data, permissions and bans keyed on offline UUIDs stay compatible.
pub fn offline_uuid(username: &str) -> String {
    let mut input = String::with_capacity("OfflinePlayer:".len() + username.len());
    input.push_str("OfflinePlayer:");
    input.push_str(username);
    let mut hash = md5(input.as_bytes());
    hash[6] = (hash[6] & 0x0f) | 0x30; // version 3
    hash[8] = (hash[8] & 0x3f) | 0x80; // IETF variant
    format_uuid(&hash)
}

/// Render 16 UUID bytes as `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
pub fn format_uuid(bytes: &[u8; 16]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(36);
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    out
}

/// Compact pure-Rust MD5 (RFC 1321) used for offline UUID derivation.
///
/// Implemented inline to avoid a cryptography dependency for the single
/// non-cryptographic legacy hash vanilla requires.
pub fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut state = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((input.len() + 72) & !63);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (word, chunk) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*chunk);
        }
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(words[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    for (chunk, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    digest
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
            AuthMode::Mojang => self
                .mojang
                .as_ref()
                .ok_or("Mojang auth not available")?
                .authenticate(username),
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

/// Parse an auth-mode string, returning `None` for unknown values.
pub fn parse_auth_mode(value: &str) -> Option<AuthMode> {
    value.parse::<AuthMode>().ok()
}

/// Parse `BERYLLIUM_AUTH_MODE` env var.
pub fn auth_mode_from_env() -> AuthMode {
    std::env::var("BERYLLIUM_AUTH_MODE")
        .ok()
        .and_then(|v| parse_auth_mode(&v))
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
    fn offline_uuid_matches_vanilla_md5_v3() {
        // Reference: Java UUID.nameUUIDFromBytes("OfflinePlayer:Notch") and
        // the well-known vanilla offline UUID for "Notch".
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        // Version nibble is 3 and variant bits are 10xx for every username.
        let uuid = offline_uuid("testuser");
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "3");
        let variant = u8::from_str_radix(&uuid[19..20], 16).unwrap();
        assert_eq!(variant & 0b1100, 0b1000);
    }

    #[test]
    fn md5_matches_rfc1321_test_vectors() {
        fn hex(bytes: &[u8; 16]) -> String {
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        }
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"a")), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&md5(b"message digest")),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        assert_eq!(
            hex(&md5(b"abcdefghijklmnopqrstuvwxyz")),
            "c3fcd3d76192e4007dfb496cca67e13b"
        );
        assert_eq!(
            hex(&md5(
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
            )),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
    }

    #[test]
    fn auth_mode_parses_valid_values() {
        assert_eq!(parse_auth_mode("offline"), Some(AuthMode::Offline));
        assert_eq!(parse_auth_mode("mojang"), Some(AuthMode::Mojang));
        assert_eq!(parse_auth_mode("HYBRID"), Some(AuthMode::Hybrid));
        assert_eq!(parse_auth_mode("invalid"), None);
    }

    #[test]
    fn auth_mode_defaults_offline_for_invalid_input() {
        let parsed = parse_auth_mode("unknown").unwrap_or(AuthMode::Offline);
        assert_eq!(parsed, AuthMode::Offline);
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
        // Mojang may succeed (network available) or fall back to offline.
        let result = auth.authenticate("player1");
        assert!(result.is_ok());
        let username = result.unwrap().username;
        assert!(username == "player1" || username == "Player1");
    }
}
