//! Embedded proxy layer for the Beryllium server binary.
//!
//! The proxy sits between the TCP listener and the region simulation.
//! It performs protocol detection on the Handshake (Phase 24), routes
//! players to region threads, secures proxy↔game communication with mTLS,
//! and coalesces packets per region before forwarding.
//!
//! Everything runs inside `beryllium-server` — there is no separate proxy
//! process. The proxy layer is a logical tier within the same binary.

use beryllium_core::region::REGION_SIZE_CHUNKS;
use beryllium_core::{BlockPos, Region};
use beryllium_protocol::{
    translation::ProtocolTranslatorManager,
    version_registry::{self, ProtocolVersion},
};

use crate::proxy::batch::BatchForwarder;
use crate::proxy::mtls::MtlsChannel;

pub mod batch;
pub mod listener;
pub mod mtls;

pub use listener::ProxyListener;

/// Configuration for the embedded proxy layer.
#[derive(Debug, Clone)]
pub struct ProxyConfig {
    /// Region width in chunks (must match `RegionConfig` in the server crate).
    pub region_size_chunks: i32,
    /// Capacity of each per-region outbound batch.
    pub batch_capacity: usize,
    /// Whether mTLS is enforced between proxy and game server.
    pub enforce_mtls: bool,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            region_size_chunks: REGION_SIZE_CHUNKS,
            batch_capacity: crate::batch::OUTBOUND_BATCH_CAPACITY,
            enforce_mtls: true,
        }
    }
}

/// The embedded proxy layer.
///
/// Holds the protocol translator manager, mTLS channel, and batch
/// forwarder. Region routing is delegated to `beryllium_core::Region`
/// (spatial partitioning, no global locks). Created once at startup and
/// shared across the tick loop.
pub struct Proxy {
    config: ProxyConfig,
    /// Protocol translator manager (Phase 24). Detects + translates packets.
    translator_manager: ProtocolTranslatorManager,
    /// Secure mTLS channel between proxy and game server.
    mtls: MtlsChannel,
    /// Coalesces packets per region before forwarding.
    batcher: BatchForwarder,
}

impl Proxy {
    /// Create a new proxy layer with default configuration.
    pub fn new() -> Self {
        Self::with_config(ProxyConfig::default())
    }

    /// Create a new proxy layer with the given configuration.
    pub fn with_config(config: ProxyConfig) -> Self {
        let mut translator_manager = ProtocolTranslatorManager::new();
        beryllium_protocol::translator::register_all(
            &mut translator_manager,
            &version_registry::ProtocolVersionRegistry::new(),
        );

        Self {
            config: config.clone(),
            translator_manager,
            mtls: MtlsChannel::new(config.enforce_mtls),
            batcher: BatchForwarder::new(config.batch_capacity),
        }
    }

    /// Detect the client protocol version from a Handshake payload.
    pub fn detect_protocol_version(&self, handshake_payload: &[u8]) -> Option<ProtocolVersion> {
        beryllium_protocol::translator::detect_protocol_version(handshake_payload)
    }

    /// Translate a serverbound packet body from client format to internal format.
    pub fn to_internal(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> beryllium_protocol::translation::TranslationResult {
        beryllium_protocol::translator::to_internal(
            &self.translator_manager,
            protocol_version,
            payload,
        )
    }

    /// Translate a clientbound packet body from internal format to client format.
    pub fn to_client(
        &self,
        protocol_version: ProtocolVersion,
        payload: &[u8],
    ) -> beryllium_protocol::translation::TranslationResult {
        beryllium_protocol::translator::to_client(
            &self.translator_manager,
            protocol_version,
            payload,
        )
    }

    /// Route a player position to a region ID using spatial partitioning
    /// (no global locks).
    pub fn route_position(&self, position: &BlockPos) -> Region {
        Region::from_block(*position)
    }

    /// Get the mTLS channel for proxy↔game communication.
    pub fn mtls(&self) -> &MtlsChannel {
        &self.mtls
    }

    /// Get a mutable reference to the mTLS channel (needed for handshake).
    pub fn mtls_mut(&mut self) -> &mut MtlsChannel {
        &mut self.mtls
    }

    /// Get the batch forwarder for per-region packet coalescing.
    pub fn batcher_mut(&mut self) -> &mut BatchForwarder {
        &mut self.batcher
    }

    /// Get the proxy configuration.
    pub fn config(&self) -> &ProxyConfig {
        &self.config
    }
}

impl Default for Proxy {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beryllium_core::BlockPos;

    #[test]
    fn proxy_default_registers_all_versions() {
        let proxy = Proxy::default();
        // Internal version always registered.
        assert!(proxy
            .translator_manager
            .is_supported(version_registry::INTERNAL_PROTOCOL_VERSION));
        // Oldest and newest supported versions registered via passthrough.
        assert!(proxy.translator_manager.is_supported(393));
        assert!(proxy.translator_manager.is_supported(779));
    }

    #[test]
    fn detect_protocol_version_from_handshake() {
        let proxy = Proxy::default();
        let mut buf = bytes::BytesMut::new();
        beryllium_protocol::varint::write_varint(&mut buf, 763);
        buf.extend_from_slice(b"localhost");
        let version = proxy.detect_protocol_version(&buf).unwrap();
        assert_eq!(version, 763);
    }

    #[test]
    fn route_position_spawn_region() {
        let proxy = Proxy::default();
        let pos = BlockPos::new(0, 64, 0);
        let region = proxy.route_position(&pos);
        assert_eq!(region.x, 0);
        assert_eq!(region.z, 0);
    }

    #[test]
    fn route_position_negative_coordinates() {
        let proxy = Proxy::default();
        let pos = BlockPos::new(-129, 64, -129);
        let region = proxy.route_position(&pos);
        // Region size: 8 chunks * 16 blocks = 128 blocks per region.
        // -129 / 128 = -2 (Euclidean division).
        assert_eq!(region.x, -2);
        assert_eq!(region.z, -2);
    }
}
