//! Server simulation tick: poll connections, dispatch packets, update the
//! world, fan out interest-filtered broadcasts, and flush once per connection.

use crate::world::WorldState;
use beryllium_core::BlockPos;
use beryllium_net::{Connection, ReadStatus, dispatch, session::SessionState};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, varint, write_frame};
use bytes::{Bytes, BytesMut};
use std::collections::HashMap;
use tracing::{debug, info, warn};

/// Spawn block position (standing on top of the stone platform at y=64).
pub const SPAWN_POSITION: BlockPos = BlockPos::new(0, 65, 0);

/// What one chunk of view distance means in blocks.
const BLOCKS_PER_CHUNK: f64 = 16.0;

/// Fallback view distance when a session does not specify one.
const DEFAULT_VIEW_DISTANCE: u8 = 10;

/// A serialized broadcast waiting for interest-based fan-out.
struct PendingBroadcast {
    payload: Bytes,
    center: BlockPos,
    sender_id: u64,
}

/// Returns `true` when `observer` is close enough to `center` under its view
/// distance (in chunks).
pub fn within_interest(center: BlockPos, observer: BlockPos, view_distance: u8) -> bool {
    let radius = f64::from(view_distance.max(1)) * BLOCKS_PER_CHUNK;
    let dx = f64::from(center.x) - f64::from(observer.x);
    let dy = f64::from(center.y) - f64::from(observer.y);
    let dz = f64::from(center.z) - f64::from(observer.z);
    dx * dx + dy * dy + dz * dz <= radius * radius
}

