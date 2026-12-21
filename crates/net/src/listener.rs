//! Tokio TCP listener wrapper (placeholder; full bind in Phase 1).

use tokio::net::TcpListener as TokioListener;

/// Async TCP listener for incoming player connections.
pub struct TcpListener {
    inner: TokioListener,
}

impl TcpListener {
    pub async fn bind(addr: std::net::SocketAddr) -> std::io::Result<Self> {
        let inner = TokioListener::bind(addr).await?;
        Ok(Self { inner })
    }

    pub async fn accept(&self) -> std::io::Result<(tokio::net::TcpStream, std::net::SocketAddr)> {
        self.inner.accept().await
    }
}
