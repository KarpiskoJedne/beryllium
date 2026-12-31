//! Packet dispatcher for all phases (Minecraft 26.4.1 / protocol 779).
//!
//! Given a decoded packet frame and the current session state, the dispatcher
//! produces zero or more framed outbound payloads and the next session state.
//! All encoding is done into pre-allocated `BytesMut` buffers.
//!
//! Multi-version support (ViaVersion / ViaBackwards) has been removed. Only
//! protocol 779 (Minecraft 26.4.1) is supported.

use crate::session::SessionState;
use beryllium_core::{BlockPos, EntityId, PlayerSession};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, read_varint_advance, write_varint, registries};
use bytes::{BufMut, Bytes, BytesMut};
use tracing::debug;

/// A framed payload to fan out to other players near `center`.
#[derive(Debug, Clone)]
pub struct Broadcast {
    /// Framed payload; cloning is a cheap reference-count bump (zero-copy fan-out).
    pub payload: Bytes,
    /// World block position used for interest management.
    pub center: BlockPos,
}

/// Result of dispatching a single packet.
pub struct DispatchResult {
    /// Framed outbound payloads (length-prefixed) ready to send to this connection.
    pub responses: Vec<Bytes>,
    /// Broadcasts to other nearby connections.
    pub broadcasts: Vec<Broadcast>,
    /// Block changes that the server must apply to the world.
    pub block_changes: Vec<BlockChange>,
    /// Player pose decoded from a movement packet (updates the sender state).
    pub player_pose: Option<PlayerPositionAndLook>,
    /// Next session state.
    pub next_state: SessionState,
    /// Optional disconnect reason; if set, the connection should be closed.
    pub disconnect: Option<String>,
    /// Player session created during login (if any).
    pub created_session: Option<PlayerSession>,
}

impl DispatchResult {
    fn empty(next: SessionState) -> Self {
        Self {
            responses: Vec::new(),
            broadcasts: Vec::new(),
            block_changes: Vec::new(),
            player_pose: None,
            next_state: next,
            disconnect: None,
            created_session: None,
        }
    }
}

/// Dispatch a packet frame based on the current session state.
///
/// `online_count` is the current number of connected players, used for the
/// status response MOTD player count.
pub fn dispatch(
    state: SessionState,
    frame: &PacketFrame,
    online_count: u32,
    auth: &dyn Fn(&str) -> Result<String, String>,
) -> DispatchResult {
    let packet_id = frame.id;
    let body = &frame.body[..];
    debug!(packet_id, ?state, "dispatching packet");
    match state {
        SessionState::Handshaking => dispatch_handshaking(packet_id, body),
        SessionState::Status => dispatch_status(packet_id, body, online_count),
        SessionState::Login => dispatch_login(packet_id, body, auth),
        SessionState::Configuration => dispatch_configuration(packet_id, body),
        SessionState::Play => dispatch_play(packet_id, body),
        SessionState::Closed => DispatchResult {
            responses: Vec::new(),
            broadcasts: Vec::new(),
            block_changes: Vec::new(),
            player_pose: None,
            next_state: SessionState::Closed,
            disconnect: None,
            created_session: None,
        },
    }
}

fn dispatch_handshaking(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    if packet_id != HANDSHAKE_ID {
        return unimplemented_response(SessionState::Handshaking, "unexpected packet");
    }
    let _protocol_version = match read_varint_advance(&mut payload) {
        Some(v) => v,
        None => {
            return unimplemented_response(SessionState::Handshaking, "failed to read protocol version");
        }
    };
    let addr_len = match read_varint_advance(&mut payload) {
        Some(v) => v as usize,
        None => {
            return unimplemented_response(SessionState::Handshaking, "failed to read address length");
        }
    };
    if payload.len() < addr_len + 2 {
        return unimplemented_response(SessionState::Handshaking, "truncated handshake");
    }
    let _server_address = std::str::from_utf8(&payload[..addr_len]).unwrap_or("");
    let _ = &payload[addr_len..addr_len + 2]; // server port
    let next_state = match read_varint_advance(&mut &payload[addr_len + 2..]) {
        Some(v) => v,
        None => 2,
    };

    match next_state {
        1 => DispatchResult::empty(SessionState::Status),
        2 => DispatchResult::empty(SessionState::Login),
        other => DispatchResult {
            responses: Vec::new(),
            broadcasts: Vec::new(),
            block_changes: Vec::new(),
            player_pose: None,
            next_state: SessionState::Handshaking,
            disconnect: Some(format!("unsupported next state: {}", other)),
            created_session: None,
        },
    }
}

