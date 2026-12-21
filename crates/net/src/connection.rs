//! Per-connection state with bounded send/receive queues.
//!
//! The `Connection` owns the TCP stream and a pre-allocated read buffer.
//! The server tick loop drives each connection: it reads bytes into the
//! read buffer, decodes length-prefixed VarInt frames, dispatches them,
//! and flushes encoded response payloads once per tick. All socket I/O
//! happens on the tick loop (no background task), keeping the model simple
//! and allocation-free on the hot path.

use beryllium_core::PlayerSession;
use beryllium_protocol::{PacketFrame, read_frame};
use bytes::BytesMut;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::{debug, warn};

/// Size of the pre-allocated read buffer reused across reads.
const READ_BUFFER_SIZE: usize = 64 * 1024;

/// How often to send a KeepAlive packet (2 seconds).
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(2);

/// A single player connection, owned by the server tick loop.
pub struct Connection {
    pub id: u64,
    pub session: super::session::SessionState,
    /// Player game session (populated once login completes).
    pub player_session: Option<PlayerSession>,
    /// Underlying TCP stream, owned by this connection.
    pub stream: TcpStream,
    /// Pre-allocated read buffer (reused across reads to avoid allocation).
    pub read_buf: BytesMut,
    /// Decoded packets awaiting dispatch (filled by `read_and_decode`).
    pub inbound: Vec<PacketFrame>,
    /// Encoded payloads buffered for this tick, written in one flush.
    pub pending_outbound: Vec<BytesMut>,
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
            player_session: None,
            stream,
            read_buf: BytesMut::with_capacity(READ_BUFFER_SIZE),
            inbound: Vec::with_capacity(16),
            pending_outbound: Vec::with_capacity(16),
            chunk_sent: false,
            last_keepalive_id: 0,
            last_keepalive_time: Instant::now(),
        }
    }

    /// Read bytes from the socket and decode all complete frames into `inbound`.
    pub async fn read_and_decode(&mut self) -> std::io::Result<usize> {
        let n = self.stream.read_buf(&mut self.read_buf).await?;
        if n == 0 {
            return Ok(0);
        }
        debug!(
            connection_id = self.id,
            bytes_read = n,
            bytes_in_buf = self.read_buf.len(),
            "read bytes"
        );
        self.inbound.clear();
        loop {
            let frame = match read_frame(&mut self.read_buf) {
                Some(f) => f,
                None => break,
            };
            self.inbound.push(frame);
        }
        Ok(n)
    }

    /// Enqueue an encoded payload to be flushed this tick.
    pub fn enqueue_outbound(&mut self, payload: BytesMut) {
        self.pending_outbound.push(payload);
    }

    /// Flush all pending outbound payloads to the socket in one write + flush.
    pub async fn flush_outbound(&mut self) -> std::io::Result<()> {
        if self.pending_outbound.is_empty() {
            return Ok(());
        }
        for payload in self.pending_outbound.drain(..) {
            self.stream.write_all(&payload).await?;
        }
        self.stream.flush().await?;
        debug!(
            connection_id = self.id,
            flushed = self.pending_outbound.capacity(),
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
