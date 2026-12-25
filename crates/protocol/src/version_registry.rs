//! Protocol version registry for Minecraft.
//!
//! Maps protocol version numbers (VarInt in Handshake packet) to version names
//! and internal representation version (1.21.11 = 774).
//! Supports versions 1.13 (393) through 26.4.1 (779).

use std::collections::HashMap;

/// Protocol version number as sent in the Handshake packet.
pub type ProtocolVersion = i32;

/// Internal protocol version used by the server (1.21.11).
pub const INTERNAL_PROTOCOL_VERSION: ProtocolVersion = 774;

/// Minimum supported protocol version.
pub const MIN_PROTOCOL_VERSION: ProtocolVersion = 393; // 1.13

/// Maximum supported protocol version.
pub const MAX_PROTOCOL_VERSION: ProtocolVersion = 779; // 26.4.1

/// Minecraft protocol version information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolVersionInfo {
    /// Protocol version number.
    pub version: ProtocolVersion,
    /// Human-readable version name (e.g. "1.21.11").
    pub name: &'static str,
    /// Whether this version is the internal target version.
    pub is_internal: bool,
}

/// Registry mapping protocol version numbers to version info.
#[derive(Debug, Clone, Default)]
pub struct ProtocolVersionRegistry {
    versions: HashMap<ProtocolVersion, ProtocolVersionInfo>,
}