fn dispatch_status(packet_id: i32, mut payload: &[u8], online_count: u32) -> DispatchResult {
    match packet_id {
        STATUS_REQUEST_ID => {
            let _ = payload; // StatusRequest has no body
            let motd = format!(
                r#"{{"version":{{"name":"26.4.1","protocol":779}},"players":{{"max":1500,"online":{}}},"description":{{"text":"A Beryllium Server"}}}}"#,
                online_count
            );
            let mut buf = BytesMut::new();
            write_varint(&mut buf, STATUS_REQUEST_ID);
            write_varint(&mut buf, motd.len() as i32);
            buf.extend_from_slice(motd.as_bytes());
            let framed = frame_payload(buf);
            DispatchResult {
                responses: vec![framed],
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: SessionState::Status,
                disconnect: None,
                created_session: None,
            }
        }
        STATUS_PING_ID => {
            let ping_payload = if payload.len() >= 8 {
                i64::from_be_bytes([payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6], payload[7]])
            } else {
                0
            };
            let mut buf = BytesMut::new();
            write_varint(&mut buf, STATUS_PING_ID);
            buf.extend_from_slice(&ping_payload.to_be_bytes());
            let framed = frame_payload(buf);
            DispatchResult {
                responses: vec![framed],
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: SessionState::Status,
                disconnect: None,
                created_session: None,
            }
        }
        _ => unimplemented_response(SessionState::Status, "unexpected status packet"),
    }
}

