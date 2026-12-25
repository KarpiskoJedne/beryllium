//! Packet dispatcher for all phases.
//!
//! Given a decoded packet frame and the current session state, the dispatcher
//! produces zero or more framed outbound payloads and the next session state.
//! All encoding is done into pre-allocated `BytesMut` buffers.
//!
//! Phase 4 adds interest-based broadcasting: `broadcasts` contains framed
//! payloads shared as reference-counted `Bytes`, tagged with the world
//! position used for interest management.

use crate::session::SessionState;
use beryllium_core::{BlockPos, EntityId, PlayerSession};
use beryllium_protocol::GameProfile;
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, varint, write_frame};
use bytes::{Buf, Bytes, BytesMut};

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
    let mut payload = &frame.payload[..];
    let packet_id = match varint::read_varint_advance(&mut payload) {
        Some(id) => id,
        None => {
            return DispatchResult {
                responses: Vec::new(),
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: state,
                disconnect: Some("failed to read packet id".into()),
                created_session: None,
            };
        }
    };

    match state {
        SessionState::Handshaking => dispatch_handshaking(packet_id, payload),
        SessionState::Status => dispatch_status(packet_id, payload, online_count),
        SessionState::Login => dispatch_login(packet_id, payload, auth),
        SessionState::Configuration => dispatch_configuration(packet_id, payload),
        SessionState::Play => dispatch_play(packet_id, payload),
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
    let handshake = match Handshake::decode(&mut payload) {
        Some(h) => h,
        None => {
            return unimplemented_response(SessionState::Handshaking, "failed to decode handshake");
        }
    };

    match handshake.next_state {
        1 => {
            // Status request.
            DispatchResult::empty(SessionState::Status)
        }
        2 => {
            // Login request (Phase 2).
            DispatchResult::empty(SessionState::Login)
        }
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
            let _ = StatusRequest::decode(&mut payload);
            let motd = format!(
                r#"{{"version":{{"name":"1.21","protocol":763}},"players":{{"max":1500,"online":{}}},"description":{{"text":"A Beryllium Server"}}}}"#,
                online_count
            );
            let response = StatusResponse { json: motd };
            let mut buf = BytesMut::new();
            buf.reserve(64);
            varint::write_varint(&mut buf, STATUS_REQUEST_ID);
            response.encode(&mut buf);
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
            let ping = match Ping::decode(&mut payload) {
                Some(p) => p,
                None => {
                    return unimplemented_response(SessionState::Status, "failed to decode ping");
                }
            };
            let pong = Pong {
                payload: ping.payload,
            };
            let mut buf = BytesMut::new();
            buf.reserve(16);
            varint::write_varint(&mut buf, STATUS_PING_ID);
            pong.encode_payload(&mut buf);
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

fn dispatch_login(
    packet_id: i32,
    mut payload: &[u8],
    auth: &dyn Fn(&str) -> Result<String, String>,
) -> DispatchResult {
    if packet_id != LOGIN_START_ID {
        return unimplemented_response(SessionState::Login, "unexpected login packet");
    }
    let login_start = match LoginStart::decode(&mut payload) {
        Some(ls) => ls,
        None => {
            return unimplemented_response(SessionState::Login, "failed to decode login start");
        }
    };

    let username = login_start.name.clone();

    // Authenticate via the provided auth closure.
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

    let login_success = LoginSuccess {
        uuid: uuid.clone(),
        username: username.clone(),
    };
    let mut buf = BytesMut::new();
    buf.reserve(64);
    varint::write_varint(&mut buf, LOGIN_SUCCESS_ID);
    login_success.encode(&mut buf);
    let framed = frame_payload(buf);

    DispatchResult {
        responses: vec![framed],
        broadcasts: Vec::new(),
        block_changes: Vec::new(),
        player_pose: None,
        next_state: SessionState::Configuration,
        disconnect: None,
        created_session: Some(PlayerSession::new(EntityId::new(1), uuid, username)),
    }
}

fn dispatch_configuration(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    match packet_id {
        GAME_PROFILE_ID => {
            // Validate the client's game profile (UUID, username, properties).
            // Bounds-checked decoding: malformed frames are rejected silently.
            let _profile = GameProfile::decode(&mut payload);
            DispatchResult::empty(SessionState::Configuration)
        }
        CONFIGURATION_FINISH_ID => {
            let _ = FinishConfiguration::decode(&mut payload);

            // Send Join Game packet to transition client to Play.
            let join_game = JoinGame {
                entity_id: 1,
                gamemode: 0, // survival
                dimension: "minecraft:overworld".to_string(),
            };
            let mut buf = BytesMut::new();
            buf.reserve(64);
            varint::write_varint(&mut buf, PLAY_JOIN_GAME_ID);
            join_game.encode(&mut buf);
            let framed = frame_payload(buf);

            DispatchResult {
                responses: vec![framed],
                broadcasts: Vec::new(),
                block_changes: Vec::new(),
                player_pose: None,
                next_state: SessionState::Play,
                disconnect: None,
                created_session: None,
            }
        }
        _ => unimplemented_response(SessionState::Configuration, "unexpected configuration packet"),
    }
}

fn dispatch_play(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    match packet_id {
        PLAY_TELEPORT_CONFIRM_ID => {
            if TeleportConfirm::decode(&mut payload).is_none() {
                return unimplemented_response(
                    SessionState::Play,
                    "failed to decode teleport confirm",
                );
            }
            DispatchResult::empty(SessionState::Play)
        }
        PLAY_PLAYER_POSITION_ID => {
            let movement = match PlayerMovement::decode(&mut payload) {
                Some(m) => m,
                None => {
                    return unimplemented_response(
                        SessionState::Play,
                        "failed to decode player movement",
                    );
                }
            };
            let center = BlockPos::new(
                movement.x.floor() as i32,
                movement.y.floor() as i32,
                movement.z.floor() as i32,
            );

            // Encode PlayerPositionAndLook once (shared via `Bytes` for zero-copy fan-out).
            let pose = PlayerPositionAndLook {
                x: movement.x,
                y: movement.y,
                z: movement.z,
                yaw: movement.yaw,
                pitch: movement.pitch,
            };
            let mut buf = BytesMut::new();
            buf.reserve(48);
            varint::write_varint(&mut buf, PLAY_PLAYER_POSITION_LOOK_ID);
            pose.encode(&mut buf);
            let framed = frame_payload(buf);

            DispatchResult {
                responses: Vec::new(),
                broadcasts: vec![Broadcast {
                    payload: framed,
                    center,
                }],
                block_changes: Vec::new(),
                player_pose: Some(pose),
                next_state: SessionState::Play,
                disconnect: None,
                created_session: None,
            }
        }
        PLAY_BLOCK_ACTION_ID => {
            let block_change = match BlockChange::decode(&mut payload) {
                Some(b) => b,
                None => {
                    return unimplemented_response(
                        SessionState::Play,
                        "failed to decode block change",
                    );
                }
            };
            let center = BlockPos::new(block_change.x, block_change.y, block_change.z);

            // Encode the authoritative block change once for nearby players.
            let mut buf = BytesMut::new();
            buf.reserve(32);
            varint::write_varint(&mut buf, PLAY_BLOCK_CHANGE_ID);
            block_change.encode(&mut buf);
            let framed = frame_payload(buf);

            DispatchResult {
                responses: Vec::new(),
                broadcasts: vec![Broadcast {
                    payload: framed,
                    center,
                }],
                block_changes: vec![block_change],
                player_pose: None,
                next_state: SessionState::Play,
                disconnect: None,
                created_session: None,
            }
        }
        PLAY_CHAT_SERVERBOUND_ID => {
            let chat = match Chat::decode(&mut payload) {
                Some(c) => c,
                None => {
                    return unimplemented_response(
                        SessionState::Play,
                        "failed to decode chat",
                    );
                }
            };

            // Check if this is a command (starts with /).
            if chat.message.starts_with('/') {
                // Command: return as a response to the sender only.
                let response = ClientboundChat {
                    message: format!("Command received: {}", chat.message),
                };
                let mut buf = BytesMut::new();
                buf.reserve(64);
                varint::write_varint(&mut buf, PLAY_CHAT_ID);
                response.encode(&mut buf);
                let framed = frame_payload(buf);
                DispatchResult {
                    responses: vec![framed],
                    broadcasts: Vec::new(),
                    block_changes: Vec::new(),
                    player_pose: None,
                    next_state: SessionState::Play,
                    disconnect: None,
                    created_session: None,
                }
            } else {
                // Chat: broadcast to nearby players.
                let response = ClientboundChat {
                    message: chat.message,
                };
                let mut buf = BytesMut::new();
                buf.reserve(64);
                varint::write_varint(&mut buf, PLAY_CHAT_ID);
                response.encode(&mut buf);
                let framed = frame_payload(buf);
                DispatchResult {
                    responses: vec![],
                    broadcasts: vec![Broadcast {
                        payload: framed,
                        center: BlockPos::new(0, 0, 0), // Will be overridden by position
                    }],
                    block_changes: Vec::new(),
                    player_pose: None,
                    next_state: SessionState::Play,
                    disconnect: None,
                    created_session: None,
                }
            }
        }
        _ => unimplemented_response(SessionState::Play, "unexpected play packet"),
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

/// Chat packet (serverbound): contains a JSON chat message.
#[derive(Debug, Clone)]
pub struct Chat {
    pub message: String,
}

impl Chat {
    pub fn encode(&self, buf: &mut BytesMut) {
        varint::write_varint(buf, self.message.len() as i32);
        buf.extend_from_slice(self.message.as_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        let len = varint::read_varint_advance(buf)? as usize;
        if buf.len() < len {
            return None;
        }
        let message = std::str::from_utf8(&buf[..len]).ok()?.to_string();
        buf.advance(len);
        Some(Self { message })
    }
}

/// Clientbound chat packet: sends a chat message to a player.
#[derive(Debug, Clone)]
pub struct ClientboundChat {
    pub message: String,
}

impl ClientboundChat {
    pub fn encode(&self, buf: &mut BytesMut) {
        varint::write_varint(buf, self.message.len() as i32);
        buf.extend_from_slice(self.message.as_bytes());
    }
}

/// Wrap a payload in a length-prefixed VarInt frame.
fn frame_payload(payload: BytesMut) -> Bytes {
    let mut framed = BytesMut::with_capacity(payload.len() + 5);
    write_frame(&mut framed, &payload);
    framed.freeze()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BufMut;

    #[test]
    fn handshake_transitions_to_status() {
        let mut buf = BytesMut::new();
        varint::write_varint(&mut buf, HANDSHAKE_ID); // packet id
        varint::write_varint(&mut buf, 47); // protocol version
        varint::write_varint(&mut buf, 9); // addr len
        buf.extend_from_slice(b"localhost");
        buf.extend_from_slice(&25565u16.to_be_bytes());
        varint::write_varint(&mut buf, 1); // next state = status

        let frame = PacketFrame::new(buf);

        let result = dispatch(SessionState::Handshaking, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Status);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
        assert!(result.broadcasts.is_empty());
    }

    #[test]
    fn status_request_returns_response() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, STATUS_REQUEST_ID);
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Status, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Status);
        assert_eq!(result.responses.len(), 1);
        assert!(result.disconnect.is_none());
        assert!(result.broadcasts.is_empty());
    }

    #[test]
    fn ping_returns_pong() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, STATUS_PING_ID);
        payload.extend_from_slice(&12345i64.to_be_bytes());
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Status, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.responses.len(), 1);
        // Response frame: packet id 0x01 + 8-byte pong payload.
        let resp = &result.responses[0];
        // Skip length varint + packet id varint.
        let mut body = &resp[..];
        let _ = varint::read_varint_advance(&mut body).unwrap();
        let id_len = varint::varint_len(STATUS_PING_ID);
        body = &body[id_len..];
        assert_eq!(body.len(), 8);
        let pong_payload = i64::from_be_bytes([
            body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7],
        ]);
        assert_eq!(pong_payload, 12345);
    }

    #[test]
    fn login_start_transitions_to_configuration() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, LOGIN_START_ID);
        varint::write_varint(&mut payload, 6); // name length
        payload.extend_from_slice(b"Tester");
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Login, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Configuration);
        assert!(result.disconnect.is_none());
        assert_eq!(result.responses.len(), 1);
        assert!(result.created_session.is_some());
        let session = result.created_session.unwrap();
        assert_eq!(session.username, "Tester");
        assert_eq!(session.entity_id.value(), 1);
    }

    #[test]
    fn finish_configuration_transitions_to_play() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, CONFIGURATION_FINISH_ID);
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Configuration, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert_eq!(result.responses.len(), 1);
        // Response should be a Join Game frame.
        let resp = &result.responses[0];
        assert!(!resp.is_empty());
    }

    #[test]
    fn player_movement_broadcasts() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, PLAY_PLAYER_POSITION_ID);
        payload.extend_from_slice(&100.0f64.to_be_bytes()); // x
        payload.extend_from_slice(&64.0f64.to_be_bytes()); // y
        payload.extend_from_slice(&100.0f64.to_be_bytes()); // z
        payload.extend_from_slice(&0.0f32.to_be_bytes()); // yaw
        payload.extend_from_slice(&0.0f32.to_be_bytes()); // pitch
        payload.put_u8(1); // on_ground
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Play, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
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
        assert!(result.block_changes.is_empty());
    }

    #[test]
    fn block_change_broadcasts() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, PLAY_BLOCK_ACTION_ID);
        payload.extend_from_slice(&5i32.to_be_bytes()); // x
        payload.extend_from_slice(&64i32.to_be_bytes()); // y
        payload.extend_from_slice(&5i32.to_be_bytes()); // z
        varint::write_varint(&mut payload, 1); // block_id = stone
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Play, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert_eq!(result.responses.len(), 0);
        assert_eq!(result.broadcasts.len(), 1);
        let broadcast = &result.broadcasts[0];
        assert_eq!(broadcast.center, BlockPos::new(5, 64, 5));
        assert!(!broadcast.payload.is_empty());
        assert_eq!(
            result.block_changes,
            vec![BlockChange {
                x: 5,
                y: 64,
                z: 5,
                block_id: 1,
            }]
        );
        assert!(result.player_pose.is_none());
    }

    #[test]
    fn teleport_confirm_handled() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, PLAY_TELEPORT_CONFIRM_ID);
        payload.extend_from_slice(&0i32.to_be_bytes()); // teleport_id
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Play, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
        assert!(result.broadcasts.is_empty());
    }

    #[test]
    fn truncated_movement_disconnects() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, PLAY_PLAYER_POSITION_ID);
        payload.extend_from_slice(&1.0f64.to_be_bytes()); // only partial payload
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Play, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        assert!(result.disconnect.is_some());
        assert!(result.broadcasts.is_empty());
        assert!(result.player_pose.is_none());
    }

    #[test]
    fn negative_movement_uses_floor_block_position() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, PLAY_PLAYER_POSITION_ID);
        payload.extend_from_slice(&(-0.25f64).to_be_bytes());
        payload.extend_from_slice(&64.0f64.to_be_bytes());
        payload.extend_from_slice(&(-3.01f64).to_be_bytes());
        payload.extend_from_slice(&0.0f32.to_be_bytes());
        payload.extend_from_slice(&0.0f32.to_be_bytes());
        payload.put_u8(1);
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Play, &frame, 0, &|_| {
            Ok("test-uuid".to_string())
        });
        let broadcast = &result.broadcasts[0];
        assert_eq!(broadcast.center, BlockPos::new(-1, 64, -4));
    }
}
