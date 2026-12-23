//! Beryllium Minecraft server entry point.
//!
//! Phase 5: network I/O runs on the async loop, while each world region is
//! owned by its own simulation thread. Gameplay messages cross into regions
//! through bounded lock-free queues and broadcasts return through region
//! outboxes. Every connection is flushed at most once per tick.

use beryllium_core::tick::{MS_PER_TICK, TickRate};
use beryllium_net::{Connection, TcpListener};
use beryllium_server::{RegionCluster, RegionConfig, SPAWN_REGION, ServerConfig, run_sharded_tick};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::time::{MissedTickBehavior, interval};
use tracing::{debug, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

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

    let config = ServerConfig::default();
    let tick_rate = TickRate::default();

    info!(
        "Beryllium server starting — bind {}:{}, max_players {}, view_distance {}, tick {} tps",
        config.bind_address,
        config.port,
        config.max_players,
        config.view_distance,
        tick_rate.ticks_per_second
    );

    let addr = format!("{}:{}", config.bind_address, config.port);
    let listener = TcpListener::bind(addr.parse::<std::net::SocketAddr>()?).await?;
    info!("listening on {}", config.port);

    let cluster = RegionCluster::spawn([SPAWN_REGION], RegionConfig::default());
    info!(regions = cluster.len(), "region simulation threads started");

    let mut connections: HashMap<u64, Connection> = HashMap::new();
    let mut id_counter = ConnectionIdCounter::default();

    let mut tick_interval = interval(Duration::from_millis(MS_PER_TICK));
    tick_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    info!("Beryllium server initialized (Phase 5).");

    loop {
        tokio::select! {
            // Accept connections concurrently with the network tick. `accept`
            // is cancellation-safe, so the tick branch still runs while no
            // clients are connecting.
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, peer_addr)) => {
                        if let Err(e) = stream.set_nodelay(true) {
                            warn!(%e, "failed to set nodelay");
                        }
                        let id = id_counter.next();
                        debug!(connection_id = id, peer = %peer_addr, "accepted connection");
                        let conn = Connection::new(id, stream);
                        connections.insert(id, conn);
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
                run_sharded_tick(&mut connections, &cluster).await;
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
    cluster.shutdown();
    info!("server stopped.");
    Ok(())
}
