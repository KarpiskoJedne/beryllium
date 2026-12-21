//! Packet definitions (codecs added per phase).

use bytes::BytesMut;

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