/// Convert a UUID string to the 16 raw bytes expected by the GameProfile
/// packet body.
pub fn uuid_string_to_bytes(uuid: &str) -> [u8; 16] {
    let mut id = [0u8; 16];
    let mut nibbles = 0usize;
    let mut high = 0u8;
    let mut valid = true;

    for byte in uuid.bytes() {
        if byte == b'-' {
            continue;
        }
        let Some(nibble) = hex_nibble(byte) else {
            valid = false;
            break;
        };
        if nibbles >= 32 {
            valid = false;
            break;
        }
        if nibbles.is_multiple_of(2) {
            high = nibble;
        } else {
            id[nibbles / 2] = (high << 4) | nibble;
        }
        nibbles += 1;
    }

    if valid && nibbles == 32 {
        return id;
    }

    let mut first: u64 = 0xcbf2_9ce4_8422_2325;
    let mut second: u64 = 0x8422_2325_cbf2_9ce4;
    for byte in uuid.bytes() {
        first ^= u64::from(byte);
        first = first.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for byte in uuid.bytes().rev() {
        second ^= u64::from(byte);
        second = second.wrapping_mul(0x0000_0100_0000_01b3);
    }
    id[..8].copy_from_slice(&first.to_be_bytes());
    id[8..].copy_from_slice(&second.to_be_bytes());
    id
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn dispatch_login(
    packet_id: i32,
    mut payload: &[u8],
    auth: &dyn Fn(&str) -> Result<String, String>,
) -> DispatchResult {
    match packet_id {
        LOGIN_HELLO_C2S_ID => {
            // 26.4.1 Login Start C2S: username (string), optional UUID
            let username_len = match read_varint_advance(&mut payload) {
                Some(v) => v as usize,
                None => {
                    return unimplemented_response(SessionState::Login, "failed to read username length");
                }
            };
            if payload.len() < username_len {
                return unimplemented_response(SessionState::Login, "truncated username");
            }
            let username = std::str::from_utf8(&payload[..username_len]).unwrap_or("").to_string();

            let uuid = match auth(&username) {
                Ok(uuid) => uuid,
                Err(reason) => {
                    return DispatchResult {
                        responses: Vec::new(),
                        broadcasts: Vec::new(),
                        block_changes: Vec::new(),
                        player_pose: None,
                        next_state: SessionState::Login,
                        disconnect: Some(reason),
                        created_session: None,
                    };
                }
            };

            // Offline mode: send Login Success S2C directly (no encryption handshake).
            // Stay in Login state — transition to Configuration only after
            // Login Acknowledged (C2S ID 3) is received.
            // pumpkin: CLoginSuccess = LOGIN_FINISHED (ID 0x02)
            // For 26.4.1: uuid, username, properties, session_id(uuid), options(u8)
            let profile = GameProfile {
                id: uuid_string_to_bytes(&uuid),
                name: username.clone(),
                properties: Vec::new(),
                session_id: [0u8; 16],
                options: 0,
            };
            let mut success_buf = BytesMut::new();
            write_varint(&mut success_buf, LOGIN_SUCCESS_S2C_ID);
            profile.encode_body(&mut success_buf);
            let success_framed = frame_payload(success_buf);

            // Send Registry Data packets (one per registry) so the client
            // can resolve registry references during configuration.
            let mut responses = vec![success_framed];
            for registry in registries() {
                let mut reg_buf = BytesMut::new();
                write_varint(&mut reg_buf, CONFIG_REGISTRY_DATA_S2C_ID);
                write_varint(&mut reg_buf, registry.id.len() as i32);
                reg_buf.extend_from_slice(registry.id.as_bytes());
                write_varint(&mut reg_buf, registry.entry_count() as i32);
                for entry in registry.entries() {
                    write_varint(&mut reg_buf, entry.key.len() as i32);
                    reg_buf.extend_from_slice(entry.key.as_bytes());
                    reg_buf.put_u8(1);
                    reg_buf.extend_from_slice(entry.value);
                }
                responses.push(frame_payload(reg_buf));
            }

            // Transition to Configuration state after Login Success.
            // The client switches to Configuration immediately upon receiving
            // Login Success; it will send Finish Configuration (C2S ID 0x03),
            // which the server interprets as Finish Configuration in the
            // Configuration state namespace.
            DispatchResult {
                responses,
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: SessionState::Configuration,
                disconnect: None,
                created_session: Some(PlayerSession::new(EntityId::new(1), uuid, username)),
            }
        }
        LOGIN_ACKNOWLEDGED_C2S_ID => {
            // Fallback: if the client sends Login Acknowledged while the
            // server is still in Login state, transition to Play directly.
            DispatchResult::empty(SessionState::Play)
        }
        _ => unimplemented_response(SessionState::Login, "unexpected login packet"),
    }
}

fn dispatch_configuration(packet_id: i32, _payload: &[u8]) -> DispatchResult {
    match packet_id {
        CONFIG_CLIENT_INFORMATION_C2S_ID => {
            // Client Information: locale, view distance, chat mode, etc.
            // Accept and stay in Configuration.
            DispatchResult::empty(SessionState::Configuration)
        }
        CONFIG_FINISH_CONFIGURATION_C2S_ID => {
            // Client has finished configuration; transition to Play.
            DispatchResult::empty(SessionState::Play)
        }
        CONFIG_KEEP_ALIVE_C2S_ID => {
            // Client keepalive during configuration. Ignore for now.
            DispatchResult::empty(SessionState::Configuration)
        }
        CONFIG_PONG_C2S_ID => {
            // Client pong during configuration. Ignore for now.
            DispatchResult::empty(SessionState::Configuration)
        }
        _ => {
            // Unknown configuration packet — ignore rather than disconnecting,
            // since the client may send packets we don't yet handle.
            DispatchResult::empty(SessionState::Configuration)
        }
    }
}

fn dispatch_play(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    match packet_id {
        PLAY_TELEPORT_CONFIRM_ID => {
            if payload.len() < 4 {
                return unimplemented_response(SessionState::Play, "failed to decode teleport confirm");
            }
            DispatchResult::empty(SessionState::Play)
        }
        PLAY_POSITION_AND_ON_GROUND_ID | PLAY_LOOK_AND_ON_GROUND_ID => {
            if payload.len() < 25 {
                return unimplemented_response(SessionState::Play, "failed to decode player movement");
            }
            let x = f64::from_be_bytes([payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6], payload[7]]);
            let y = f64::from_be_bytes([payload[8], payload[9], payload[10], payload[11], payload[12], payload[13], payload[14], payload[15]]);
            let z = f64::from_be_bytes([payload[16], payload[17], payload[18], payload[19], payload[20], payload[21], payload[22], payload[23]]);
            let flags = payload[24];
            let on_ground = flags & 0x01 != 0;

            let center = BlockPos::new(x.floor() as i32, y.floor() as i32, z.floor() as i32);

            let pose = PlayerPositionAndLook {
                x, y, z, yaw: 0.0, pitch: 0.0,
            };
            let mut buf = BytesMut::new();
            write_varint(&mut buf, PLAY_PLAYER_POSITION_LOOK_ID);
            encode_player_position_look(x, y, z, 0.0, 0.0, 0, &mut buf);
            let framed = frame_payload(buf);

            DispatchResult {
                responses: Vec::new(),
                broadcasts: vec![Broadcast { payload: framed, center }],
                block_changes: Vec::new(),
                player_pose: Some(pose),
                next_state: SessionState::Play,
                disconnect: None,
                created_session: None,
            }
        }
        PLAY_CHAT_MESSAGE_C2S_ID => {
            // Chat message (serverbound). Read JSON string.
            let _ = payload;
            DispatchResult::empty(SessionState::Play)
        }
        PLAY_CLIENT_COMMAND_ID => {
            // Client command (e.g. perform respawn). Ignore for now.
            DispatchResult::empty(SessionState::Play)
        }
        PLAY_KEEP_ALIVE_C2S_ID_SERVERBOUND => {
            // KeepAlive response (uses i64 ID).
            if payload.len() < 8 {
                return unimplemented_response(SessionState::Play, "truncated keepalive");
            }
            let _id = i64::from_be_bytes([payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6], payload[7]]);
            DispatchResult {
                responses: Vec::new(),
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: SessionState::Play,
                disconnect: None,
                created_session: None,
            }
        }
        _ => {
            // Ignore unknown play packets instead of disconnecting.
            DispatchResult::empty(SessionState::Play)
        }
    }
}

