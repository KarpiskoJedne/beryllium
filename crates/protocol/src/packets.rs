//! Packet definitions (codecs added per phase).

use bytes::{Buf, BufMut, BytesMut};

/// Packet identifiers for the Handshaking state.
pub const HANDSHAKE_ID: i32 = 0x00;
/// Packet identifiers for the Status state.
pub const STATUS_REQUEST_ID: i32 = 0x00;
pub const STATUS_PING_ID: i32 = 0x01;
/// Packet identifiers for the Login state.
pub const LOGIN_START_ID: i32 = 0x00;
pub const LOGIN_SUCCESS_ID: i32 = 0x02;
/// Packet identifiers for the Configuration state.
pub const CONFIGURATION_FINISH_ID: i32 = 0x01;
/// Packet identifiers for the Play state.
pub const PLAY_JOIN_GAME_ID: i32 = 0x03;
pub const PLAY_SPAWN_POSITION_ID: i32 = 0x07;
pub const PLAY_KEEPALIVE_ID: i32 = 0x00;
pub const PLAY_MAP_CHUNK_ID: i32 = 0x17;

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

/// Player Spawn Position packet (0x07 in Play).
#[derive(Debug, Clone)]
pub struct PlayerSpawnPosition {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

/// Finish Configuration packet (0x01 in Configuration state).
#[derive(Debug, Clone, Default)]
pub struct FinishConfiguration;

/// Plugin Message packet (configuration/play).
#[derive(Debug, Clone)]
pub struct PluginMessage {
    pub channel: String,
    pub data: BytesMut,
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

impl KeepAlive {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.id.to_be_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        if buf.len() < 8 {
            return None;
        }
        let id = i64::from_be_bytes([
            buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
        ]) as i32;
        buf.advance(8);
        Some(Self { id })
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

impl LoginStart {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.name.len() as i32);
        buf.extend_from_slice(self.name.as_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        let name_len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < name_len {
            return None;
        }
        let name = std::str::from_utf8(&buf[..name_len]).ok()?.to_string();
        buf.advance(name_len);
        Some(Self { name })
    }
}

impl LoginSuccess {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.uuid.len() as i32);
        buf.extend_from_slice(self.uuid.as_bytes());
        crate::varint::write_varint(buf, self.username.len() as i32);
        buf.extend_from_slice(self.username.as_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        let uuid_len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < uuid_len {
            return None;
        }
        let uuid = std::str::from_utf8(&buf[..uuid_len]).ok()?.to_string();
        buf.advance(uuid_len);
        let username_len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < username_len {
            return None;
        }
        let username = std::str::from_utf8(&buf[..username_len]).ok()?.to_string();
        buf.advance(username_len);
        Some(Self { uuid, username })
    }
}

impl Disconnect {
    pub fn encode(&self, buf: &mut BytesMut) {
        // Minecraft uses a JSON chat component for the reason.
        let reason_json = format!(r#"{{"text":"{}"}}"#, self.reason);
        crate::varint::write_varint(buf, reason_json.len() as i32);
        buf.extend_from_slice(reason_json.as_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        let len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < len {
            return None;
        }
        let _reason_json = std::str::from_utf8(&buf[..len]).ok()?;
        buf.advance(len);
        // Extract text from simple JSON chat component
        let reason = _reason_json
            .strip_prefix(r#"{"text":""#)
            .and_then(|s| s.strip_suffix("\"}"))
            .unwrap_or(_reason_json)
            .to_string();
        Some(Self { reason })
    }
}

impl JoinGame {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.entity_id.to_be_bytes());
        crate::varint::write_varint(buf, self.gamemode);
        crate::varint::write_varint(buf, self.dimension.len() as i32);
        buf.extend_from_slice(self.dimension.as_bytes());
        // Reduced debug info, level type, etc. — simplified for Phase 2
        crate::varint::write_varint(buf, 0); // reduced debug info
        crate::varint::write_varint(buf, 1); // max players
        let view_distance = 10u32;
        buf.extend_from_slice(&view_distance.to_be_bytes());
    }

    pub fn decode(buf: &mut &[u8]) -> Option<Self> {
        if buf.len() < 4 {
            return None;
        }
        let entity_id = i32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
        buf.advance(4);
        let gamemode = crate::varint::read_varint_advance(buf)?;
        let dim_len = crate::varint::read_varint_advance(buf)? as usize;
        if buf.len() < dim_len {
            return None;
        }
        let dimension = std::str::from_utf8(&buf[..dim_len]).ok()?.to_string();
        buf.advance(dim_len);
        Some(Self {
            entity_id,
            gamemode,
            dimension,
        })
    }
}

impl PlayerSpawnPosition {
    pub fn encode(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.x.to_be_bytes());
        buf.extend_from_slice(&self.y.to_be_bytes());
        buf.extend_from_slice(&self.z.to_be_bytes());
    }
}

impl FinishConfiguration {
    pub fn encode(&self, _buf: &mut BytesMut) {
        // Empty payload
    }

