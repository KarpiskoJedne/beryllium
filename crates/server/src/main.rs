//! Beryllium Minecraft server entry point.
//!
//! Phase 6: network I/O runs on the async loop, each world region is owned by
//! its own simulation thread, and chunk persistence runs on dedicated storage
//! worker threads. Gameplay messages cross region inboxes/outboxes through
//! bounded lock-free queues; every connection is flushed at most once per tick.

use beryllium_core::CountingAllocator;
use beryllium_core::tick::{MS_PER_TICK, TickRate};
use beryllium_net::Connection;
use beryllium_net::proxy::{Proxy, ProxyListener};
use beryllium_server::auth::{Authenticator, auth_mode_from_env};
use beryllium_server::{
    NetworkTickScratch, RegionCluster, RegionConfig, SPAWN_REGION, ServerConfig,
    run_sharded_tick_with_scratch,
};
use beryllium_storage::{Storage, StorageConfig};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::{MissedTickBehavior, interval};
use tracing::{debug, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Counts allocations for per-region profiler snapshots.
#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

/// Next connection id counter.
#[derive(Default)]
struct ConnectionIdCounter(u64);

impl ConnectionIdCounter {
    fn next(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("beryllium {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let (config, config_warnings) = ServerConfig::from_env_checked();
    for warning in config_warnings {
        warn!(%warning, "invalid server configuration environment variable");
    }
    let tick_rate = TickRate::default();

    // Initialize authenticator based on BERYLLIUM_AUTH_MODE env var.
    let auth_mode = auth_mode_from_env();
    let authenticator = Authenticator::new(auth_mode);
    info!(auth_mode = ?auth_mode, "authentication mode initialized");

    info!(
        "Beryllium server starting — bind {}:{}, max_players {}, view_distance {}, tick {} tps",
        config.bind_address,
        config.port,
        config.max_players,
        config.view_distance,
        tick_rate.ticks_per_second
    );

    let addr = format!("{}:{}", config.bind_address, config.port);
    let proxy_listener = ProxyListener::bind(addr.parse::<std::net::SocketAddr>()?).await?;
    info!("proxy listening on {}", config.port);

    let storage = Storage::open(StorageConfig {
        root: config.world_dir.clone(),
        format: config.storage_format(),
        read_workers: config.storage_read_workers,
        use_io_uring: config.use_io_uring,
        ..StorageConfig::default()
    })?;
    info!(
        world_dir = %config.world_dir.display(),
        compression = ?storage.format().compression,
        io_uring = storage.io_uring_active(),
        "chunk storage initialized"
    );

    let storage_handle = storage.handle();
    let region_config = RegionConfig {
        view_distance_chunks: i32::from(config.view_distance),
        ..RegionConfig::default()
    };
    let cluster = Arc::new(RegionCluster::spawn_with_storage(
        [SPAWN_REGION],
        region_config,
        storage_handle,
    ));
    info!(regions = cluster.len(), "region simulation threads started");

    // Initialize the embedded proxy layer (Phase 25).
    let mut proxy = Proxy::new();
    proxy.mtls_mut().handshake().await?;
    info!("proxy mTLS handshake completed");

    // Start the /status HTTP observability endpoint on port 8080.
    let status_cluster = Arc::clone(&cluster);
    let status_addr: std::net::SocketAddr = "0.0.0.0:8080".parse().unwrap();
    tokio::spawn(async move {
        beryllium_server::status::serve(status_cluster, status_addr).await;
    });
    info!("status HTTP server listening on 8080");

    let mut connections: HashMap<u64, Connection> = HashMap::new();
    let mut id_counter = ConnectionIdCounter::default();
    let mut tick_scratch = NetworkTickScratch::default();

    let mut tick_interval = interval(Duration::from_millis(MS_PER_TICK));
    tick_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    info!("Beryllium server initialized (Phase 7).");

    loop {
        tokio::select! {
            // Accept connections concurrently with the network tick. `accept`
            // is cancellation-safe, so the tick branch still runs while no
            // clients are connecting.
            accepted = proxy_listener.accept() => {
                match accepted {
                    Ok((mut connection, peer_addr)) => {
                        if connections.len() >= config.max_players as usize {
                            warn!(
                                peer = %peer_addr,
                                player_count = connections.len(),
                                max_players = config.max_players,
                                "max players reached; rejecting connection"
                            );
                            drop(connection);
                            continue;
                        }
                        if let Err(e) = connection.stream.set_nodelay(true) {
                            warn!(%e, "failed to set nodelay");
                        }
                        let id = id_counter.next();
                        connection.id = id;
                        debug!(connection_id = id, peer = %peer_addr, "accepted connection");
                        if config.online_mode {
                            match config.encryption_key {
                                Some(key) => connection.enable_encryption(key),
                                None => warn!(
                                    connection_id = id,
                                    "online_mode enabled without encryption_key; connection stays unencrypted"
                                ),
                            }
                        }
                        connections.insert(id, connection);
                        info!(
                            connection_id = id,
                            player_count = connections.len(),
                            "player connected"
                        );
                    }
                    Err(e) => {
                        warn!(%e, "accept error");
                    }
                }
            }
            // Network tick: dispatch, route messages to regions, fan out
            // broadcasts, send KeepAlive, and flush once per connection.
            _ = tick_interval.tick() => {
                let now = Instant::now();
                let auth = |username: &str| -> Result<String, String> {
                    authenticator.authenticate(username).map(|r| r.uuid)
                };
                run_sharded_tick_with_scratch(
                    &mut connections,
                    &cluster,
                    &mut proxy,
                    &mut tick_scratch,
                    &auth,
                )
                .await;
                let elapsed = now.elapsed();
                if elapsed > Duration::from_millis(MS_PER_TICK) {
                    warn!(tick_ms = %elapsed.as_millis(), "tick over budget");
                }
            }
            // Graceful shutdown.
            _ = tokio::signal::ctrl_c() => {
                info!("shutting down...");
                break;
            }
        }
    }

    // Close all connections on shutdown.
    for (id, mut conn) in connections.drain() {
        debug!(connection_id = id, "closing connection");
        let _ = conn.shutdown().await;
    }

    for region in cluster.regions() {
        if let Some(metrics) = cluster.metrics(region) {
            info!(
                target: "beryllium::profile",
                region_x = region.x,
                region_z = region.z,
                tps = metrics.tps(),
                p99_ms = metrics.p99_tick_nanos() as f64 / 1_000_000.0,
                avg_alloc_bytes_tick = metrics.avg_alloc_bytes(),
                ram_bytes = metrics.ram_bytes(),
                loaded_chunks = metrics.loaded_chunks(),
                chunks_evicted = metrics.chunks_evicted(),
                "region profile final"
            );
        }
    }

    // Snapshot loaded chunks, wait for background writers, then stop regions
    // and storage workers.
    if let Err(error) = cluster.flush_storage(Duration::from_secs(10)) {
        warn!(%error, "failed to flush chunk storage during shutdown");
    }
    if let Ok(cluster) = Arc::try_unwrap(cluster) {
        cluster.shutdown();
    }
    match storage.shutdown() {
        Ok(()) => info!("chunk storage stopped"),
        Err(error) => warn!(%error, "chunk storage shutdown reported errors"),
    }
    info!("server stopped.");
    Ok(())
}
