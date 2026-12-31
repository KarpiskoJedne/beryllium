//! Per-connection state with bounded send/receive queues.
//!
//! The `Connection` owns the TCP stream and a `valence_protocol::PacketDecoder`
//! / `PacketEncoder` for wire encoding/decoding. The server tick loop drives
//! each connection: it polls bytes without blocking into the decoder, decodes
//! length-prefixed VarInt frames, dispatches them, and flushes encoded
//! response payloads once per tick.
//! All socket I/O happens on the tick loop (no background task), keeping the
//! model simple and allocation-free on the hot path.
//!
//! Only Minecraft 26.4.1 (protocol 779) is supported. Multi-version support
//! (ViaVersion / ViaBackwards) has been removed.

use crate::batch::{OUTBOUND_BATCH_CAPACITY, WRITE_BUFFER_INITIAL_CAPACITY};
use beryllium_core::PlayerSession;
use beryllium_protocol::packets::*;
use beryllium_protocol::{Cfb8, PacketDecoder, PacketEncoder, PacketFrame};
use beryllium_protocol::compression::{COMPRESSION_DISABLED, compress};
use beryllium_protocol::write_varint;
use bytes::{Bytes, BytesMut};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tracing::{debug, warn};

/// Size of the pre-allocated read buffer reused across reads.
const READ_BUFFER_SIZE: usize = 64 * 1024;

/// How often to send a KeepAlive packet (2 seconds).
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(2);

/// Maximum time to wait for a KeepAlive response before dropping the client.
pub const KEEPALIVE_TIMEOUT: Duration = Duration::from_secs(30);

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
    /// Player game session (populated once login completes).
    pub player_session: Option<PlayerSession>,
    /// Last known player block position (for interest-based broadcasting).
    pub position: Option<beryllium_core::BlockPos>,
    /// Last known full pose (position + rotation), used to sync new joiners.
    pub last_pose: Option<PlayerPositionAndLook>,
    /// Underlying TCP stream, owned by this connection.
    pub stream: TcpStream,
    /// Packet decoder for inbound frames.
    pub decoder: PacketDecoder,
    /// Persistent read buffer reused across reads.
    pub read_buf: BytesMut,
    /// Decoded packets awaiting dispatch (filled by `poll_read_and_decode`).
    pub inbound: Vec<PacketFrame>,
    /// Encoded payloads buffered for this tick, written in one flush.
    /// Payloads are reference-counted `Bytes`, so broadcast fan-out is zero-copy.
    pub pending_outbound: Vec<Bytes>,
    /// Reusable coalescing buffer for outbound writes (and in-place encryption).
    write_buf: BytesMut,
    /// Packet encoder for outbound frames.
    pub encoder: PacketEncoder,
    /// Optional AES-128/CFB8 transport encryption (online mode).
    crypto: Option<ConnectionCrypto>,
    /// Compression threshold for outbound packets (-1 = disabled).
    compression_threshold: i32,
    /// Whether MapChunk/ChunkData has been sent to this client.
    pub chunk_sent: bool,
    /// Whether Game Join has been sent after entering Play (deferred to next
    /// tick to avoid arriving in the same TCP segment as Login Success +
    /// Registry Data, which would cause the client to receive a Play-state
    /// packet while still in Configuration).
    pub game_join_pending: bool,
    /// Last KeepAlive ID sent (used to match responses).
    pub last_keepalive_id: u64,
    /// When the last KeepAlive was sent.
    pub last_keepalive_time: Instant,
    /// When the currently unanswered KeepAlive was sent, if any.
    keepalive_pending_since: Option<Instant>,
}

impl Connection {
    /// Wrap an accepted TCP stream into a connection.
    pub fn new(id: u64, stream: TcpStream) -> Self {
        Self {
            id,
            session: super::session::SessionState::Handshaking,
            player_session: None,
            position: None,
            last_pose: None,
            stream,
            decoder: PacketDecoder::new(),
            read_buf: BytesMut::with_capacity(READ_BUFFER_SIZE),
            inbound: Vec::with_capacity(16),
            pending_outbound: Vec::with_capacity(OUTBOUND_BATCH_CAPACITY),
            write_buf: BytesMut::with_capacity(WRITE_BUFFER_INITIAL_CAPACITY),
            encoder: PacketEncoder::new(),
            crypto: None,
            compression_threshold: COMPRESSION_DISABLED,
            chunk_sent: false,
            last_keepalive_id: 0,
            last_keepalive_time: Instant::now(),
            keepalive_pending_since: None,
            game_join_pending: false,
        }
    }

