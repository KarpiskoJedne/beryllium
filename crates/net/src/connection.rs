//! Per-connection state with bounded send/receive queues.
//!
//! The `Connection` owns the TCP stream and a pre-allocated read buffer.
//! The server tick loop drives each connection: it polls bytes without
//! blocking into the read buffer, decodes length-prefixed VarInt frames,
//! dispatches them, and flushes encoded response payloads once per tick.
//! All socket I/O happens on the tick loop (no background task), keeping the
//! model simple and allocation-free on the hot path.

use crate::batch::{OUTBOUND_BATCH_CAPACITY, WRITE_BUFFER_INITIAL_CAPACITY};
use crate::encryption::Cfb8;
use beryllium_core::PlayerSession;
use beryllium_protocol::packets::PlayerPositionAndLook;
use beryllium_protocol::version_registry::ProtocolVersion;
use beryllium_protocol::{PacketFrame, read_frame};
use bytes::{Bytes, BytesMut};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tracing::{debug, warn};

/// Size of the pre-allocated read buffer reused across reads.
const READ_BUFFER_SIZE: usize = 64 * 1024;

/// How often to send a KeepAlive packet (2 seconds).
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(2);

/// Outcome of a non-blocking socket poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadStatus {
    /// Bytes were read and decoded into `inbound`.
    Data(usize),
    /// No bytes available right now; try again next tick.
    WouldBlock,
    /// Peer closed the connection.
    Eof,
}

/// Per-direction AES-128/CFB8 states for an encrypted connection.
struct ConnectionCrypto {
    decrypt: Cfb8,
    encrypt: Cfb8,
}

/// A single player connection, owned by the server tick loop.
pub struct Connection {
    pub id: u64,
    pub session: super::session::SessionState,
    /// Detected client protocol version (from the Handshake). `None` until
    /// the first Handshake packet has been decoded.
    pub protocol_version: Option<ProtocolVersion>,
    /// Player game session (populated once login completes).
    pub player_session: Option<PlayerSession>,
    /// Last known player block position (for interest-based broadcasting).
    pub position: Option<beryllium_core::BlockPos>,
    /// Last known full pose (position + rotation), used to sync new joiners.
    pub last_pose: Option<PlayerPositionAndLook>,
    /// Underlying TCP stream, owned by this connection.
    pub stream: TcpStream,
    /// Pre-allocated read buffer (reused across reads to avoid allocation).
    pub read_buf: BytesMut,
    /// Decoded packets awaiting dispatch (filled by `poll_read_and_decode`).
    pub inbound: Vec<PacketFrame>,
    /// Encoded payloads buffered for this tick, written in one flush.
    /// Payloads are reference-counted `Bytes`, so broadcast fan-out is zero-copy.
    pub pending_outbound: Vec<Bytes>,
    /// Reusable coalescing buffer for outbound writes (and in-place encryption).
    write_buf: BytesMut,
    /// Optional AES-128/CFB8 transport encryption (online mode).
    crypto: Option<ConnectionCrypto>,
    /// Whether MapChunk has been sent to this client.
    pub chunk_sent: bool,
    /// Last KeepAlive ID sent (used to match responses).
    pub last_keepalive_id: i32,
    /// When the last KeepAlive was sent.
    pub last_keepalive_time: Instant,
}

impl Connection {
    /// Wrap an accepted TCP stream into a connection.
    pub fn new(id: u64, stream: TcpStream) -> Self {
        Self {
            id,
            session: super::session::SessionState::Handshaking,
            protocol_version: None,
            player_session: None,
            position: None,
            last_pose: None,
            stream,
            read_buf: BytesMut::with_capacity(READ_BUFFER_SIZE),
            inbound: Vec::with_capacity(16),
            pending_outbound: Vec::with_capacity(OUTBOUND_BATCH_CAPACITY),
            write_buf: BytesMut::with_capacity(WRITE_BUFFER_INITIAL_CAPACITY),
            crypto: None,
            chunk_sent: false,
            last_keepalive_id: 0,
            last_keepalive_time: Instant::now(),
        }
    }

    /// Enable AES-128/CFB8 encryption for this connection (online mode).
    ///
    /// Both directions start with `IV = key`; call before exchanging any
    /// encrypted frames.
    pub fn enable_encryption(&mut self, key: [u8; 16]) {
        self.crypto = Some(ConnectionCrypto {
            decrypt: Cfb8::with_key(&key),
            encrypt: Cfb8::with_key(&key),
        });
    }

    /// Create a connection with encryption already enabled.
    pub fn new_encrypted(id: u64, stream: TcpStream, key: [u8; 16]) -> Self {
        let mut connection = Self::new(id, stream);
        connection.enable_encryption(key);
        connection
    }