    pub fn decode(_buf: &mut &[u8]) -> Option<Self> {
        Some(Self)
    }
}

impl PluginMessage {
    pub fn encode(&self, buf: &mut BytesMut) {
        crate::varint::write_varint(buf, self.channel.len() as i32);
        buf.extend_from_slice(self.channel.as_bytes());
        crate::varint::write_varint(buf, self.data.len() as i32);
        buf.extend_from_slice(&self.data);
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

impl MapChunk {
    /// Encode a simplified MapChunk packet (Phase 3: flat stone platform).
    ///
    /// This encodes a minimal 1.21-style MapChunk:
    /// - packet id (VarInt)
    /// - chunk X, chunk Z (VarInt)
    /// - full chunk = true (bool)
    /// - primary section bitmask (VarInt)
    /// - underground section bitmask (VarInt)
    /// - per-section palette + block data
    /// - biomes
    /// - block entities (none)
    pub fn encode(chunk_x: i32, chunk_z: i32, palette: &[i32]) -> BytesMut {
        let mut buf = BytesMut::new();
        buf.reserve(1024);

        // Packet ID
        crate::varint::write_varint(&mut buf, PLAY_MAP_CHUNK_ID);

        // Chunk X, Chunk Z
        crate::varint::write_varint(&mut buf, chunk_x);
        crate::varint::write_varint(&mut buf, chunk_z);

        // Full chunk = true
        buf.put_u8(1);

        // Primary section bitmask: section y=0 present
        let primary_bitmask: u64 = 1;
        crate::varint::write_varint(&mut buf, primary_bitmask as i32);

        // Underground section bitmask (none)
        crate::varint::write_varint(&mut buf, 0);

        // Section data for y=0
        // Number of palette entries
        crate::varint::write_varint(&mut buf, palette.len() as i32);
        for entry in palette {
            crate::varint::write_varint(&mut buf, *entry);
        }

        // Block data: bits per entry based on palette size
        let bits_per_entry = if palette.len() <= 1 {
            1
        } else {
            ((palette.len() - 1) as f64).log2().ceil() as u8
        };
        let bits_per_entry = bits_per_entry.clamp(1, 16);
        let values_per_long = 64u64 / bits_per_entry as u64;

        // 16x16x16 section = 4096 blocks
        let block_count: u64 = 4096;
        let longs_needed = block_count.div_ceil(values_per_long);

        // Number of longs
        crate::varint::write_varint(&mut buf, longs_needed as i32);

        // Block data (all zeros = palette index 0 = first palette entry)
        for _ in 0..longs_needed {
            buf.extend_from_slice(&0u64.to_le_bytes());
        }

        // Biomes: one biome (plains, id=1)
        crate::varint::write_varint(&mut buf, 1); // biome palette entries
        crate::varint::write_varint(&mut buf, 1); // biome id

        // Biome data: 64x64x64 biome blocks, but for a single biome we just need
        // enough longs to cover 4096 positions with 1 value per long (bits=1)
        let biome_longs: u64 = 1;
        crate::varint::write_varint(&mut buf, biome_longs as i32);
        buf.extend_from_slice(&0u64.to_le_bytes());

        // Block entities: count = 0
        crate::varint::write_varint(&mut buf, 0);

        buf
    }
}
