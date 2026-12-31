//! Server simulation tick: poll connections, dispatch packets, update the
//! world, fan out interest-filtered broadcasts, and flush once per connection.
//!
//! Only Minecraft 26.4.1 (protocol 779) is supported. Multi-version support
//! (ViaVersion / ViaBackwards) has been removed.

use crate::region::{RegionCluster, RegionEvent, RegionMessage};
use crate::world::WorldState;
use beryllium_core::{BlockPos, EntityId, Region};
use beryllium_gameplay::inventory::{Container, ContainerManager};
use beryllium_net::ReadStatus;
use beryllium_net::connection::Connection;
use beryllium_net::dispatcher::{dispatch, uuid_string_to_bytes};
use beryllium_net::session::SessionState;
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, read_varint_advance, write_varint};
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
#[derive(Debug)]
struct PendingBroadcast {
    payload: Bytes,
    center: BlockPos,
    sender_id: u64,
}

/// Reusable per-loop scratch buffers for the sharded network tick.
#[derive(Debug, Default)]
pub struct NetworkTickScratch {
    to_close: Vec<u64>,
    pending: Vec<PendingBroadcast>,
    joined: Vec<u64>,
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

/// Encode a `Destroy Entities` packet (listing entity IDs to remove).
pub(crate) fn encode_destroy_entities(entity_ids: &[i32]) -> Bytes {
    let mut buf = BytesMut::new();
    write_varint(&mut buf, PLAY_ENTITIES_DESTROY_ID);
    write_varint(&mut buf, entity_ids.len() as i32);
    for &id in entity_ids {
        write_varint(&mut buf, id);
    }
    frame_payload(buf)
}

/// Run one simulation tick over all connected players and the world.
pub async fn run_tick(
    connections: &mut HashMap<u64, Connection>,
    world: &mut WorldState,
    auth: &dyn Fn(&str) -> Result<String, String>,
) {
    let mut to_close: Vec<u64> = Vec::new();
    let mut pending: Vec<PendingBroadcast> = Vec::new();
    let mut joined: Vec<u64> = Vec::new();
    let mut container_managers: HashMap<u64, ContainerManager> = HashMap::new();

    let online_count = connections.len() as u32;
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

        let mut packets = std::mem::take(&mut conn.inbound);
        for frame in packets.drain(..) {
            let previous_state = conn.session;
            let result = dispatch(conn.session, &frame, online_count, auth);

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

            for response in result.responses {
                conn.enqueue_outbound(response);
            }

            if previous_state != SessionState::Play
                && conn.session == SessionState::Play
                && !conn.chunk_sent
            {
                enter_play(conn, world);

                let mgr = container_managers.entry(*id).or_default();
                let inv = Container::player(mgr.next_id);
                let container_id = mgr.open(inv);

                let open_buf = beryllium_gameplay::inventory::encode_container_open(
                    mgr.get(container_id).unwrap(),
                    "Inventory",
                );
                conn.enqueue_outbound(frame_payload(open_buf));

                let content_buf = beryllium_gameplay::inventory::encode_container_content(
                    container_id,
                    mgr.get(container_id).unwrap(),
                );
                conn.enqueue_outbound(frame_payload(content_buf));

                joined.push(*id);
            }

            if let Some(pose) = result.player_pose {
                let pos = pose_to_block_pos(&pose);
                conn.position = Some(pos);
                conn.last_pose = Some(pose);
                if let Some(session) = conn.player_session.as_mut() {
                    session.position = pos;
                }
            }

            let mut all_applied = true;
            for change in &result.block_changes {
                if !world.apply_block_change(change) {
                    all_applied = false;
                }
            }
            if all_applied {
                for broadcast in result.broadcasts {
                    let center = conn.position.unwrap_or(broadcast.center);
                    pending.push(PendingBroadcast {
                        payload: broadcast.payload,
                        center,
                        sender_id: *id,
                    });
                }
            }
        }

        packets.clear();
        conn.inbound = packets;
    }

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

        pending.push(PendingBroadcast {
            payload: encode_player_pose(&join_pose),
            center: SPAWN_POSITION,
            sender_id: joined_id,
        });

