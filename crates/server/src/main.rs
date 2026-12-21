//! Beryllium Minecraft server entry point.
//!
//! Phase 3: binds a TCP listener, accepts player connections, decodes
//! VarInt-framed packets, dispatches Handshake/Status/Login/Configuration/Play,
//! and runs the tick loop that flushes outbound payloads once per connection
//! per tick. Implements offline-mode login, sends a static flat stone chunk
//! (MapChunk) on Play entry, and sends KeepAlive pings to keep connections alive.

use beryllium_core::tick::{MS_PER_TICK, TickRate};
use beryllium_net::{Connection, TcpListener, dispatch, session::SessionState};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, varint, write_frame};
use beryllium_server::ServerConfig;
use beryllium_world::Chunk;
use bytes::BytesMut;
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

/// The static spawn chunk (flat stone platform at chunk 0,0).
static SPAWN_CHUNK: std::sync::OnceLock<Chunk> = std::sync::OnceLock::new();

fn spawn_chunk() -> &'static Chunk {
    SPAWN_CHUNK.get_or_init(|| {
        let mut chunk = Chunk::new(0, 0);
        // Fill the top layer (y=64) with stone (block state id 1 = stone)
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 64, z, 1);
            }
        }
        chunk
    })
}

/// Encode a MapChunk payload from the static spawn chunk.
fn encode_map_chunk() -> BytesMut {
    let _chunk = spawn_chunk();
    let palette = vec![0, 1]; // 0 = air, 1 = stone
    MapChunk::encode(0, 0, &palette)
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

    info!("Beryllium server initialized (Phase 3).");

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

    // Encode MapChunk once per tick (shared payload).
    let map_chunk_payload = encode_map_chunk();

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
        let previous_state = conn.session;
        let packets = std::mem::take(&mut conn.inbound);
        for frame in packets {
            let result = dispatch(conn.session, &frame);

            // Handle KeepAlive response from client.
            if previous_state == SessionState::Play {
                // Try to decode as KeepAlive response
                if let Ok(keepalive_id) = decode_keepalive_id(&frame) {
                    conn.handle_keepalive_response(keepalive_id);
                }
            }

            conn.session = result.next_state;

            // Apply any newly created player session (from login success).
            if let Some(session) = result.created_session {
                info!(
                    connection_id = id,
                    uuid = %session.uuid,
                    username = %session.username,
                    "player session created"
                );
                conn.player_session = Some(session);
            }

            // When transitioning to Play, send MapChunk + spawn position.
            if previous_state != SessionState::Play
                && conn.session == SessionState::Play
                && !conn.chunk_sent
            {
                conn.chunk_sent = true;
                conn.enqueue_outbound(map_chunk_payload.clone());

                // Send Player Spawn Position
                let spawn_pos = PlayerSpawnPosition { x: 0, y: 65, z: 0 };
                let mut spawn_buf = BytesMut::new();
                spawn_buf.reserve(32);
                varint::write_varint(&mut spawn_buf, PLAY_SPAWN_POSITION_ID);
                spawn_pos.encode(&mut spawn_buf);
                let framed_spawn = frame_payload(spawn_buf);
                conn.enqueue_outbound(framed_spawn);

                info!(connection_id = id, "sent map chunk and spawn position");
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

        // 3. Send KeepAlive if due.
        if conn.session == SessionState::Play
            && let Some(keepalive_id) = conn.tick_keepalive()
        {
            let keepalive = KeepAlive { id: keepalive_id };
            let mut ka_buf = BytesMut::new();
            ka_buf.reserve(16);
            varint::write_varint(&mut ka_buf, PLAY_KEEPALIVE_ID);
            keepalive.encode(&mut ka_buf);
            let framed_ka = frame_payload(ka_buf);
            conn.enqueue_outbound(framed_ka);
            debug!(connection_id = id, keepalive_id, "sent keepalive");
        }

        // 4. Flush pending outbound payloads once this tick.
        if let Err(e) = conn.flush_outbound().await {
            warn!(connection_id = id, %e, "flush error");
            to_close.push(*id);
        }
    }

    // 5. Drop closed connections.
    for id in to_close {
        connections.remove(&id);
    }
}

/// Try to decode a KeepAlive response from a frame (Play state, packet id 0x00).
fn decode_keepalive_id(frame: &PacketFrame) -> Result<i32, ()> {
    let mut payload = &frame.payload[..];
    let packet_id = varint::read_varint_advance(&mut payload).ok_or(())?;
    if packet_id != PLAY_KEEPALIVE_ID {
        return Err(());
    }
    if payload.len() < 8 {
        return Err(());
    }
    let id = i64::from_be_bytes([
        payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6],
        payload[7],
    ]) as i32;
    Ok(id)
}

/// Wrap a payload in a length-prefixed VarInt frame.
fn frame_payload(payload: BytesMut) -> BytesMut {
    let mut framed = BytesMut::new();
    write_frame(&mut framed, &payload);
    framed
}
