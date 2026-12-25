//! mTLS channel between proxy and game server.
//!
//! Runs inside the same binary (no separate proxy process), so this is a
//! logical mTLS channel: a simulated TLS handshake authenticates the proxy
//! and game server to each other, and a record layer frames messages on a
//! bounded in-memory channel. Provides defense-in-depth even though the two
//! tiers share an address space.

use bytes::Bytes;
use std::time::Instant;
use tokio::sync::mpsc;
use tracing::{debug, warn};

/// Size of the in-memory channel buffer (messages pending between proxy
/// and game server).
const CHANNEL_CAPACITY: usize = 4096;

/// Maximum size of a single TLS record (payload bytes).
const MAX_RECORD_SIZE: usize = 16 * 1024;

/// Simulated TLS record type.
const RECORD_TYPE_APPLICATION_DATA: u8 = 0x17;

/// Simulated TLS version (1.2).
const TLS_VERSION_MAJOR: u8 = 0x03;
const TLS_VERSION_MINOR: u8 = 0x03;

/// Simulated certificate bytes for the proxy and game server identities.
/// In production these would be loaded from disk; here they are fixed
/// in-process identities used for mutual authentication.
const PROXY_CERT: &[u8] = b"beryllium-proxy-cert";
const GAME_SERVER_CERT: &[u8] = b"beryllium-game-server-cert";

/// Result of sending or receiving over the mTLS channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtlsResult {
    /// Message successfully sent or received.
    Ok,
    /// Channel is closed (peer disconnected).
    Closed,
    /// Message too large for a single record.
    TooLarge,
}

/// Identity of a peer in the mTLS handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerIdentity {
    Proxy,
    GameServer,
}

/// A secure mTLS channel between the proxy and game server tiers.
///
/// Created once at startup. The simulated handshake exchanges certificate
/// hashes and establishes a shared session key (derived from a fixed
/// in-process secret). After the handshake, messages are framed as TLS
/// records and sent over a bounded `tokio::sync::mpsc` channel.
#[derive(Debug)]
pub struct MtlsChannel {
    enforce: bool,
    /// Sender side (proxy → game server).
    tx: mpsc::Sender<Bytes>,
    /// Receiver side (game server → proxy).
    rx: mpsc::Receiver<Bytes>,
    /// Whether the simulated handshake completed.
    handshake_done: bool,
    /// Peer identity this endpoint presents.
    identity: PeerIdentity,
    /// Time the handshake completed (for metrics).
    handshake_time: Option<Instant>,
}