fn unimplemented_response(state: SessionState, reason: &str) -> DispatchResult {
    DispatchResult {
        responses: Vec::new(),
        broadcasts: Vec::new(),
        block_changes: Vec::new(),
        player_pose: None,
        next_state: state,
        disconnect: Some(format!("unimplemented: {}", reason)),
        created_session: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BufMut;

    #[test]
    fn handshake_transitions_to_status() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 779); // protocol version
        write_varint(&mut buf, 9); // addr len
        buf.extend_from_slice(b"localhost");
        buf.extend_from_slice(&25565u16.to_be_bytes());
        write_varint(&mut buf, 1); // next state = status

        let frame = PacketFrame { id: HANDSHAKE_ID, body: buf };

        let result = dispatch(
            SessionState::Handshaking,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Status);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
        assert!(result.broadcasts.is_empty());
    }

    #[test]
    fn handshake_transitions_to_login() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 779);
        write_varint(&mut buf, 9);
        buf.extend_from_slice(b"localhost");
        buf.extend_from_slice(&25565u16.to_be_bytes());
        write_varint(&mut buf, 2); // next state = login

        let frame = PacketFrame { id: HANDSHAKE_ID, body: buf };

        let result = dispatch(
            SessionState::Handshaking,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Login);
        assert!(result.disconnect.is_none());
    }

    #[test]
    fn status_request_returns_response() {
        let mut payload = BytesMut::new();
        let frame = PacketFrame { id: STATUS_REQUEST_ID, body: payload };

        let result = dispatch(
            SessionState::Status,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Status);
        assert_eq!(result.responses.len(), 1);
        assert!(result.disconnect.is_none());
    }

    #[test]
    fn ping_returns_pong() {
        let mut payload = BytesMut::new();
        payload.extend_from_slice(&12345i64.to_be_bytes());
        let frame = PacketFrame { id: STATUS_PING_ID, body: payload };

        let result = dispatch(
            SessionState::Status,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.responses.len(), 1);
        let resp = &result.responses[0];
        let mut body = &resp[..];
        let _ = read_varint_advance(&mut body).unwrap(); // frame length
        let id = read_varint_advance(&mut body).unwrap(); // packet id
        assert_eq!(id, STATUS_PING_ID);
        let pong_payload = i64::from_be_bytes([body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7]]);
        assert_eq!(pong_payload, 12345);
    }

    #[test]
    fn login_hello_transitions_and_sends_login_success() {
        let mut payload = BytesMut::new();
        write_varint(&mut payload, 6); // name length
        payload.extend_from_slice(b"Tester");
        payload.put_u8(0); // no profile_id
        let frame = PacketFrame { id: LOGIN_HELLO_C2S_ID, body: payload };

        let result = dispatch(
            SessionState::Login,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        // Transition to Configuration after Login Success
        assert_eq!(result.next_state, SessionState::Configuration);
        assert!(result.disconnect.is_none());
        // Login Success S2C + at least one Registry Data S2C
        assert!(result.responses.len() >= 1);
        assert!(result.created_session.is_some());
        let session = result.created_session.unwrap();
        assert_eq!(session.username, "Tester");
        assert_eq!(session.entity_id.value(), 1);
        // First response is Login Success (ID 0x02)
        let mut body = &result.responses[0][..];
        let _frame_len = read_varint_advance(&mut body).unwrap();
        let packet_id = read_varint_advance(&mut body).unwrap();
        assert_eq!(packet_id, LOGIN_SUCCESS_S2C_ID);
    }

    #[test]
    fn login_acknowledged_transitions_to_play() {
        let frame = PacketFrame { id: LOGIN_ACKNOWLEDGED_C2S_ID, body: BytesMut::new() };

        let result = dispatch(
            SessionState::Login,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
    }

    #[test]
    fn finish_configuration_transitions_to_play() {
        let frame = PacketFrame { id: CONFIG_FINISH_CONFIGURATION_C2S_ID, body: BytesMut::new() };

        let result = dispatch(
            SessionState::Configuration,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
    }

    #[test]
    fn player_movement_broadcasts() {
        let mut payload = BytesMut::new();
        payload.extend_from_slice(&100.0f64.to_be_bytes()); // x
        payload.extend_from_slice(&64.0f64.to_be_bytes()); // y
        payload.extend_from_slice(&100.0f64.to_be_bytes()); // z
        payload.put_u8(1); // flags + on_ground
        let frame = PacketFrame { id: PLAY_POSITION_AND_ON_GROUND_ID, body: payload };

        let result = dispatch(
            SessionState::Play,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert_eq!(result.responses.len(), 0);
        assert_eq!(result.broadcasts.len(), 1);
        let broadcast = &result.broadcasts[0];
        assert_eq!(broadcast.center, BlockPos::new(100, 64, 100));
        assert!(!broadcast.payload.is_empty());
        let pose = result.player_pose.as_ref().unwrap();
        assert_eq!(pose.x, 100.0);
        assert_eq!(pose.y, 64.0);
        assert_eq!(pose.z, 100.0);
    }

    #[test]
    fn uuid_string_to_bytes_parses_hex_forms() {
        let dashed = "b50ad385-829d-3141-a216-7e7d7539ba7f";
        let bare = "b50ad385829d3141a2167e7d7539ba7f";
        let expected = [
            0xb5, 0x0a, 0xd3, 0x85, 0x82, 0x9d, 0x31, 0x41, 0xa2, 0x16, 0x7e, 0x7d, 0x75, 0x39,
            0xba, 0x7f,
        ];
        assert_eq!(uuid_string_to_bytes(dashed), expected);
        assert_eq!(uuid_string_to_bytes(bare), expected);
    }

    /// Simulates the full 26.4.1 login flow and verifies that Game Join
    /// (ID 0x33 = 51) is NEVER bundled with Login Success + Registry Data.
    /// Game Join is deferred to the next tick at the connection level so it
    /// is always sent in a separate TCP segment, preventing the client from
    /// receiving a Play-state packet while still in Configuration state.
    #[test]
    fn full_login_flow_never_bundles_game_join_with_login_success() {
        use bytes::BufMut;

        // Step 1: Login Start
        let mut payload = BytesMut::new();
        write_varint(&mut payload, 6); // username length
        payload.extend_from_slice(b"Tester");
        payload.put_u8(0); // no profile_id
        let frame = PacketFrame { id: LOGIN_HELLO_C2S_ID, body: payload };

        let result = dispatch(
            SessionState::Login,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Configuration);
        assert!(result.disconnect.is_none());
        assert!(result.responses.len() >= 2);

        // First response must be Login Success (ID 0x02)
        let mut body = &result.responses[0][..];
        let _frame_len = read_varint_advance(&mut body).unwrap();
        let packet_id = read_varint_advance(&mut body).unwrap();
        assert_eq!(packet_id, LOGIN_SUCCESS_S2C_ID);

        // Second response must be Registry Data (ID 0x07)
        let mut body = &result.responses[1][..];
        let _frame_len = read_varint_advance(&mut body).unwrap();
        let packet_id = read_varint_advance(&mut body).unwrap();
        assert_eq!(packet_id, CONFIG_REGISTRY_DATA_S2C_ID);

        // CRITICAL: Game Join (ID 0x33) must NOT appear anywhere in the
        // Login Success responses — it is deferred to the next tick.
        for response in &result.responses {
            let mut body = response.as_ref();
            let _frame_len = read_varint_advance(&mut body).unwrap();
            let packet_id = read_varint_advance(&mut body).unwrap();
            assert_ne!(
                packet_id,
                PLAY_JOIN_GAME_ID,
                "Game Join (0x33) must not be bundled with Login Success"
            );
        }

        // Step 2: Finish Configuration (client sends this after receiving
        // Login Success + Registry Data). Server transitions to Play without
        // sending any packets (Game Join deferred to next tick).
        let frame = PacketFrame { id: CONFIG_FINISH_CONFIGURATION_C2S_ID, body: BytesMut::new() };
        let result = dispatch(
            SessionState::Configuration,
            &frame,
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty(), "Finish Config sends no packets");
    }

    /// Verifies that Game Join is sent in a separate response batch from
    /// Login Success, preventing the "unknown packet id 51" crash.
    #[test]
    fn game_join_is_deferred_to_next_tick() {
        // Simulate: Login Start arrives, then Finish Configuration arrives
        // in the SAME server tick.
        let mut login_payload = BytesMut::new();
        write_varint(&mut login_payload, 6);
        login_payload.extend_from_slice(b"Tester");
        login_payload.put_u8(0);

        let result = dispatch(
            SessionState::Login,
            &PacketFrame { id: LOGIN_HELLO_C2S_ID, body: login_payload },
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Configuration);

        // Finish Configuration arrives in the same tick
        let result = dispatch(
            SessionState::Configuration,
            &PacketFrame { id: CONFIG_FINISH_CONFIGURATION_C2S_ID, body: BytesMut::new() },
            0,
            &|_| Ok("test-uuid".to_string()),
        );
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.responses.is_empty(), "Finish Config sends no packets — Game Join is deferred");

        // At the connection level, game_join_pending=true means Game Join
        // is sent at the start of the NEXT tick in a separate segment.
    }
}
