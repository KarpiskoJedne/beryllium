//! Packet dispatcher for Phase 1: Handshake + Status ping/pong.
//!
//! Given a decoded packet frame and the current session state, the dispatcher
//! produces zero or more framed outbound payloads and the next session state.
//! All encoding is done into pre-allocated `BytesMut` buffers.

use crate::session::SessionState;
use beryllium_core::{EntityId, PlayerSession};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, varint, write_frame};
use bytes::BytesMut;

/// Result of dispatching a single packet.
pub struct DispatchResult {
    /// Framed outbound payloads (length-prefixed) ready to send.
    pub responses: Vec<BytesMut>,
    /// Next session state.
    pub next_state: SessionState,
    /// Optional disconnect reason; if set, the connection should be closed.
    pub disconnect: Option<String>,
    /// Player session created during login (if any).
    pub created_session: Option<PlayerSession>,
}

/// Dispatch a packet frame based on the current session state.
pub fn dispatch(state: SessionState, frame: &PacketFrame) -> DispatchResult {
    let mut payload = &frame.payload[..];
    let packet_id = match varint::read_varint_advance(&mut payload) {
        Some(id) => id,
        None => {
            return DispatchResult {
                responses: Vec::new(),
                next_state: state,
                disconnect: Some("failed to read packet id".into()),
                created_session: None,
            };
        }
    };

    match state {
        SessionState::Handshaking => dispatch_handshaking(packet_id, payload),
        SessionState::Status => dispatch_status(packet_id, payload),
        SessionState::Login => dispatch_login(packet_id, payload),
        SessionState::Configuration => dispatch_configuration(packet_id, payload),
        SessionState::Play => dispatch_play(packet_id, payload),
        SessionState::Closed => DispatchResult {
            responses: Vec::new(),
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
            DispatchResult {
                responses: Vec::new(),
                next_state: SessionState::Status,
                disconnect: None,
                created_session: None,
            }
        }
        2 => {
            // Login request (Phase 2).
            DispatchResult {
                responses: Vec::new(),
                next_state: SessionState::Login,
                disconnect: None,
                created_session: None,
            }
        }
        other => DispatchResult {
            responses: Vec::new(),
            next_state: SessionState::Handshaking,
            disconnect: Some(format!("unsupported next state: {}", other)),
            created_session: None,
        },
    }
}

fn dispatch_status(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    match packet_id {
        STATUS_REQUEST_ID => {
            let _ = StatusRequest::decode(&mut payload);
            let motd = r#"{"version":{"name":"1.21","protocol":763},"players":{"max":1500,"online":0},"description":{"text":"A Beryllium Server"}}"#;
            let response = StatusResponse {
                json: motd.to_string(),
            };
            let mut buf = BytesMut::new();
            buf.reserve(64);
            varint::write_varint(&mut buf, STATUS_REQUEST_ID);
            response.encode(&mut buf);
            let framed = frame_payload(buf);
            DispatchResult {
                responses: vec![framed],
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
                next_state: SessionState::Status,
                disconnect: None,
                created_session: None,
            }
        }
        _ => unimplemented_response(SessionState::Status, "unexpected status packet"),
    }
}

fn dispatch_login(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    if packet_id != LOGIN_START_ID {
        return unimplemented_response(SessionState::Login, "unexpected login packet");
    }
    let login_start = match LoginStart::decode(&mut payload) {
        Some(ls) => ls,
        None => {
            return unimplemented_response(SessionState::Login, "failed to decode login start");
        }
    };

    // Offline mode: generate a UUID based on the username (not a real UUID, just deterministic).
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    login_start.name.hash(&mut hasher);
    let uuid = format!("{:032x}", hasher.finish());

    let username = login_start.name.clone();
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
        next_state: SessionState::Configuration,
        disconnect: None,
        created_session: Some(PlayerSession::new(EntityId::new(1), uuid, username)),
    }
}

fn dispatch_configuration(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    if packet_id != CONFIGURATION_FINISH_ID {
        return unimplemented_response(
            SessionState::Configuration,
            "unexpected configuration packet",
        );
    }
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
        next_state: SessionState::Play,
        disconnect: None,
        created_session: None,
    }
}

fn dispatch_play(packet_id: i32, mut payload: &[u8]) -> DispatchResult {
    if packet_id != PLAY_KEEPALIVE_ID {
        return unimplemented_response(SessionState::Play, "unexpected play packet");
    }
    let keepalive = match KeepAlive::decode(&mut payload) {
        Some(k) => k,
        None => {
            return unimplemented_response(SessionState::Play, "failed to decode keepalive");
        }
    };
    // KeepAlive response ID is validated on the Connection via
    // handle_keepalive_response() in the server tick loop. The dispatcher
    // just acknowledges the packet and returns an empty response.
    let _ = keepalive.id;

    DispatchResult {
        responses: Vec::new(),
        next_state: SessionState::Play,
        disconnect: None,
        created_session: None,
    }
}

fn unimplemented_response(state: SessionState, reason: &str) -> DispatchResult {
    DispatchResult {
        responses: Vec::new(),
        next_state: state,
        disconnect: Some(format!("unimplemented: {}", reason)),
        created_session: None,
    }
}

/// Wrap a payload in a length-prefixed VarInt frame.
fn frame_payload(payload: BytesMut) -> BytesMut {
    let mut framed = BytesMut::new();
    write_frame(&mut framed, &payload);
    framed
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let result = dispatch(SessionState::Handshaking, &frame);
        assert_eq!(result.next_state, SessionState::Status);
        assert!(result.disconnect.is_none());
        assert!(result.responses.is_empty());
    }

    #[test]
    fn status_request_returns_response() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, STATUS_REQUEST_ID);
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Status, &frame);
        assert_eq!(result.next_state, SessionState::Status);
        assert_eq!(result.responses.len(), 1);
        assert!(result.disconnect.is_none());
    }

    #[test]
    fn ping_returns_pong() {
        let mut payload = BytesMut::new();
        varint::write_varint(&mut payload, STATUS_PING_ID);
        payload.extend_from_slice(&12345i64.to_be_bytes());
        let frame = PacketFrame::new(payload);

        let result = dispatch(SessionState::Status, &frame);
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

        let result = dispatch(SessionState::Login, &frame);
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

        let result = dispatch(SessionState::Configuration, &frame);
        assert_eq!(result.next_state, SessionState::Play);
        assert!(result.disconnect.is_none());
        assert_eq!(result.responses.len(), 1);
        // Response should be a Join Game frame.
        let resp = &result.responses[0];
        assert!(!resp.is_empty());
    }
}
