//! Proxy listener: wraps the TCP listener for the embedded proxy layer.
//!
//! Accepts client connections. Protocol detection on the Handshake packet
//! happens in the tick loop via [`crate::proxy::Proxy::detect_protocol_version`]
//! when the first frame arrives.

use crate::connection::Connection;
use std::net::SocketAddr;
use tracing::debug;

/// Wraps a `tokio::net::TcpListener` and adds protocol detection on the
/// Handshake packet.
pub struct ProxyListener {
    inner: tokio::net::TcpListener,
}

impl ProxyListener {
    /// Bind to the given socket address.
    pub async fn bind(addr: SocketAddr) -> std::io::Result<Self> {
        let inner = tokio::net::TcpListener::bind(addr).await?;
        Ok(Self { inner })
    }

    /// Accept a new connection.
    ///
    /// The connection ID is left at 0; the caller (server main loop) assigns
    /// the real ID before inserting it into the connection map.
    pub async fn accept(&self) -> std::io::Result<(Connection, SocketAddr)> {
        let (stream, peer_addr) = self.inner.accept().await?;
        let connection = Connection::new(0, stream);
        debug!(peer = %peer_addr, "proxy accepted connection");
        Ok((connection, peer_addr))
    }

    /// The local socket address this listener is bound to.
    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.inner.local_addr()
    }
}

impl std::fmt::Debug for ProxyListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxyListener").finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn proxy_listener_binds() {
        let addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let listener = ProxyListener::bind(addr).await.unwrap();
        let local = listener.local_addr().unwrap();
        assert!(local.port() > 0);
        drop(listener);
    }
}
