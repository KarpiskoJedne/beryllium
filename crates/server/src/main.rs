//! Beryllium Minecraft server entry point.
//!
//! Phase 4: binds a TCP listener, accepts player connections, polls packets
//! without blocking on the 20 TPS tick loop, dispatches Handshake/Status/
//! Login/Configuration/Play, applies movement and single block changes to the
//! in-memory world, broadcasts them to nearby players, sends KeepAlive pings,
//! and flushes outbound payloads once per connection per tick.

use beryllium_core::tick::{MS_PER_TICK, TickRate};
use beryllium_net::{Connection, TcpListener};
use beryllium_server::{ServerConfig, WorldState, run_tick};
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

    let mut world = WorldState::new();
    let mut connections: HashMap<u64, Connection> = HashMap::new();
    let mut id_counter = ConnectionIdCounter::default();

    let mut accept_interval = interval(Duration::from_millis(10));
    accept_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut tick_interval = interval(Duration::from_millis(MS_PER_TICK));
    tick_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    info!("Beryllium server initialized (Phase 4).");

    loop {
        tokio::select! {
            // Accept new connections (polled every 10 ms).
            _ = accept_interval.tick() => {
                match listener.accept().await {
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
            // Main simulation tick: poll/dispatch/broadcast/flush once per connection.
            _ = tick_interval.tick() => {
                let now = Instant::now();
                run_tick(&mut connections, &mut world).await;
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
    info!("server stopped.");
    Ok(())
}
