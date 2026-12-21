//! Beryllium Minecraft server entry point.
//!
//! Phase 2: binds a TCP listener, accepts player connections, decodes
//! VarInt-framed packets, dispatches Handshake/Status/Login/Configuration,
//! and runs the tick loop that flushes outbound payloads once per connection
//! per tick. Implements offline-mode login (Login Start → Login Success,
//! Finish Configuration → Join Game).

use beryllium_core::tick::{MS_PER_TICK, TickRate};
use beryllium_net::{Connection, TcpListener, dispatch};
use beryllium_server::ServerConfig;
use std::collections::HashMap;
use std::time::Instant;
use tokio::time::{Duration, MissedTickBehavior, interval};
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

    let mut connections: HashMap<u64, Connection> = HashMap::new();
    let mut id_counter = ConnectionIdCounter::default();
    let mut accept_interval = interval(Duration::from_millis(10));
    accept_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut tick_interval = interval(Duration::from_millis(MS_PER_TICK));
    tick_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    info!("Beryllium server initialized (Phase 2).");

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
                        info!(connection_id = id, player_count = connections.len(), "player connected");
                    }
                    Err(e) => {
                        warn!(%e, "accept error");
                    }
                }
            }
            // Main simulation tick: read/dispatch/flush once per connection.
            _ = tick_interval.tick() => {
                let now = Instant::now();
                run_tick(&mut connections).await;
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

/// Run a single simulation tick over all connected players.
async fn run_tick(connections: &mut HashMap<u64, Connection>) {
    // Collect ids of connections to close after the tick.
    let mut to_close: Vec<u64> = Vec::new();

    for (id, conn) in connections.iter_mut() {
        // 1. Read bytes and decode frames.
        match conn.read_and_decode().await {
            Ok(0) => {
                // Peer closed the connection.
                debug!(connection_id = id, "peer closed connection");
                to_close.push(*id);
                continue;
            }
            Err(e) => {
                warn!(connection_id = id, %e, "read error");
                to_close.push(*id);
                continue;
            }
            Ok(_n) => {}
        }

        // 2. Dispatch each decoded packet and enqueue responses.
        let packets = std::mem::take(&mut conn.inbound);
        for frame in packets {
            let result = dispatch(conn.session, &frame);
            conn.session = result.next_state;

            // Apply any newly created player session (from login success).
            if let Some(session) = result.created_session {
                conn.player_session = Some(session);
            }

            if let Some(reason) = result.disconnect {
                warn!(connection_id = id, %reason, "disconnecting");
                to_close.push(*id);
                break;
            }

            for response in result.responses {
                conn.enqueue_outbound(response);
            }
        }

        // 3. Flush pending outbound payloads once this tick.
        if let Err(e) = conn.flush_outbound().await {
            warn!(connection_id = id, %e, "flush error");
            to_close.push(*id);
        }
    }

    // 4. Drop closed connections.
    for id in to_close {
        connections.remove(&id);
    }
}
