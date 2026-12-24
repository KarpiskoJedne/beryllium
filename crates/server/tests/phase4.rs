//! Phase 4 integration tests: multi-player movement sync, interest-based
//! filtering, block changes, and login-to-Play framing.

use beryllium_core::{BlockPos, EntityId, PlayerSession};
use beryllium_net::{Connection, SessionState};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, read_frame, varint};
use beryllium_server::{SPAWN_POSITION, WorldState, run_tick};
use bytes::{BufMut, BytesMut};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

struct TestClient {
    stream: TcpStream,
    buf: BytesMut,
}

impl TestClient {
    fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            buf: BytesMut::new(),
        }
    }

    async fn next_frame(&mut self, duration: Duration) -> Option<PacketFrame> {
        let deadline = Instant::now() + duration;
        loop {
            if let Some(frame) = read_frame(&mut self.buf) {
                return Some(frame);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let mut tmp = [0u8; 2048];
            match timeout(remaining, self.stream.read(&mut tmp)).await {
                Ok(Ok(0)) => return None,
                Ok(Ok(n)) => self.buf.extend_from_slice(&tmp[..n]),
                Ok(Err(_)) | Err(_) => return None,
            }
        }
    }

    async fn expect_no_frame(&mut self, duration: Duration) {
        assert!(
            read_frame(&mut self.buf).is_none(),
            "unexpected buffered packet"
        );
        let mut tmp = [0u8; 64];
        let result = timeout(duration, self.stream.read(&mut tmp)).await;
        assert!(result.is_err(), "expected no packet, got {result:?}");
    }
}

async fn tcp_pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (server, _) = accepted.unwrap();
    (client.unwrap(), server)
}

fn pose_at(pos: BlockPos) -> PlayerPositionAndLook {
    PlayerPositionAndLook {
        x: f64::from(pos.x),
        y: f64::from(pos.y),
        z: f64::from(pos.z),
        yaw: 0.0,
        pitch: 0.0,
    }
}

fn play_connection(id: u64, stream: TcpStream, pos: BlockPos, view_distance: u8) -> Connection {
    let mut conn = Connection::new(id, stream);
    conn.session = SessionState::Play;
    conn.chunk_sent = true;
    let mut session = PlayerSession::new(
        EntityId::new(id),
        format!("uuid-{id}"),
        format!("player{id}"),
    );
    session.position = pos;
    session.view_distance = view_distance;
    conn.player_session = Some(session);
    conn.position = Some(pos);
    conn.last_pose = Some(pose_at(pos));
    conn
}

fn movement_frame(x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, PLAY_PLAYER_POSITION_ID);
    payload.extend_from_slice(&x.to_be_bytes());
    payload.extend_from_slice(&y.to_be_bytes());
    payload.extend_from_slice(&z.to_be_bytes());
    payload.extend_from_slice(&yaw.to_be_bytes());
    payload.extend_from_slice(&pitch.to_be_bytes());
    payload.put_u8(1);
    PacketFrame::new(payload)
}

fn block_change_frame(x: i32, y: i32, z: i32, block_id: i32) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, PLAY_BLOCK_ACTION_ID);
    payload.extend_from_slice(&x.to_be_bytes());
    payload.extend_from_slice(&y.to_be_bytes());
    payload.extend_from_slice(&z.to_be_bytes());
    varint::write_varint(&mut payload, block_id);
    PacketFrame::new(payload)
}

fn handshake_frame(next_state: i32) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, HANDSHAKE_ID);
    Handshake {
        protocol_version: 763,
        server_address: "localhost".to_string(),
        server_port: 25565,
        next_state,
    }
    .encode(&mut payload);
    PacketFrame::new(payload)
}

fn login_start_frame(name: &str) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, LOGIN_START_ID);
    LoginStart {
        name: name.to_string(),
    }
    .encode(&mut payload);
    PacketFrame::new(payload)
}

fn finish_config_frame() -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, CONFIGURATION_FINISH_ID);
    FinishConfiguration.encode(&mut payload);
    PacketFrame::new(payload)
}

fn status_request_frame() -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, STATUS_REQUEST_ID);
    PacketFrame::new(payload)
}

fn ping_frame(value: i64) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, STATUS_PING_ID);
    payload.extend_from_slice(&value.to_be_bytes());
    PacketFrame::new(payload)
}