        let mut snapshot = Vec::new();
        for (other_id, other) in connections.iter() {
            if *other_id == joined_id || joined.contains(other_id) || other.session != SessionState::Play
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
                conn.enqueue_outbound(broadcast.payload.clone());
            }
        }
    }

    for (id, conn) in connections.iter_mut() {
        if conn.session == SessionState::Closed {
            continue;
        }
        if conn.session == SessionState::Play {
            if conn.keepalive_timed_out() {
                warn!(connection_id = *id, "keepalive timeout; closing connection");
                conn.session = SessionState::Closed;
                to_close.push(*id);
                continue;
            }
            if let Some(keepalive_id) = conn.tick_keepalive() {
                conn.enqueue_outbound(encode_keepalive(keepalive_id));
                debug!(connection_id = *id, keepalive_id, "sent keepalive");
            }
        }

        if let Err(e) = conn.flush_outbound().await {
            warn!(connection_id = *id, %e, "flush error");
            conn.session = SessionState::Closed;
            to_close.push(*id);
        }
    }

    let mut despawn_ids: Vec<i32> = Vec::new();
    for id in to_close.iter() {
        if let Some(conn) = connections.get(id)
            && let Some(session) = conn.player_session.as_ref()
        {
            despawn_ids.push(session.entity_id.value() as i32);
        }
    }
    if !despawn_ids.is_empty() {
        let destroy_payload = encode_destroy_entities(&despawn_ids);
        for conn in connections.values_mut() {
            if conn.session == SessionState::Play {
                conn.enqueue_outbound(destroy_payload.clone());
            }
        }
    }
    for id in to_close {
        connections.remove(&id);
        container_managers.remove(&id);
    }
}

/// Run one network tick against a region cluster.
pub async fn run_sharded_tick(
    connections: &mut HashMap<u64, Connection>,
    cluster: &RegionCluster,
    auth: &dyn Fn(&str) -> Result<String, String>,
) {
    let mut scratch = NetworkTickScratch::default();
    run_sharded_tick_with_scratch(connections, cluster, &mut scratch, auth).await;
}

