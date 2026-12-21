//! Packet definitions (codecs added per phase).

use bytes::{Buf, BytesMut};

/// Packet identifiers for the Handshaking state.
pub const HANDSHAKE_ID: i32 = 0x00;
/// Packet identifiers for the Status state.
pub const STATUS_REQUEST_ID: i32 = 0x00;
pub const STATUS_PING_ID: i32 = 0x01;
/// Packet identifiers for the Login state.
pub const LOGIN_START_ID: i32 = 0x00;

/// Handshake packet (0x00 in Handshaking state).
#[derive(Debug, Clone)]
pub struct Handshake {
    pub protocol_version: i32,
    pub server_address: String,
    pub server_port: u16,
    pub next_state: i32,
}

/// Status Request packet (0x00 in Status state).
#[derive(Debug, Clone, Default)]
pub struct StatusRequest;

/// Status Response packet (0x00 in Status state).
#[derive(Debug, Clone)]
pub struct StatusResponse {
    pub json: String,
}

/// Ping packet (0x01 in Status state).
#[derive(Debug, Clone)]
pub struct Ping {
    pub payload: i64,
}

/// Pong packet (0x01 in Status state).
#[derive(Debug, Clone)]
pub struct Pong {
    pub payload: i64,
}

/// Login Start packet (0x00 in Login state).
#[derive(Debug, Clone)]
pub struct LoginStart {
    pub name: String,
}

/// Login Success packet (0x02 in Login state).
#[derive(Debug, Clone)]
pub struct LoginSuccess {
    pub uuid: String,
    pub username: String,
}

/// Disconnect packet (0x00 in any state).
#[derive(Debug, Clone)]
pub struct Disconnect {
    pub reason: String,
}

/// Join Game packet (0x03 in Configuration/Play).
#[derive(Debug, Clone)]
pub struct JoinGame {
    pub entity_id: i32,
    pub gamemode: i32,
    pub dimension: String,
}

/// KeepAlive packet (0x00 in Play).
#[derive(Debug, Clone)]
pub struct KeepAlive {
    pub id: i32,
}

/// Player Position And Look packet (0x05 in Play).
#[derive(Debug, Clone)]
pub struct PlayerPositionAndLook {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

/// Block Update packet (0x0B in Play).
#[derive(Debug, Clone)]
pub struct BlockUpdate {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub block_id: i32,
}

/// MapChunk packet (0x17 in Play).
#[derive(Debug, Clone)]
pub struct MapChunk {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub data: BytesMut,
}

impl Handshake {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.protocol_version);
        crate::varint::write_varint(buf, self.server_address.len() as i32);
        buf.extend_from_slice(self.server_address.as_bytes());
        crate::varint::write_varint(buf, self.server_port as i32);
        crate::varint::write_varint(buf, self.next_state);
    }
}

impl StatusResponse {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.json.len() as i32);
        buf.extend_from_slice(self.json.as_bytes());
    }
}

impl Ping {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.payload.to_be_bytes());
    }
}

impl Pong {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.payload.to_be_bytes());
    }
}

impl LoginSuccess {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.uuid.len() as i32);
        buf.extend_from_slice(self.uuid.as_bytes());
        crate::varint::write_varint(buf, self.username.len() as i32);
        buf.extend_from_slice(self.username.as_bytes());
    }
}

impl KeepAlive {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.id.to_be_bytes());
    }
}

impl BlockUpdate {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.x.to_be_bytes());
        buf.extend_from_slice(&self.y.to_be_bytes());
        buf.extend_from_slice(&self.z.to_be_bytes());
        crate::varint::write_varint(buf, self.block_id);
    }
}

/// Decode helpers for Phase 1 (Handshake + Status).
impl Handshake {
    /// Decode a Handshake packet from a payload buffer.
    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        let protocol_version = crate::varint::read_varint_advance(buf)?;
        let addr_len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < addr_len + 2 {
            return None;
        }
        let server_address = std::str::from_utf8(&buf[..addr_len]).ok()?.to_string();
        buf.advance(addr_len);
        let server_port = u16::from_be_bytes([buf[0], buf[1]]);
        buf.advance(2);
        let next_state = crate::varint::read_varint_advance(buf)?;
        Some(Self {
            protocol_version,
            server_address,
            server_port,
            next_state,
        })
    }
}

impl StatusRequest {
    pub fn decode(_buf: &mut &[u8]) -> Option<Self> {
        Some(Self)
    }
}

impl Ping {
    /// Decode a Ping packet from a payload buffer (8-byte big-endian payload).
    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        if buf.len() < 8 {
            return None;
        }
        let payload = i64::from_be_bytes([
            buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
        ]);
        buf.advance(8);
        Some(Self { payload })
    }
}

impl Pong {
    /// Encode a Pong packet into a payload buffer.
    pub fn encode_payload(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.payload.to_be_bytes());
    }
}