fn packet_id(frame: &PacketFrame) -> i32 {
    let mut payload = &frame.payload[..];
    varint::read_varint_advance(&mut payload).expect("packet id")
}

#[tokio::test]
async fn status_handshake_ping_pong_works() {
    let mut world = WorldState::new();
    let (client_stream, server_stream) = tcp_pair().await;
    let mut client = TestClient::new(client_stream);

    let mut conn = Connection::new(1, server_stream);
    conn.inbound.push(handshake_frame(1));
    conn.inbound.push(status_request_frame());
    conn.inbound.push(ping_frame(0x0102_0304_0506_0708));

    let mut connections = HashMap::new();
    connections.insert(1, conn);

    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;

    assert_eq!(connections[&1].session, SessionState::Status);

    let status_response = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("Status Response frame");
    assert_eq!(packet_id(&status_response), STATUS_REQUEST_ID);
    let mut body = &status_response.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let json_len = varint::read_varint_advance(&mut body).unwrap() as usize;
    let json = std::str::from_utf8(&body[..json_len]).unwrap();
    assert!(json.contains("Beryllium"));

    let pong = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("Pong frame");
    assert_eq!(packet_id(&pong), STATUS_PING_ID);
    let mut body = &pong.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let payload = i64::from_be_bytes(body[..8].try_into().unwrap());
    assert_eq!(payload, 0x0102_0304_0506_0708);
}

#[tokio::test]
async fn players_see_movement_and_block_changes_only_when_nearby() {
    let mut world = WorldState::new();

    let (a_client, a_server) = tcp_pair().await;
    let (b_client, b_server) = tcp_pair().await;
    let (c_client, c_server) = tcp_pair().await;

    let mut clients = HashMap::new();
    clients.insert(1, TestClient::new(a_client));
    clients.insert(2, TestClient::new(b_client));
    clients.insert(3, TestClient::new(c_client));

    let mut connections = HashMap::new();
    connections.insert(1, play_connection(1, a_server, BlockPos::new(0, 65, 0), 10));
    connections.insert(
        2,
        play_connection(2, b_server, BlockPos::new(10, 65, 0), 10),
    );
    connections.insert(
        3,
        play_connection(3, c_server, BlockPos::new(500, 65, 0), 10),
    );

    // Player 1 moves to (100, 64, 100): near player 2, far from player 3.
    connections
        .get_mut(&1)
        .unwrap()
        .inbound
        .push(movement_frame(100.0, 64.0, 100.0, 90.0, 15.0));

    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;

    let sender = &connections[&1];
    assert_eq!(sender.position, Some(BlockPos::new(100, 64, 100)));
    assert_eq!(
        sender.player_session.as_ref().unwrap().position,
        BlockPos::new(100, 64, 100)
    );

    let frame = clients
        .get_mut(&2)
        .unwrap()
        .next_frame(Duration::from_secs(1))
        .await
        .expect("near player should receive movement");
    assert_eq!(packet_id(&frame), PLAY_PLAYER_POSITION_LOOK_ID);
    let mut body = &frame.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let pose = PlayerPositionAndLook::decode(&mut body).unwrap();
    assert_eq!(pose.x, 100.0);
    assert_eq!(pose.y, 64.0);
    assert_eq!(pose.z, 100.0);
    assert_eq!(pose.yaw, 90.0);
    assert_eq!(pose.pitch, 15.0);

    // Sender must not receive its own broadcast; far player gets nothing.
    clients
        .get_mut(&1)
        .unwrap()
        .expect_no_frame(Duration::from_millis(50))
        .await;
    clients
        .get_mut(&3)
        .unwrap()
        .expect_no_frame(Duration::from_millis(50))
        .await;

    // Block change at (5, 64, 5): applied in place and broadcast to near player.
    connections
        .get_mut(&1)
        .unwrap()
        .inbound
        .push(block_change_frame(5, 64, 5, 7));

    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;

    assert_eq!(world.block_at(5, 64, 5), Some(7));

    let frame = clients
        .get_mut(&2)
        .unwrap()
        .next_frame(Duration::from_secs(1))
        .await
        .expect("near player should receive block change");
    assert_eq!(packet_id(&frame), PLAY_BLOCK_CHANGE_ID);
    let mut body = &frame.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let change = BlockChange::decode(&mut body).unwrap();
    assert_eq!(
        change,
        BlockChange {
            x: 5,
            y: 64,
            z: 5,
            block_id: 7,
        }
    );

    // A block change must not overwrite the sender's tracked player position.
    assert_eq!(connections[&1].position, Some(BlockPos::new(100, 64, 100)));
    clients
        .get_mut(&1)
        .unwrap()
        .expect_no_frame(Duration::from_millis(50))
        .await;
    clients
        .get_mut(&3)
        .unwrap()
        .expect_no_frame(Duration::from_millis(50))
        .await;
}