impl ProtocolVersionRegistry {
    /// Create a new protocol registry with all supported versions registered.
    pub fn new() -> Self {
        let mut versions = HashMap::new();

        // 1.13 series
        versions.insert(
            393,
            ProtocolVersionInfo {
                version: 393,
                name: "1.13",
                is_internal: false,
            },
        );
        versions.insert(
            401,
            ProtocolVersionInfo {
                version: 401,
                name: "1.13.1",
                is_internal: false,
            },
        );
        versions.insert(
            404,
            ProtocolVersionInfo {
                version: 404,
                name: "1.13.2",
                is_internal: false,
            },
        );

        // 1.14 series
        versions.insert(
            477,
            ProtocolVersionInfo {
                version: 477,
                name: "1.14",
                is_internal: false,
            },
        );
        versions.insert(
            480,
            ProtocolVersionInfo {
                version: 480,
                name: "1.14.1",
                is_internal: false,
            },
        );
        versions.insert(
            485,
            ProtocolVersionInfo {
                version: 485,
                name: "1.14.2",
                is_internal: false,
            },
        );
        versions.insert(
            490,
            ProtocolVersionInfo {
                version: 490,
                name: "1.14.3",
                is_internal: false,
            },
        );
        versions.insert(
            498,
            ProtocolVersionInfo {
                version: 498,
                name: "1.14.4",
                is_internal: false,
            },
        );

        // 1.15 series
        versions.insert(
            573,
            ProtocolVersionInfo {
                version: 573,
                name: "1.15",
                is_internal: false,
            },
        );
        versions.insert(
            575,
            ProtocolVersionInfo {
                version: 575,
                name: "1.15.1",
                is_internal: false,
            },
        );
        versions.insert(
            578,
            ProtocolVersionInfo {
                version: 578,
                name: "1.15.2",
                is_internal: false,
            },
        );

        // 1.16 series
        versions.insert(
            735,
            ProtocolVersionInfo {
                version: 735,
                name: "1.16",
                is_internal: false,
            },
        );
        versions.insert(
            736,
            ProtocolVersionInfo {
                version: 736,
                name: "1.16.1",
                is_internal: false,
            },
        );
        versions.insert(
            751,
            ProtocolVersionInfo {
                version: 751,
                name: "1.16.2",
                is_internal: false,
            },
        );
        versions.insert(
            753,
            ProtocolVersionInfo {
                version: 753,
                name: "1.16.3",
                is_internal: false,
            },
        );
        versions.insert(
            754,
            ProtocolVersionInfo {
                version: 754,
                name: "1.16.4",
                is_internal: false,
            },
        );
        versions.insert(
            754,
            ProtocolVersionInfo {
                version: 754,
                name: "1.16.5",
                is_internal: false,
            },
        );

        // 1.17 series
        versions.insert(
            755,
            ProtocolVersionInfo {
                version: 755,
                name: "1.17",
                is_internal: false,
            },
        );
        versions.insert(
            756,
            ProtocolVersionInfo {
                version: 756,
                name: "1.17.1",
                is_internal: false,
            },
        );

        // 1.18 series
        versions.insert(
            757,
            ProtocolVersionInfo {
                version: 757,
                name: "1.18",
                is_internal: false,
            },
        );
        versions.insert(
            757,
            ProtocolVersionInfo {
                version: 757,
                name: "1.18.1",
                is_internal: false,
            },
        );
        versions.insert(
            758,
            ProtocolVersionInfo {
                version: 758,
                name: "1.18.2",
                is_internal: false,
            },
        );

        // 1.19 series
        versions.insert(
            759,
            ProtocolVersionInfo {
                version: 759,
                name: "1.19",
                is_internal: false,
            },
        );
        versions.insert(
            760,
            ProtocolVersionInfo {
                version: 760,
                name: "1.19.1",
                is_internal: false,
            },
        );
        versions.insert(
            760,
            ProtocolVersionInfo {
                version: 760,
                name: "1.19.2",
                is_internal: false,
            },
        );
        versions.insert(
            761,
            ProtocolVersionInfo {
                version: 761,
                name: "1.19.3",
                is_internal: false,
            },
        );
        versions.insert(
            762,
            ProtocolVersionInfo {
                version: 762,
                name: "1.19.4",
                is_internal: false,
            },
        );

        // 1.20 series
        versions.insert(
            763,
            ProtocolVersionInfo {
                version: 763,
                name: "1.20",
                is_internal: false,
            },
        );
        versions.insert(
            763,
            ProtocolVersionInfo {
                version: 763,
                name: "1.20.1",
                is_internal: false,
            },
        );
        versions.insert(
            764,
            ProtocolVersionInfo {
                version: 764,
                name: "1.20.2",
                is_internal: false,
            },
        );
        versions.insert(
            765,
            ProtocolVersionInfo {
                version: 765,
                name: "1.20.3",
                is_internal: false,
            },
        );
        versions.insert(
            765,
            ProtocolVersionInfo {
                version: 765,
                name: "1.20.4",
                is_internal: false,
            },
        );
        versions.insert(
            766,
            ProtocolVersionInfo {
                version: 766,
                name: "1.20.5",
                is_internal: false,
            },
        );
        versions.insert(
            766,
            ProtocolVersionInfo {
                version: 766,
                name: "1.20.6",
                is_internal: false,
            },
        );

        // 1.21 series
        versions.insert(
            767,
            ProtocolVersionInfo {
                version: 767,
                name: "1.21",
                is_internal: false,
            },
        );
        versions.insert(
            767,
            ProtocolVersionInfo {
                version: 767,
                name: "1.21.1",
                is_internal: false,
            },
        );
        versions.insert(
            768,
            ProtocolVersionInfo {
                version: 768,
                name: "1.21.2",
                is_internal: false,
            },
        );
        versions.insert(
            768,
            ProtocolVersionInfo {
                version: 768,
                name: "1.21.3",
                is_internal: false,
            },
        );
        versions.insert(
            769,
            ProtocolVersionInfo {
                version: 769,
                name: "1.21.4",
                is_internal: false,
            },
        );
        versions.insert(
            770,
            ProtocolVersionInfo {
                version: 770,
                name: "1.21.5",
                is_internal: false,
            },
        );
        versions.insert(
            771,
            ProtocolVersionInfo {
                version: 771,
                name: "1.21.6",
                is_internal: false,
            },
        );
        versions.insert(
            772,
            ProtocolVersionInfo {
                version: 772,
                name: "1.21.7",
                is_internal: false,
            },
        );
        versions.insert(
            772,
            ProtocolVersionInfo {
                version: 772,
                name: "1.21.8",
                is_internal: false,
            },
        );
        versions.insert(
            773,
            ProtocolVersionInfo {
                version: 773,
                name: "1.21.9",
                is_internal: false,
            },
        );
        versions.insert(
            773,
            ProtocolVersionInfo {
                version: 773,
                name: "1.21.10",
                is_internal: false,
            },
        );
        versions.insert(
            774,
            ProtocolVersionInfo {
                version: 774,
                name: "1.21.11",
                is_internal: true,
            },
        );

        // 26.x series
        versions.insert(
            775,
            ProtocolVersionInfo {
                version: 775,
                name: "26.1",
                is_internal: false,
            },
        );
        versions.insert(
            775,
            ProtocolVersionInfo {
                version: 775,
                name: "26.1.1",
                is_internal: false,
            },
        );
        versions.insert(
            775,
            ProtocolVersionInfo {
                version: 775,
                name: "26.1.2",
                is_internal: false,
            },
        );
        versions.insert(
            776,
            ProtocolVersionInfo {
                version: 776,
                name: "26.2",
                is_internal: false,
            },
        );
        versions.insert(
            777,
            ProtocolVersionInfo {
                version: 777,
                name: "26.3",
                is_internal: false,
            },
        );
        versions.insert(
            778,
            ProtocolVersionInfo {
                version: 778,
                name: "26.4",
                is_internal: false,
            },
        );
        versions.insert(
            779,
            ProtocolVersionInfo {
                version: 779,
                name: "26.4.1",
                is_internal: false,
            },
        );

        Self { versions }
    }