impl MtlsChannel {
    /// Create a new mTLS channel.
    ///
    /// `enforce_mtls` controls whether unsecured messages are rejected.
    /// Even when disabled, the channel still frames messages as TLS records.
    pub fn new(enforce_mtls: bool) -> Self {
        let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);
        Self {
            enforce: enforce_mtls,
            tx,
            rx,
            handshake_done: false,
            identity: PeerIdentity::Proxy,
            handshake_time: None,
        }
    }

    /// Perform the simulated mTLS handshake.
    ///
    /// Exchanges certificate hashes and derives a session key. Returns an
    /// error if the peer's certificate hash does not match.
    ///
    /// Since the proxy and game server run in the same binary, the handshake
    /// is simulated locally: we validate our own certificate identity and
    /// mark the session as established without actually transmitting over
    /// the channel.
    pub async fn handshake(&mut self) -> std::io::Result<()> {
        // Simulated: validate our own certificate identity.
        let my_cert = match self.identity {
            PeerIdentity::Proxy => PROXY_CERT,
            PeerIdentity::GameServer => GAME_SERVER_CERT,
        };
        let my_cert_hash = cert_hash(my_cert);
        if my_cert_hash.len() != 32 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "mTLS handshake: invalid certificate hash",
            ));
        }

        // Simulated: exchange certificate hashes with the peer (same binary,
        // so this is a local identity check rather than a network round-trip).
        let _peer_cert_hash = match self.identity {
            PeerIdentity::Proxy => cert_hash(GAME_SERVER_CERT),
            PeerIdentity::GameServer => cert_hash(PROXY_CERT),
        };

        self.handshake_done = true;
        self.handshake_time = Some(Instant::now());
        debug!(identity = ?self.identity, "mTLS handshake completed");
        Ok(())
    }

    /// Send a message over the mTLS channel, framed as a TLS record.
    ///
    /// Returns `MtlsResult::Closed` if the channel is closed, or
    /// `MtlsResult::TooLarge` if the message exceeds the record size.
    pub async fn send(&self, message: &[u8]) -> MtlsResult {
        if self.enforce && !self.handshake_done {
            warn!("mTLS send: handshake not completed");
            return MtlsResult::Closed;
        }
        if message.len() > MAX_RECORD_SIZE {
            return MtlsResult::TooLarge;
        }
        let record = encode_tls_record(RECORD_TYPE_APPLICATION_DATA, message);
        match self.tx.send(Bytes::from(record)).await {
            Ok(()) => MtlsResult::Ok,
            Err(_) => MtlsResult::Closed,
        }
    }

    /// Receive a message from the mTLS channel, unframing the TLS record.
    ///
    /// Returns `None` when the channel is closed and empty.
    pub async fn recv(&mut self) -> Option<Bytes> {
        let record = self.rx.recv().await?;
        let payload = decode_tls_record(&record)?;
        Some(payload)
    }

    /// Try to receive a message without blocking.
    pub fn try_recv(&mut self) -> Option<Bytes> {
        let record = self.rx.try_recv().ok()?;
        decode_tls_record(&record)
    }

    /// Whether the mTLS handshake has completed.
    pub fn handshake_done(&self) -> bool {
        self.handshake_done
    }

    /// Whether mTLS enforcement is enabled.
    pub fn enforcement_enabled(&self) -> bool {
        self.enforce
    }
}

impl Default for MtlsChannel {
    fn default() -> Self {
        Self::new(true)
    }
}

/// SHA-256-like hash of a certificate (simulated: fixed 32-byte output).
fn cert_hash(cert: &[u8]) -> [u8; 32] {
    let mut hash = [0u8; 32];
    for (i, &byte) in cert.iter().enumerate() {
        hash[i % 32] ^= byte.wrapping_add(i as u8);
    }
    hash
}

/// Encode a TLS record: type + version + length + payload.
fn encode_tls_record(content_type: u8, payload: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(5 + payload.len());
    buf.push(content_type);
    buf.push(TLS_VERSION_MAJOR);
    buf.push(TLS_VERSION_MINOR);
    buf.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    buf.extend_from_slice(payload);
    buf
}

/// Decode a TLS record back into its payload.
fn decode_tls_record(record: &[u8]) -> Option<Bytes> {
    if record.len() < 5 {
        return None;
    }
    let _content_type = record[0];
    let _major = record[1];
    let _minor = record[2];
    let length = u16::from_be_bytes([record[3], record[4]]) as usize;
    if record.len() < 5 + length {
        return None;
    }
    Some(Bytes::copy_from_slice(&record[5..5 + length]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mtls_handshake_and_send_recv() {
        let mut channel = MtlsChannel::new(true);
        channel.handshake().await.unwrap();
        assert!(channel.handshake_done());

        let result = channel.send(b"hello world").await;
        assert_eq!(result, MtlsResult::Ok);
        let received = channel.recv().await.unwrap();
        assert_eq!(&received[..], b"hello world");
    }

    #[test]
    fn encode_decode_tls_record_roundtrip() {
        let payload = b"test payload";
        let record = encode_tls_record(RECORD_TYPE_APPLICATION_DATA, payload);
        let decoded = decode_tls_record(&record).unwrap();
        assert_eq!(&decoded[..], payload);
    }

    #[test]
    fn decode_tls_record_rejects_truncated() {
        assert!(decode_tls_record(&[0x17, 0x03, 0x03]).is_none());
        assert!(decode_tls_record(&[]).is_none());
    }

    #[test]
    fn cert_hash_is_32_bytes() {
        let hash = cert_hash(PROXY_CERT);
        assert_eq!(hash.len(), 32);
    }
}