#[tokio::test]
async fn login_flow_enters_play_and_sends_framed_chunk() {
    let mut world = WorldState::new();
    let (client_stream, server_stream) = tcp_pair().await;
    let mut client = TestClient::new(client_stream);

    let mut conn = Connection::new(1, server_stream);
    conn.inbound.push(handshake_frame(2));
    conn.inbound.push(login_start_frame("Tester"));
    conn.inbound.push(finish_config_frame());

    let mut connections = HashMap::new();
    connections.insert(1, conn);

    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;

    let conn = &connections[&1];
    assert_eq!(conn.session, SessionState::Play);
    assert!(conn.player_session.is_some());
    assert_eq!(conn.position, Some(SPAWN_POSITION));

    let login_success = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("Login Success frame");
    assert_eq!(packet_id(&login_success), LOGIN_SUCCESS_ID);

    let join_game = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("Join Game frame");
    assert_eq!(packet_id(&join_game), PLAY_JOIN_GAME_ID);

    let map_chunk = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("MapChunk frame");
    assert_eq!(packet_id(&map_chunk), PLAY_MAP_CHUNK_ID);

    let spawn_pos = client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("PlayerSpawnPosition frame");
    assert_eq!(packet_id(&spawn_pos), PLAY_SPAWN_POSITION_ID);

    assert!(client.next_frame(Duration::from_millis(50)).await.is_none());
}

#[tokio::test]
async fn new_joiner_sees_existing_nearby_player_pose() {
    let mut world = WorldState::new();

    let (existing_client, existing_server) = tcp_pair().await;
    let (new_client, new_server) = tcp_pair().await;

    let mut existing = play_connection(2, existing_server, BlockPos::new(10, 65, 0), 10);
    existing.last_pose = Some(PlayerPositionAndLook {
        x: 10.5,
        y: 65.0,
        z: 2.25,
        yaw: 45.0,
        pitch: 5.0,
    });

    let mut new_conn = Connection::new(1, new_server);
    new_conn.inbound.push(handshake_frame(2));
    new_conn.inbound.push(login_start_frame("Newbie"));
    new_conn.inbound.push(finish_config_frame());

    let mut connections = HashMap::new();
    connections.insert(2, existing);
    connections.insert(1, new_conn);

    let mut existing_client = TestClient::new(existing_client);
    let mut new_client = TestClient::new(new_client);

    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;

    // New player receives LoginSuccess, JoinGame, MapChunk, SpawnPosition,
    // then the existing player's pose snapshot.
    for expected in [
        LOGIN_SUCCESS_ID,
        PLAY_JOIN_GAME_ID,
        PLAY_MAP_CHUNK_ID,
        PLAY_SPAWN_POSITION_ID,
        PLAY_PLAYER_POSITION_LOOK_ID,
    ] {
        let frame = new_client
            .next_frame(Duration::from_secs(1))
            .await
            .expect("expected new player frame");
        assert_eq!(packet_id(&frame), expected);
        if expected == PLAY_PLAYER_POSITION_LOOK_ID {
            let mut body = &frame.payload[..];
            let _ = varint::read_varint_advance(&mut body).unwrap();
            let pose = PlayerPositionAndLook::decode(&mut body).unwrap();
            assert_eq!(pose.x, 10.5);
            assert_eq!(pose.y, 65.0);
            assert_eq!(pose.z, 2.25);
        }
    }

    // Existing player receives the new player's spawn pose.
    let frame = existing_client
        .next_frame(Duration::from_secs(1))
        .await
        .expect("existing player should see new joiner");
    assert_eq!(packet_id(&frame), PLAY_PLAYER_POSITION_LOOK_ID);
    let mut body = &frame.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let pose = PlayerPositionAndLook::decode(&mut body).unwrap();
    assert_eq!(pose.x, f64::from(SPAWN_POSITION.x));
    assert_eq!(pose.y, f64::from(SPAWN_POSITION.y));
    assert_eq!(pose.z, f64::from(SPAWN_POSITION.z));
}