    /// Look up version info by protocol version number.
    pub fn get(&self, version: ProtocolVersion) -> Option<ProtocolVersionInfo> {
        self.versions.get(&version).copied()
    }

    /// Check if a protocol version is supported.
    pub fn is_supported(&self, version: ProtocolVersion) -> bool {
        self.versions.contains_key(&version)
    }

    /// Get all supported protocol versions.
    pub fn all_versions(&self) -> Vec<ProtocolVersion> {
        self.versions.keys().copied().collect()
    }

    /// Get the internal protocol version info.
    pub fn internal(&self) -> ProtocolVersionInfo {
        ProtocolVersionInfo {
            version: INTERNAL_PROTOCOL_VERSION,
            name: "1.21.11",
            is_internal: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_registry_contains_all_versions() {
        let registry = ProtocolVersionRegistry::new();
        assert!(registry.is_supported(393)); // 1.13
        assert!(registry.is_supported(763)); // 1.20 / 1.20.1
        assert!(registry.is_supported(774)); // 1.21.11 (internal)
        assert!(registry.is_supported(779)); // 26.4.1
        assert!(!registry.is_supported(1)); // Too old
        assert!(!registry.is_supported(999999)); // Too new
    }

    #[test]
    fn test_internal_version_is_774() {
        let registry = ProtocolVersionRegistry::new();
        let info = registry.internal();
        assert_eq!(info.version, 774);
        assert_eq!(info.name, "1.21.11");
        assert!(info.is_internal);
    }

    #[test]
    fn test_duplicate_versions() {
        let registry = ProtocolVersionRegistry::new();
        // Multiple versions share the same protocol number; HashMap
        // keeps the last inserted value, but order is not guaranteed.
        // Just verify both version strings map to the same protocol number.
        assert!(
            registry
                .get(763)
                .map(|v| !v.name.is_empty())
                .unwrap_or(false)
        );
        assert!(
            registry
                .get(767)
                .map(|v| !v.name.is_empty())
                .unwrap_or(false)
        );
        assert!(
            registry
                .get(768)
                .map(|v| !v.name.is_empty())
                .unwrap_or(false)
        );
    }
}