/// Run one simulation tick over all connected players and the world.
///
/// 1. Poll every socket without blocking; decode and dispatch packets.
/// 2. Apply movement / block changes to session and world state.
/// 3. Fan out movement and block updates only to nearby players (shared
///    reference-counted `Bytes`, no per-recipient serialization).
/// 4. Send KeepAlive when due and flush each connection once.
pub async fn run_tick(connections: &mut HashMap<u64, Connection>, world: &mut WorldState) {
    let mut to_close: Vec<u64> = Vec::new();
    let mut pending: Vec<PendingBroadcast> = Vec::new();
    let mut joined: Vec<u64> = Vec::new();

    // ── Pass 1: poll sockets, decode, dispatch ──
    for (id, conn) in connections.iter_mut() {
        match conn.poll_read_and_decode() {
            Ok(ReadStatus::Eof) => {
                debug!(connection_id = *id, "peer closed connection");
                conn.session = SessionState::Closed;
                to_close.push(*id);
                continue;
            }
            Ok(ReadStatus::Data(_) | ReadStatus::WouldBlock) => {}
            Err(e) => {
                warn!(connection_id = *id, %e, "read error");
                conn.session = SessionState::Closed;
                to_close.push(*id);
                continue;
            }
        }

        if conn.inbound.is_empty() {
            continue;
        }

        // Take the Vec (retaining its capacity), process all frames, then put
        // it back so the connection's decode queue does not reallocate.
        let mut packets = std::mem::take(&mut conn.inbound);
        for frame in packets.drain(..) {
            let previous_state = conn.session;
            let result = dispatch(conn.session, &frame);

            // KeepAlive responses are matched on the connection.
            if previous_state == SessionState::Play
                && let Ok(keepalive_id) = decode_keepalive_id(&frame)
            {
                conn.handle_keepalive_response(keepalive_id);
            }

            conn.session = result.next_state;

            if let Some(session) = result.created_session {
                info!(
                    connection_id = *id,
                    uuid = %session.uuid,
                    username = %session.username,
                    "player session created"
                );
                conn.player_session = Some(session);
            }

            if let Some(reason) = result.disconnect {
                warn!(connection_id = *id, %reason, "disconnecting");
                conn.session = SessionState::Closed;
                to_close.push(*id);
                break;
            }

            // Send direct responses first (e.g. Join Game) before Play-entry
            // payloads (MapChunk, spawn position).
            for response in result.responses {
                conn.enqueue_outbound(response);
            }

            // Transition to Play: send the spawn chunk + spawn position.
            if previous_state != SessionState::Play
                && conn.session == SessionState::Play
                && !conn.chunk_sent
            {
                enter_play(conn, world);
                joined.push(*id);
            }

            // Movement updates the sender's tracked position and pose.
            if let Some(pose) = result.player_pose {
                let pos = pose_to_block_pos(&pose);
                conn.position = Some(pos);
                conn.last_pose = Some(pose);
                if let Some(session) = conn.player_session.as_mut() {
                    session.position = pos;
                }
            }

            // Apply block changes in place; only broadcast ones that were
            // accepted by the world.
            let mut all_applied = true;
            for change in &result.block_changes {
                if !world.apply_block_change(change) {
                    all_applied = false;
                    debug!(
                        connection_id = *id,
                        x = change.x,
                        y = change.y,
                        z = change.z,
                        "ignored out-of-range block change"
                    );
                }
            }
            if all_applied {
                for broadcast in result.broadcasts {
                    pending.push(PendingBroadcast {
                        payload: broadcast.payload,
                        center: broadcast.center,
                        sender_id: *id,
                    });
                }
            }
        }

        packets.clear();
        conn.inbound = packets;
    }

    // ── Pass 1.5: sync new joiners with nearby players ──
    for &joined_id in &joined {
        let Some(joined_conn) = connections.get(&joined_id) else {
            continue;
        };
        if joined_conn.session != SessionState::Play {
            continue;
        }
        let Some(join_pose) = joined_conn.last_pose.clone() else {
            continue;
        };
        let observer_view = joined_conn
            .player_session
            .as_ref()
            .map(|s| s.view_distance)
            .unwrap_or(DEFAULT_VIEW_DISTANCE);

        // Existing nearby players see the newcomer.
        pending.push(PendingBroadcast {
            payload: encode_player_pose(&join_pose),
            center: SPAWN_POSITION,
            sender_id: joined_id,
        });

        // The newcomer sees nearby existing players immediately. Other new
        // joiners in this tick are reached via their own join broadcasts.
        let mut snapshot = Vec::new();
        for (other_id, other) in connections.iter() {
            if *other_id == joined_id
                || joined.contains(other_id)
                || other.session != SessionState::Play
            {
                continue;
            }
            let Some(other_pos) = other.position else {
                continue;
            };
            let Some(other_pose) = other.last_pose.as_ref() else {
                continue;
            };
            if within_interest(other_pos, SPAWN_POSITION, observer_view) {
                snapshot.push(encode_player_pose(other_pose));
            }
        }
        if let Some(conn) = connections.get_mut(&joined_id) {
            for frame in snapshot {
                conn.enqueue_outbound(frame);
            }
        }
    }

    // ── Pass 2: interest-based fan-out ──
    for broadcast in &pending {
        for (id, conn) in connections.iter_mut() {
            if *id == broadcast.sender_id || conn.session != SessionState::Play {
                continue;
            }
            let Some(observer_pos) = conn.position else {
                continue;
            };
            let view_distance = conn
                .player_session
                .as_ref()
                .map(|s| s.view_distance)
                .unwrap_or(DEFAULT_VIEW_DISTANCE);
            if within_interest(broadcast.center, observer_pos, view_distance) {
                // Cloning `Bytes` only bumps a reference count: zero-copy fan-out.
                conn.enqueue_outbound(broadcast.payload.clone());
            }
        }
    }

    // ── Pass 3: KeepAlive + one flush per connection ──
    for (id, conn) in connections.iter_mut() {
        if conn.session == SessionState::Closed {
            continue;
        }
        if conn.session == SessionState::Play
            && let Some(keepalive_id) = conn.tick_keepalive()
        {
            conn.enqueue_outbound(encode_keepalive(keepalive_id));
            debug!(connection_id = *id, keepalive_id, "sent keepalive");
        }

        if let Err(e) = conn.flush_outbound().await {
            warn!(connection_id = *id, %e, "flush error");
            conn.session = SessionState::Closed;
            to_close.push(*id);
        }
    }

    // ── Pass 4: drop closed connections ──
    for id in to_close {
        connections.remove(&id);
    }
}