    /// Enable AES-128/CFB8 encryption for this connection (online mode).
    pub fn enable_encryption(&mut self, key: [u8; 16]) {
        self.crypto = Some(ConnectionCrypto {
            decrypt: Cfb8::with_key(&key),
            encrypt: Cfb8::with_key(&key),
        });
        self.decoder.enable_encryption(&key);
        self.encoder.enable_encryption(&key);
    }

    /// Create a connection with encryption already enabled.
    pub fn new_encrypted(id: u64, stream: TcpStream, key: [u8; 16]) -> Self {
        let mut connection = Self::new(id, stream);
        connection.enable_encryption(key);
        connection
    }

    /// Set the packet compression threshold.
    pub fn set_compression_threshold(&mut self, threshold: i32) {
        self.compression_threshold = threshold;
    }

    /// Current compression threshold.
    pub fn compression_threshold(&self) -> i32 {
        self.compression_threshold
    }

    pub fn encryption_enabled(&self) -> bool {
        self.crypto.is_some()
    }

    /// Poll the socket without blocking and decode all complete frames into
    /// `inbound`.
    pub fn poll_read_and_decode(&mut self) -> std::io::Result<ReadStatus> {
        let existing_len = self.read_buf.len();
        match self.stream.try_read_buf(&mut self.read_buf) {
            Ok(0) => Ok(ReadStatus::Eof),
            Ok(n) => {
                if let Some(crypto) = self.crypto.as_mut() {
                    crypto.decrypt.decrypt(&mut self.read_buf[existing_len..]);
                }
                let new_bytes = &self.read_buf[existing_len..];
                self.decoder.queue_slice(new_bytes);
                self.read_buf.clear();
                self.inbound.clear();
                while let Ok(Some(frame)) = self.decoder.try_next_packet() {
                    self.inbound.push(frame);
                }
                debug!(
                    connection_id = self.id,
                    bytes_read = n,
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
    pub async fn flush_outbound(&mut self) -> std::io::Result<()> {
        if self.pending_outbound.is_empty() {
            return Ok(());
        }

        self.write_buf.clear();

        // Take into a local Vec to avoid borrowing self mutably and immutably
        // at the same time.
        let payloads: Vec<Bytes> = std::mem::take(&mut self.pending_outbound);

        if self.compression_threshold >= 0 {
            for payload in payloads {
                let uncompressed_len = payload.len() as i32;
                if let Some(compressed) = compress(&payload, self.compression_threshold) {
                    let mut frame_body = BytesMut::new();
                    write_varint(&mut frame_body, 0); // data_length = 0 means compressed
                    write_varint(&mut frame_body, compressed.len() as i32);
                    frame_body.extend_from_slice(&compressed);
                    let packet_len = frame_body.len() as i32;
                    let mut framed = BytesMut::new();
                    write_varint(&mut framed, packet_len);
                    framed.extend_from_slice(&frame_body);
                    self.write_buf.extend_from_slice(&framed);
                } else {
                    let mut framed = BytesMut::new();
                    write_varint(&mut framed, uncompressed_len);
                    framed.extend_from_slice(&payload);
                    self.write_buf.extend_from_slice(&framed);
                }
            }
        } else {
            let total_bytes: usize = payloads.iter().map(Bytes::len).sum();
            if self.write_buf.capacity() < total_bytes {
                self.write_buf
                    .reserve(total_bytes - self.write_buf.capacity());
            }
            for payload in payloads {
                self.write_buf.extend_from_slice(&payload);
            }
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
            compressed = self.compression_threshold >= 0,
            "flushed outbound payloads"
        );
        Ok(())
    }

    /// Send a KeepAlive packet if the interval has elapsed and the previous
    /// KeepAlive has been answered. Returns the ID sent, or `None` if no
    /// KeepAlive was due (or one is still pending).
    pub fn tick_keepalive(&mut self) -> Option<u64> {
        self.tick_keepalive_at(Instant::now())
    }

    /// Deterministic variant of [`Self::tick_keepalive`] using an explicit
    /// clock value.
    pub fn tick_keepalive_at(&mut self, now: Instant) -> Option<u64> {
        if self.keepalive_pending_since.is_some() {
            return None;
        }
        if now.saturating_duration_since(self.last_keepalive_time) >= KEEPALIVE_INTERVAL {
            self.last_keepalive_id = self.last_keepalive_id.wrapping_add(1);
            self.last_keepalive_time = now;
            self.keepalive_pending_since = Some(now);
            Some(self.last_keepalive_id)
        } else {
            None
        }
    }

    /// Handle a KeepAlive response from the client. Returns `true` when the
    /// response matched the outstanding KeepAlive.
    pub fn handle_keepalive_response(&mut self, id: u64) -> bool {
        if id == self.last_keepalive_id && self.keepalive_pending_since.is_some() {
            self.keepalive_pending_since = None;
            true
        } else {
            warn!(
                connection_id = self.id,
                expected = self.last_keepalive_id,
                got = id,
                pending = self.keepalive_pending_since.is_some(),
                "unexpected keepalive response"
            );
            false
        }
    }

    /// Whether the connection has an unanswered KeepAlive older than the
    /// timeout and should be considered dead.
    pub fn keepalive_timed_out(&self) -> bool {
        self.keepalive_timed_out_at(Instant::now())
    }

    /// Deterministic variant of [`Self::keepalive_timed_out`].
    pub fn keepalive_timed_out_at(&self, now: Instant) -> bool {
        self.keepalive_pending_since
            .is_some_and(|sent| now.saturating_duration_since(sent) >= KEEPALIVE_TIMEOUT)
    }

    /// Whether a KeepAlive response is still outstanding.
    pub fn keepalive_pending(&self) -> bool {
        self.keepalive_pending_since.is_some()
    }

    /// Shutdown the write side of the socket.
    pub async fn shutdown(&mut self) -> std::io::Result<()> {
        self.stream.shutdown().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn loopback_connection() -> Connection {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
        drop(client.unwrap());
        Connection::new(7, accepted.unwrap().0)
    }

    #[test]
    fn keepalive_interval_and_timeout_constants() {
        assert_eq!(KEEPALIVE_INTERVAL, Duration::from_secs(2));
        assert_eq!(KEEPALIVE_TIMEOUT, Duration::from_secs(30));
    }

    #[tokio::test]
    async fn keepalive_waits_for_response_and_times_out() {
        let mut conn = loopback_connection().await;
        let start = conn.last_keepalive_time;
        assert!(!conn.keepalive_pending());
        assert!(conn.tick_keepalive_at(start).is_none());

        let due = start + KEEPALIVE_INTERVAL;
        assert_eq!(conn.tick_keepalive_at(due), Some(1));
        assert!(conn.keepalive_pending());
        assert!(conn.tick_keepalive_at(due + Duration::from_secs(10)).is_none());

        assert!(!conn.handle_keepalive_response(99));
        assert!(conn.keepalive_pending());

        assert!(conn.handle_keepalive_response(1));
        assert!(!conn.keepalive_pending());
        assert!(!conn.keepalive_timed_out_at(due + KEEPALIVE_TIMEOUT));

        assert_eq!(conn.tick_keepalive_at(due + KEEPALIVE_INTERVAL), Some(2));
        assert!(!conn.keepalive_timed_out_at(due + Duration::from_secs(31)));
        assert!(conn.keepalive_timed_out_at(due + KEEPALIVE_INTERVAL + KEEPALIVE_TIMEOUT));
    }

    #[tokio::test]
    async fn connection_new_defaults() {
        let conn = loopback_connection().await;
        assert_eq!(conn.id, 7);
        assert!(!conn.chunk_sent);
        assert!(!conn.encryption_enabled());
        assert_eq!(conn.last_keepalive_id, 0);
    }
}