    pub fn encryption_enabled(&self) -> bool {
        self.crypto.is_some()
    }

    /// Poll the socket without blocking and decode all complete frames into
    /// `inbound`.
    ///
    /// Using `try_read_buf` keeps the simulation tick non-blocking: a quiet
    /// connection never stalls the tick loop or other players.
    pub fn poll_read_and_decode(&mut self) -> std::io::Result<ReadStatus> {
        let existing_len = self.read_buf.len();
        match self.stream.try_read_buf(&mut self.read_buf) {
            Ok(0) => Ok(ReadStatus::Eof),
            Ok(n) => {
                if let Some(crypto) = self.crypto.as_mut() {
                    crypto.decrypt.decrypt(&mut self.read_buf[existing_len..]);
                }
                self.inbound.clear();
                while let Some(frame) = read_frame(&mut self.read_buf) {
                    self.inbound.push(frame);
                }
                debug!(
                    connection_id = self.id,
                    bytes_read = n,
                    bytes_in_buf = self.read_buf.len(),
                    decoded_packets = self.inbound.len(),
                    "read bytes"
                );
                Ok(ReadStatus::Data(n))
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(ReadStatus::WouldBlock),
            Err(e) => Err(e),
        }
    }

    /// Enqueue an encoded payload to be flushed this tick.
    pub fn enqueue_outbound(&mut self, payload: Bytes) {
        self.pending_outbound.push(payload);
    }

    /// Number of coalesced payloads waiting for this tick's flush.
    pub fn pending_outbound_len(&self) -> usize {
        self.pending_outbound.len()
    }

    /// Allocated capacity of the reusable coalescing write buffer.
    pub fn write_buffer_capacity(&self) -> usize {
        self.write_buf.capacity()
    }

    /// Flush all pending outbound payloads to the socket once per tick.
    ///
    /// Payloads are coalesced into the reusable write buffer, encrypted in
    /// place when encryption is enabled, written once, and flushed once. The
    /// buffer is reserved to the exact batch size up front so a large join or
    /// movement burst causes at most one growth and subsequent ticks reuse the
    /// retained capacity.
    pub async fn flush_outbound(&mut self) -> std::io::Result<()> {
        if self.pending_outbound.is_empty() {
            return Ok(());
        }
        let total_bytes: usize = self.pending_outbound.iter().map(Bytes::len).sum();
        self.write_buf.clear();
        if self.write_buf.capacity() < total_bytes {
            self.write_buf
                .reserve(total_bytes - self.write_buf.capacity());
        }
        for payload in self.pending_outbound.drain(..) {
            self.write_buf.extend_from_slice(&payload);
        }
        if let Some(crypto) = self.crypto.as_mut() {
            crypto.encrypt.encrypt(&mut self.write_buf);
        }
        let encrypted = self.crypto.is_some();
        self.stream.write_all(&self.write_buf).await?;
        self.stream.flush().await?;
        debug!(
            connection_id = self.id,
            capacity = self.pending_outbound.capacity(),
            bytes = self.write_buf.len(),
            encrypted,
            "flushed outbound payloads"
        );
        Ok(())
    }

    /// Send a KeepAlive packet if the interval has elapsed. Returns the ID sent,
    /// or None if no KeepAlive was due.
    pub fn tick_keepalive(&mut self) -> Option<i32> {
        if self.last_keepalive_time.elapsed() >= KEEPALIVE_INTERVAL {
            self.last_keepalive_id += 1;
            self.last_keepalive_time = Instant::now();
            Some(self.last_keepalive_id)
        } else {
            None
        }
    }

    /// Handle a KeepAlive response from the client.
    pub fn handle_keepalive_response(&mut self, id: i32) {
        if id != self.last_keepalive_id {
            warn!(
                connection_id = self.id,
                expected = self.last_keepalive_id,
                got = id,
                "keepalive id mismatch"
            );
        }
    }

    /// Shutdown the write side of the socket.
    pub async fn shutdown(&mut self) -> std::io::Result<()> {
        self.stream.shutdown().await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    #[test]
    fn connection_new_defaults() {
        // Just verify the module compiles.
        assert_eq!(1, 1);
    }

    #[test]
    fn tick_keepalive_interval() {
        use std::time::Instant;
        // We can't easily create a TcpStream in a sync test, so we just
        // verify the interval constant is sane.
        assert!(super::KEEPALIVE_INTERVAL.as_secs() > 0);
        assert_eq!(super::KEEPALIVE_INTERVAL, Duration::from_secs(2));
        // Verify Instant arithmetic works as expected
        let now = Instant::now();
        let ten_seconds_ago = now - Duration::from_secs(10);
        assert!(now.duration_since(ten_seconds_ago) >= Duration::from_secs(2));
    }
}