/// Put a connection into Play: send chunk + spawn position and initialize its
/// tracked pose at the spawn point.
fn enter_play(conn: &mut Connection, world: &WorldState) {
    conn.chunk_sent = true;
    conn.enqueue_outbound(frame_payload(world.encode_map_chunk_payload()));
    conn.enqueue_outbound(encode_spawn_position(SPAWN_POSITION));

    let spawn_pose = PlayerPositionAndLook {
        x: f64::from(SPAWN_POSITION.x),
        y: f64::from(SPAWN_POSITION.y),
        z: f64::from(SPAWN_POSITION.z),
        yaw: 0.0,
        pitch: 0.0,
    };
    conn.position = Some(SPAWN_POSITION);
    conn.last_pose = Some(spawn_pose);
    if let Some(session) = conn.player_session.as_mut() {
        session.position = SPAWN_POSITION;
    }
    info!(connection_id = conn.id, "sent map chunk and spawn position");
}

fn pose_to_block_pos(pose: &PlayerPositionAndLook) -> BlockPos {
    BlockPos::new(
        pose.x.floor() as i32,
        pose.y.floor() as i32,
        pose.z.floor() as i32,
    )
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
fn frame_payload(payload: BytesMut) -> Bytes {
    let mut framed = BytesMut::with_capacity(payload.len() + 5);
    write_frame(&mut framed, &payload);
    framed.freeze()
}

fn encode_spawn_position(pos: BlockPos) -> Bytes {
    let spawn = PlayerSpawnPosition {
        x: i64::from(pos.x),
        y: i64::from(pos.y),
        z: i64::from(pos.z),
    };
    let mut buf = BytesMut::with_capacity(32);
    varint::write_varint(&mut buf, PLAY_SPAWN_POSITION_ID);
    spawn.encode(&mut buf);
    frame_payload(buf)
}

fn encode_player_pose(pose: &PlayerPositionAndLook) -> Bytes {
    let mut buf = BytesMut::with_capacity(48);
    varint::write_varint(&mut buf, PLAY_PLAYER_POSITION_LOOK_ID);
    pose.encode(&mut buf);
    frame_payload(buf)
}

fn encode_keepalive(id: i32) -> Bytes {
    let keepalive = KeepAlive { id };
    let mut buf = BytesMut::with_capacity(16);
    varint::write_varint(&mut buf, PLAY_KEEPALIVE_ID);
    keepalive.encode(&mut buf);
    frame_payload(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interest_respects_view_distance() {
        let origin = BlockPos::new(0, 64, 0);
        // View distance 2 chunks = 32 blocks.
        assert!(within_interest(BlockPos::new(30, 64, 0), origin, 2));
        assert!(!within_interest(BlockPos::new(33, 64, 0), origin, 2));
    }

    #[test]
    fn interest_uses_3d_distance() {
        let origin = BlockPos::new(0, 0, 0);
        assert!(within_interest(BlockPos::new(3, 4, 0), origin, 1));
        assert!(within_interest(BlockPos::new(16, 0, 0), origin, 1));
        assert!(!within_interest(BlockPos::new(17, 0, 0), origin, 1));
    }

    #[test]
    fn floor_pose_drops_fractional_coordinates() {
        let pose = PlayerPositionAndLook {
            x: -0.25,
            y: 64.99,
            z: 12.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        assert_eq!(pose_to_block_pos(&pose), BlockPos::new(-1, 64, 12));
    }
}
