//! HTTP /status endpoint for observability.

use axum::{Router, routing::get};
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{info, warn};

/// JSON response body for the /status endpoint.
#[derive(Debug, Clone, serde::Serialize)]
pub struct StatusResponse {
    pub tps: f64,
    pub max_p99_ms: f64,
    pub total_ram_mb: f64,
    pub total_alloc_bytes: u64,
    pub total_evictions: u64,
    pub total_mob_rejections: u64,
    pub total_active_entities: usize,
    pub total_loaded_chunks: usize,
    pub region_count: usize,
}

/// Axum handler for GET /status.
async fn status_handler(
    axum::extract::State(cluster): axum::extract::State<Arc<ClusterMetrics>>,
) -> axum::Json<StatusResponse> {
    let metrics = cluster.snapshot();
    axum::Json(StatusResponse::from(&metrics))
}

/// Snapshot of cluster metrics for the /status endpoint.
#[derive(Debug, Clone, Default)]
pub struct ClusterMetrics {
    pub region_count: usize,
    pub avg_tps: f64,
    pub max_p99_ms: f64,
    pub total_ram_bytes: u64,
    pub total_alloc_bytes: u64,
    pub total_evictions: u64,
    pub total_mob_rejections: u64,
    pub total_active_entities: usize,
    pub total_loaded_chunks: usize,
}

impl ClusterMetrics {
    pub fn snapshot(&self) -> Self {
        self.clone()
    }
}

impl From<&ClusterMetrics> for StatusResponse {
    fn from(m: &ClusterMetrics) -> Self {
        Self {
            tps: m.avg_tps,
            max_p99_ms: m.max_p99_ms,
            total_ram_mb: m.total_ram_bytes as f64 / (1024.0 * 1024.0),
            total_alloc_bytes: m.total_alloc_bytes,
            total_evictions: m.total_evictions,
            total_mob_rejections: m.total_mob_rejections,
            total_active_entities: m.total_active_entities,
            total_loaded_chunks: m.total_loaded_chunks,
            region_count: m.region_count,
        }
    }
}

/// Build the axum router with the /status route.
pub fn router(cluster: Arc<ClusterMetrics>) -> Router {
    Router::new()
        .route("/status", get(status_handler))
        .with_state(cluster)
}

/// Start the /status HTTP server on the given address.
pub async fn serve_status(cluster: Arc<ClusterMetrics>, addr: std::net::SocketAddr) {
    let app = router(cluster);
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            warn!(%e, "failed to bind status endpoint");
            return;
        }
    };
    info!(%addr, "status HTTP server listening");
    if let Err(e) = axum::serve(listener, app).await {
        warn!(%e, "status HTTP server error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_response_from_metrics() {
        let metrics = ClusterMetrics {
            region_count: 1,
            avg_tps: 19.5,
            max_p99_ms: 50.0,
            total_ram_bytes: 1024 * 1024 * 512,
            total_alloc_bytes: 100000,
            total_evictions: 5,
            total_mob_rejections: 0,
            total_active_entities: 42,
            total_loaded_chunks: 8,
        };
        let status = StatusResponse::from(&metrics);
        assert!((status.tps - 19.5).abs() < 0.001);
        assert!((status.max_p99_ms - 50.0).abs() < 0.001);
        assert!((status.total_ram_mb - 512.0).abs() < 0.001);
        assert_eq!(status.total_loaded_chunks, 8);
        assert_eq!(status.total_active_entities, 42);
    }
}