/// Sharded network tick using caller-owned scratch buffers.
pub async fn run_sharded_tick_with_scratch(
    connections: &mut HashMap<u64, Connection>,
    cluster: &RegionCluster,
    scratch: &mut NetworkTickScratch,
    auth: &dyn Fn(&str) -> Result<String, String>,
) {
    let NetworkTickScratch {
        to_close,
        pending,
        joined,
    } = scratch;
    to_close.clear();
    pending.clear();
    joined.clear();

    let online_count = connections.len() as u32;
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

        // Send Game Join if it was deferred from the previous tick. This
        // avoids Game Join arriving in the same TCP segment as Login Success
        // + Registry Data, which would cause the client to receive a
        // Play-state packet while still in Configuration state.
        if conn.session == SessionState::Play && conn.game_join_pending {
            conn.game_join_pending = false;
            enter_play_sharded(conn);
            let entity_id = conn
                .player_session
                .as_ref()
                .map(|session| session.entity_id)
                .unwrap_or_else(|| EntityId::new(*id));
            let uuid = conn
                .player_session
                .as_ref()
                .map(|session| uuid_string_to_bytes(&session.uuid))
                .unwrap_or([0u8; 16]);
            let spawn_region = Region::from_block(SPAWN_POSITION);
            let spawn_position = [
                f64::from(SPAWN_POSITION.x),
                f64::from(SPAWN_POSITION.y),
                f64::from(SPAWN_POSITION.z),
            ];
            if cluster
                .send(
                    spawn_region,
                    RegionMessage::PlayerEntered {
                        entity_id,
                        position: spawn_position,
                        uuid,
                    },
                )
                .is_err()
            {
                debug!(
                    connection_id = *id,
                    "spawn region unavailable or inbox full"
                );
            }
            joined.push(*id);
        }

        if conn.inbound.is_empty() {
            continue;
        }

        let mut packets = std::mem::take(&mut conn.inbound);
        for frame in packets.drain(..) {
            let previous_state = conn.session;
            let result = dispatch(conn.session, &frame, online_count, auth);

            conn.session = result.next_state;

            if let Some(mut session) = result.created_session {
                session.entity_id = EntityId::new(*id);
                info!(
                    connection_id = *id,
                    entity_id = session.entity_id.value(),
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

            for response in result.responses {
                conn.enqueue_outbound(response);
            }

            if previous_state != SessionState::Play
                && conn.session == SessionState::Play
                && !conn.chunk_sent
            {
                // Defer Game Join to the start of the next tick so it is sent
                // in a separate TCP segment from Login Success + Registry Data.
                conn.chunk_sent = true;
                conn.game_join_pending = true;
            }

            if let Some(pose) = result.player_pose {
                let position = pose_to_block_pos(&pose);
                let moved_position = [pose.x, pose.y, pose.z];
                let old_region = conn.position.map(Region::from_block);
                let new_region = Region::from_block(position);
                conn.position = Some(position);
                conn.last_pose = Some(pose);
                if let Some(session) = conn.player_session.as_mut() {
                    session.position = position;
                }
                let entity_id = conn
                    .player_session
                    .as_ref()
                    .map(|session| session.entity_id)
                    .unwrap_or_else(|| EntityId::new(*id));

                match old_region {
                    Some(old) if old != new_region => {
                        let uuid = conn
                            .player_session
                            .as_ref()
                            .map(|session| uuid_string_to_bytes(&session.uuid))
                            .unwrap_or([0u8; 16]);
                        let _ = cluster.send(old, RegionMessage::PlayerLeft { entity_id });
                        let _ = cluster.send(
                            new_region,
                            RegionMessage::PlayerEntered {
                                entity_id,
                                position: moved_position,
                                uuid,
                            },
                        );
                    }
                    None => {
                        let uuid = conn
                            .player_session
                            .as_ref()
                            .map(|session| uuid_string_to_bytes(&session.uuid))
                            .unwrap_or([0u8; 16]);
                        let _ = cluster.send(
                            new_region,
                            RegionMessage::PlayerEntered {
                                entity_id,
                                position: moved_position,
                                uuid,
                            },
                        );
                    }
                    _ => {
                        let _ = cluster.send(
                            new_region,
                            RegionMessage::PlayerMoved {
                                entity_id,
                                position: moved_position,
                            },
                        );
                    }
                }
            }

            if result.block_changes.is_empty() {
                for broadcast in result.broadcasts {
                    let center = conn.position.unwrap_or(broadcast.center);
                    pending.push(PendingBroadcast {
                        payload: broadcast.payload,
                        center,
                        sender_id: *id,
                    });
                }
            } else {
                let mut broadcasts = result.broadcasts.into_iter();
                for change in result.block_changes {
                    let Some(broadcast) = broadcasts.next() else {
                        continue;
                    };
                    let center = BlockPos::new(change.x, change.y, change.z);
                    let region = Region::from_block(center);
                    if cluster
                        .send(
                            region,
                            RegionMessage::BlockChange {
                                change,
                                broadcast: broadcast.payload,
                                source_id: *id,
                            },
                        )
                        .is_err()
                    {
                        debug!(
                            connection_id = *id,
                            %region,
                            "region unavailable or inbox full; block change dropped"
                        );
                    }
                }
            }
        }

        packets.clear();
        conn.inbound = packets;
    }

    for region in cluster.regions() {
        while let Some(event) = cluster.try_recv_event(region) {
            match event {
                RegionEvent::Broadcast { payload, center, source_id } => {
                    pending.push(PendingBroadcast {
                        payload,
                        center,
                        sender_id: source_id,
                    });
                }
                RegionEvent::EntitySpawned {
                    entity_id,
                    uuid,
                    position,
                } => {
                    let center = BlockPos::new(position[0] as i32, position[1] as i32, position[2] as i32);
                    let mut spawn_buf = BytesMut::new();
                    encode_entity_spawn(
                        entity_id.value() as i32,
                        &uuid,
                        position[0],
                        position[1],
                        position[2],
                        &mut spawn_buf,
                    );
                    let payload = frame_payload(spawn_buf);
                    pending.push(PendingBroadcast {
                        payload,
                        center,
                        sender_id: entity_id.value(),
                    });
                }
                _ => {}
            }
        }
    }

    for &joined_id in joined.iter() {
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

        pending.push(PendingBroadcast {
            payload: encode_player_pose(&join_pose),
            center: SPAWN_POSITION,
            sender_id: joined_id,
        });

        let mut snapshot = Vec::new();
        for (other_id, other) in connections.iter() {
            if *other_id == joined_id || joined.contains(other_id) || other.session != SessionState::Play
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

    for broadcast in pending.iter() {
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
                conn.enqueue_outbound(broadcast.payload.clone());
            }
        }
    }

    for (id, conn) in connections.iter_mut() {
        if conn.session == SessionState::Closed {
            continue;
        }
        if conn.session == SessionState::Play {
            if conn.keepalive_timed_out() {
                warn!(connection_id = *id, "keepalive timeout; closing connection");
                conn.session = SessionState::Closed;
                to_close.push(*id);
                continue;
            }
            if let Some(keepalive_id) = conn.tick_keepalive() {
                conn.enqueue_outbound(encode_keepalive(keepalive_id));
                debug!(connection_id = *id, keepalive_id, "sent keepalive");
            }
        }

        if let Err(e) = conn.flush_outbound().await {
            warn!(connection_id = *id, %e, "flush error");
            conn.session = SessionState::Closed;
            to_close.push(*id);
        }
    }

    for &id in to_close.iter() {
        if let Some(conn) = connections.remove(&id)
            && let Some(position) = conn.position
        {
            let entity_id = conn
                .player_session
                .as_ref()
                .map(|session| session.entity_id)
                .unwrap_or_else(|| EntityId::new(id));
            let region = Region::from_block(position);
            let _ = cluster.send(region, RegionMessage::PlayerLeft { entity_id });
        }
    }
}

/// Put a connection into Play: send chunk + spawn position and initialize its
/// tracked pose at the spawn point.
fn enter_play(conn: &mut Connection, world: &WorldState) {
    conn.chunk_sent = true;
    conn.enqueue_outbound(world.encode_map_chunk_payload());

    let spawn_pose = PlayerPositionAndLook {
        x: f64::from(SPAWN_POSITION.x),
        y: f64::from(SPAWN_POSITION.y),
        z: f64::from(SPAWN_POSITION.z),
        yaw: 0.0,
        pitch: 0.0,
    };
    conn.enqueue_outbound(encode_player_pose(&spawn_pose));
    conn.position = Some(SPAWN_POSITION);
    conn.last_pose = Some(spawn_pose);
    if let Some(session) = conn.player_session.as_mut() {
        session.position = SPAWN_POSITION;
    }
    info!(connection_id = conn.id, "sent map chunk, spawn position, and player pose");
}

/// Sharded variant of `enter_play`: sends Game Join + Chunk Data + spawn pose.
fn enter_play_sharded(conn: &mut Connection) {
    conn.chunk_sent = true;

    let entity_id = conn
        .player_session
        .as_ref()
        .map(|session| session.entity_id.value() as i32)
        .unwrap_or(1);

    // Game Join
    let mut join_buf = BytesMut::new();
    encode_game_join(entity_id, &mut join_buf);
    conn.enqueue_outbound(frame_payload(join_buf));

    // Chunk Data (spawn chunk)
    let mut chunk_buf = BytesMut::new();
    encode_chunk_data(0, 0, &mut chunk_buf);
    conn.enqueue_outbound(frame_payload(chunk_buf));

    // Player Position Look (spawn pose)
    let spawn_pose = PlayerPositionAndLook {
        x: f64::from(SPAWN_POSITION.x),
        y: f64::from(SPAWN_POSITION.y),
        z: f64::from(SPAWN_POSITION.z),
        yaw: 0.0,
        pitch: 0.0,
    };
    conn.enqueue_outbound(encode_player_pose(&spawn_pose));

    conn.position = Some(SPAWN_POSITION);
    conn.last_pose = Some(spawn_pose);
    if let Some(session) = conn.player_session.as_mut() {
        session.position = SPAWN_POSITION;
    }
    info!(connection_id = conn.id, "sent game join, chunk data, and spawn pose");
}

fn encode_player_pose(pose: &PlayerPositionAndLook) -> Bytes {
    let mut buf = BytesMut::new();
    write_varint(&mut buf, PLAY_PLAYER_POSITION_LOOK_ID);
    encode_player_position_look(pose.x, pose.y, pose.z, pose.yaw, pose.pitch, 0, &mut buf);
    frame_payload(buf)
}

fn encode_keepalive(id: u64) -> Bytes {
    let mut buf = BytesMut::new();
    encode_keepalive_s2c(id, &mut buf);
    frame_payload(buf)
}

fn pose_to_block_pos(pose: &PlayerPositionAndLook) -> BlockPos {
    BlockPos::new(
        pose.x.floor() as i32,
        pose.y.floor() as i32,
        pose.z.floor() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interest_respects_view_distance() {
        let origin = BlockPos::new(0, 64, 0);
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
