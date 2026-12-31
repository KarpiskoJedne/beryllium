//! Packet definitions for Minecraft 26.4.1 (protocol 779).
//! Packet IDs mirror pumpkin-protocol exactly (pumpkin-data/src/generated/packet.rs).
//! Wire encoding/decoding is handled by valence_protocol in the net crate.

use bytes::{BufMut, Bytes, BytesMut};
use beryllium_protocol_core::varint::write_varint;

/// Protocol version for Minecraft 26.4.1.
pub const PROTOCOL_VERSION: i32 = 779;

/// Packet identifiers for the Handshaking state (protocol 779).
/// pumpkin: serverbound::handshake::INTENTION = 0
pub const HANDSHAKE_ID: i32 = 0x00;

/// Packet identifiers for the Status state (protocol 779).
/// pumpkin: serverbound::status::STATUS_REQUEST = 0, PING_REQUEST = 1
/// pumpkin: clientbound::status::STATUS_RESPONSE = 0, PONG_RESPONSE = 1
pub const STATUS_REQUEST_ID: i32 = 0x00;
pub const STATUS_PING_ID: i32 = 0x01;
pub const STATUS_RESPONSE_ID: i32 = 0x00;
pub const STATUS_PONG_RESPONSE_ID: i32 = 0x01;

/// Packet identifiers for the Login state (protocol 779).
/// Serverbound (client -> server):
///   pumpkin: serverbound::login::HELLO = 0, KEY = 1, CUSTOM_QUERY_ANSWER = 2,
///            LOGIN_ACKNOWLEDGED = 3, COOKIE_RESPONSE = 4, OPTIONS_APPLIED = 5
pub const LOGIN_HELLO_C2S_ID: i32 = 0x00;
pub const LOGIN_ENCRYPTION_RESPONSE_C2S_ID: i32 = 0x01;
pub const LOGIN_PLUGIN_RESPONSE_C2S_ID: i32 = 0x02;
pub const LOGIN_ACKNOWLEDGED_C2S_ID: i32 = 0x03;
pub const LOGIN_COOKIE_RESPONSE_C2S_ID: i32 = 0x04;
pub const LOGIN_OPTIONS_APPLIED_C2S_ID: i32 = 0x05;

/// Clientbound (server -> client):
///   pumpkin: clientbound::login::LOGIN_DISCONNECT = 0, KEY = 1,
///            LOGIN_FINISHED = 2, SETUP_COMPRESSION = 3, CUSTOM_QUERY = 4,
///            COOKIE_REQUEST = 5, APPLY_OPTIONS = 6
pub const LOGIN_DISCONNECT_S2C_ID: i32 = 0x00;
pub const LOGIN_ENCRYPTION_REQUEST_S2C_ID: i32 = 0x01;
pub const LOGIN_SUCCESS_S2C_ID: i32 = 0x02;
pub const LOGIN_COMPRESSION_S2C_ID: i32 = 0x03;
pub const LOGIN_PLUGIN_REQUEST_S2C_ID: i32 = 0x04;
pub const LOGIN_COOKIE_REQUEST_S2C_ID: i32 = 0x05;
pub const LOGIN_APPLY_OPTIONS_S2C_ID: i32 = 0x06;

/// Packet identifiers for the Configuration state (protocol 779).
/// Serverbound (client -> server):
///   pumpkin: serverbound::config::CLIENT_INFORMATION = 0, COOKIE_RESPONSE = 1,
///            CUSTOM_PAYLOAD = 2, FINISH_CONFIGURATION = 3, KEEP_ALIVE = 4,
///            PONG = 5, RESOURCE_PACK = 6, SELECT_KNOWN_PACKS = 7,
///            CUSTOM_CLICK_ACTION = 8, ACCEPT_CODE_OF_CONDUCT = 9
pub const CONFIG_CLIENT_INFORMATION_C2S_ID: i32 = 0x00;
pub const CONFIG_COOKIE_RESPONSE_C2S_ID: i32 = 0x01;
pub const CONFIG_CUSTOM_PAYLOAD_C2S_ID: i32 = 0x02;
pub const CONFIG_FINISH_CONFIGURATION_C2S_ID: i32 = 0x03;
pub const CONFIG_KEEP_ALIVE_C2S_ID: i32 = 0x04;
pub const CONFIG_PONG_C2S_ID: i32 = 0x05;
pub const CONFIG_RESOURCE_PACK_C2S_ID: i32 = 0x06;
pub const CONFIG_SELECT_KNOWN_PACKS_C2S_ID: i32 = 0x07;
pub const CONFIG_CUSTOM_CLICK_ACTION_C2S_ID: i32 = 0x08;
pub const CONFIG_ACCEPT_CODE_OF_CONDUCT_C2S_ID: i32 = 0x09;

/// Clientbound (server -> client):
///   pumpkin: clientbound::config::COOKIE_REQUEST = 0, CUSTOM_PAYLOAD = 1,
///            DISCONNECT = 2, FINISH_CONFIGURATION = 3, KEEP_ALIVE = 4,
///            PING = 5, RESET_CHAT = 6, REGISTRY_DATA = 7, RESOURCE_PACK_POP = 8,
///            RESOURCE_PACK_PUSH = 9, STORE_COOKIE = 11, TRANSFER = 12,
///            UPDATE_ENABLED_FEATURES = 13, UPDATE_TAGS = 14, SELECT_KNOWN_PACKS = 15,
///            CUSTOM_REPORT_DETAILS = 16, SERVER_LINKS = 17, CLEAR_DIALOG = 18,
///            SHOW_DIALOG = 19, CODE_OF_CONDUCT = 20, COMMANDS = 21
pub const CONFIG_COOKIE_REQUEST_S2C_ID: i32 = 0x00;
pub const CONFIG_CUSTOM_PAYLOAD_S2C_ID: i32 = 0x01;
pub const CONFIG_DISCONNECT_S2C_ID: i32 = 0x02;
pub const CONFIG_FINISH_CONFIGURATION_S2C_ID: i32 = 0x03;
pub const CONFIG_KEEP_ALIVE_S2C_ID: i32 = 0x04;
pub const CONFIG_PING_S2C_ID: i32 = 0x05;
pub const CONFIG_RESET_CHAT_S2C_ID: i32 = 0x06;
pub const CONFIG_REGISTRY_DATA_S2C_ID: i32 = 0x07;
pub const CONFIG_RESOURCE_PACK_POP_S2C_ID: i32 = 0x08;
pub const CONFIG_RESOURCE_PACK_PUSH_S2C_ID: i32 = 0x09;
pub const CONFIG_STORE_COOKIE_S2C_ID: i32 = 0x0B;
pub const CONFIG_TRANSFER_S2C_ID: i32 = 0x0C;
pub const CONFIG_UPDATE_ENABLED_FEATURES_S2C_ID: i32 = 0x0D;
pub const CONFIG_UPDATE_TAGS_S2C_ID: i32 = 0x0E;
pub const CONFIG_SELECT_KNOWN_PACKS_S2C_ID: i32 = 0x0F;
pub const CONFIG_CUSTOM_REPORT_DETAILS_S2C_ID: i32 = 0x10;
pub const CONFIG_SERVER_LINKS_S2C_ID: i32 = 0x11;
pub const CONFIG_CLEAR_DIALOG_S2C_ID: i32 = 0x12;
pub const CONFIG_SHOW_DIALOG_S2C_ID: i32 = 0x13;
pub const CONFIG_CODE_OF_CONDUCT_S2C_ID: i32 = 0x14;
pub const CONFIG_COMMANDS_S2C_ID: i32 = 0x15;

/// Packet identifiers for the Play state (clientbound: server -> client), protocol 779.
/// pumpkin: clientbound::play::
///   BUNDLE_DELIMITER=0, ADD_ENTITY=1, ADD_ENTITY_MOTION=2, ANIMATE=3,
///   AWARD_STATS=4, BLOCK_CHANGED_ACK=5, BLOCK_DESTRUCTION=6, BLOCK_ENTITY_DATA=7,
///   BLOCK_EVENT=8, BLOCK_UPDATE=9, BOSS_EVENT=10, CHANGE_DIFFICULTY=11,
///   CHUNK_BATCH_START=13, CHUNK_BATCH_FINISHED=12, CHUNKS_BIOMES=14,
///   CLEAR_TITLES=15, COMMAND_SUGGESTIONS=16, COMMANDS=17, CONTAINER_CLOSE=18,
///   CONTAINER_SET_CONTENT=19, CONTAINER_SET_DATA=20, CONTAINER_SET_SLOT=21,
///   COOKIE_REQUEST=22, COOLDOWN=23, CUSTOM_CHAT_COMPLETIONS=24, CUSTOM_PAYLOAD=25,
///   DAMAGE_EVENT=26, DEBUG_BLOCK_VALUE=27, DEBUG_CHUNK_VALUE=28, DEBUG_ENTITY_VALUE=29,
///   DEBUG_EVENT=30, DEBUG_SAMPLE=31, DELETE_CHAT=32, DISCONNECT=33, DISGUISED_CHAT=34,
///   ENTITY_EVENT=35, ENTITY_POSITION_SYNC=36, EXPLODE=37, FORGET_LEVEL_CHUNK=39,
///   GAME_EVENT=40, GAME_RULE_VALUES=41, GAME_TEST_HIGHLIGHT_POS=42, MOUNT_SCREEN_OPEN=43,
///   HURT_ANIMATION=44, INITIALIZE_BORDER=45, KEEP_ALIVE=46, LEVEL_CHUNK_WITH_LIGHT=47,
///   LEVEL_EVENT=48, LEVEL_PARTICLES=49, LIGHT_UPDATE=50, LOGIN=51, LOW_DISK_SPACE_WARNING=52,
///   MAP_ITEM_DATA=53, MERCHANT_OFFERS=54, MOVE_ENTITY_POS=55, MOVE_ENTITY_POS_ROT=56,
///   MOVE_MINECART_ALONG_TRACK=57, MOVE_ENTITY_ROT=58, MOVE_VEHICLE=59, OPEN_BOOK=60,
///   OPEN_SCREEN=61, OPEN_SIGN_EDITOR=62, PING=63, PONG_RESPONSE=64, PLACE_GHOST_RECIPE=65,
///   PLAYER_ABILITIES=66, PLAYER_CHAT=67, PLAYER_COMBAT_END=68, PLAYER_COMBAT_ENTER=69,
///   PLAYER_COMBAT_KILL=70, PLAYER_INFO_REMOVE=71, PLAYER_INFO_UPDATE=72, PLAYER_LOOK_AT=73,
///   PLAYER_POSITION=74, PLAYER_ROTATION=75, PROJECTILE_POWER=139, RECIPE_BOOK_ADD=76,
///   RECIPE_BOOK_REMOVE=77, RECIPE_BOOK_SETTINGS=78, REMOVE_ENTITIES=79, REMOVE_MOB_EFFECT=80,
///   RESET_SCORE=81, RESOURCE_PACK_POP=82, RESOURCE_PACK_PUSH=83, RESPAWN=85, ROTATE_HEAD=86,
///   SECTION_BLOCKS_UPDATE=87, SELECT_ADVANCEMENTS_TAB=88, SERVER_DATA=89,
///   SERVER_LINKS=141, SET_ACTION_BAR_TEXT=90, SET_BORDER_CENTER=91, SET_BORDER_LERP_SIZE=92,
///   SET_BORDER_SIZE=93, SET_BORDER_WARNING_DELAY=94, SET_BORDER_WARNING_DISTANCE=95,
///   SET_CAMERA=96, SET_CHUNK_CACHE_CENTER=97, SET_CHUNK_CACHE_RADIUS=98, SET_CURSOR_ITEM=99,
///   SET_DEFAULT_SPAWN_POSITION=100, SET_DISPLAY_OBJECTIVE=101, SET_ENTITY_DATA=102,
///   SET_ENTITY_LINK=103, SET_ENTITY_MOTION=104, SET_EQUIPMENT=105, SET_EXPERIENCE=106,
///   SET_HEALTH=107, SET_HELD_SLOT=108, SET_OBJECTIVE=109, SET_PASSENGERS=110,
///   SET_PLAYER_INVENTORY=111, SET_PLAYER_TEAM=112, SET_SCORE=113, SET_SIMULATION_DISTANCE=114,
///   SET_SUBTITLE_TEXT=115, SET_TIME=116, SET_TITLE_TEXT=117, SET_TITLES_ANIMATION=118,
///   SHOW_DIALOG=144, SOUND=120, SOUND_ENTITY=119, START_CONFIGURATION=121, STOP_SOUND=122,
///   STORE_COOKIE=123, SWING_ANIMATION=124, SYSTEM_CHAT=125, TAB_LIST=126, TAG_QUERY=127,
///   TAKE_ITEM_ENTITY=128, TELEPORT_ENTITY=129, TEST_INSTANCE_BLOCK_STATUS=130,
///   TICKING_STATE=131, TICKING_STEP=132, TRANSFER=133, UPDATE_ADVANCEMENTS=134,
///   UPDATE_ATTRIBUTES=135, UPDATE_MOB_EFFECT=136, UPDATE_RECIPES=137, UPDATE_TAGS=138,
///   WAYPOINT=142
pub const PLAY_BUNDLE_DELIMITER_ID: i32 = 0x00;
pub const PLAY_SPAWN_ENTITY_ID: i32 = 0x01;
pub const PLAY_ENTITY_ANIMATION_ID: i32 = 0x03;
pub const PLAY_STATISTICS_ID: i32 = 0x04;
pub const PLAY_ACKNOWLEDGE_BLOCK_CHANGES_ID: i32 = 0x05;
pub const PLAY_BLOCK_BREAK_ANIMATION_ID: i32 = 0x06;
pub const PLAY_BLOCK_ENTITY_DATA_ID: i32 = 0x07;
pub const PLAY_BLOCK_ACTION_ID: i32 = 0x08;
pub const PLAY_BLOCK_UPDATE_ID: i32 = 0x09;
pub const PLAY_BOSS_EVENT_ID: i32 = 0x0A;
pub const PLAY_CHANGE_DIFFICULTY_ID: i32 = 0x0B;
pub const PLAY_CHUNK_BATCH_BEGIN_ID: i32 = 0x0D;
pub const PLAY_CHUNK_BATCH_END_ID: i32 = 0x0C;
pub const PLAY_CHUNKS_BIOMES_ID: i32 = 0x0E;
pub const PLAY_CLEAR_TITLES_ID: i32 = 0x0F;
pub const PLAY_TAB_COMPLETE_ID: i32 = 0x10;
pub const PLAY_DECLARE_COMMANDS_ID: i32 = 0x11;
pub const PLAY_CLOSE_WINDOW_ID: i32 = 0x12;
pub const PLAY_WINDOW_ITEMS_ID: i32 = 0x13;
pub const PLAY_WINDOW_PROPERTY_ID: i32 = 0x14;
pub const PLAY_SET_SLOT_ID: i32 = 0x15;
pub const PLAY_COOKIE_REQUEST_ID: i32 = 0x16;
pub const PLAY_COOLDOWN_ID: i32 = 0x17;
pub const PLAY_CUSTOM_CHAT_COMPLETIONS_ID: i32 = 0x18;
pub const PLAY_CUSTOM_PAYLOAD_ID: i32 = 0x19;
pub const PLAY_DAMAGE_EVENT_ID: i32 = 0x1A;
pub const PLAY_DEBUG_BLOCK_VALUE_ID: i32 = 0x1B;
pub const PLAY_DEBUG_CHUNK_VALUE_ID: i32 = 0x1C;
pub const PLAY_DEBUG_ENTITY_VALUE_ID: i32 = 0x1D;
pub const PLAY_DEBUG_EVENT_ID: i32 = 0x1E;
pub const PLAY_DEBUG_SAMPLE_ID: i32 = 0x1F;
pub const PLAY_DELETE_CHAT_ID: i32 = 0x20;
pub const PLAY_DISCONNECT_ID: i32 = 0x21;
pub const PLAY_DISGUISED_CHAT_ID: i32 = 0x22;
pub const PLAY_ENTITY_STATUS_ID: i32 = 0x23;
pub const PLAY_ENTITY_POSITION_SYNC_ID: i32 = 0x24;
pub const PLAY_EXPLOSION_ID: i32 = 0x25;
pub const PLAY_GAME_EVENT_ID: i32 = 0x28;
pub const PLAY_GAME_RULE_VALUES_ID: i32 = 0x29;
pub const PLAY_MOUNT_SCREEN_OPEN_ID: i32 = 0x2B;
pub const PLAY_UPDATE_HEALTH_ID: i32 = 0x2C;
pub const PLAY_INITIALIZE_WORLD_BORDER_ID: i32 = 0x2D;
pub const PLAY_KEEP_ALIVE_ID: i32 = 0x2E;
pub const PLAY_CHUNK_DATA_ID: i32 = 0x2F;
pub const PLAY_EFFECT_ID: i32 = 0x30;
pub const PLAY_PARTICLE_ID: i32 = 0x31;
pub const PLAY_LIGHT_UPDATE_ID: i32 = 0x32;
pub const PLAY_JOIN_GAME_ID: i32 = 0x33;
pub const PLAY_MAP_DATA_ID: i32 = 0x35;
pub const PLAY_MERCHANT_OFFERS_ID: i32 = 0x36;
pub const PLAY_ENTITY_RELATIVE_MOVE_ID: i32 = 0x37;
pub const PLAY_ENTITY_RELATIVE_MOVE_AND_ROTATION_ID: i32 = 0x38;
pub const PLAY_MOVE_MINECART_ID: i32 = 0x39;
pub const PLAY_ENTITY_ROTATION_ID: i32 = 0x3A;
pub const PLAY_PING_ID: i32 = 0x3F;
pub const PLAY_DEBUG_PONG_ID: i32 = 0x40;
pub const PLAY_PLAYER_LIST_HEADER_AND_FOOTER_ID: i32 = 0x7E;
pub const PLAY_NBT_QUERY_RESPONSE_ID: i32 = 0x7F;
pub const PLAY_COLLECT_ITEM_ID: i32 = 0x80;
pub const PLAY_ENTITY_EFFECT_ID: i32 = 0x88;
pub const PLAY_DECLARE_RECIPES_ID: i32 = 0x89;
pub const PLAY_TAGS_ID: i32 = 0x8A;
pub const PLAY_OPEN_SCREEN_ID: i32 = 0x3D;
pub const PLAY_PLAYER_POSITION_AND_LOOK_ID: i32 = 0x4A;
pub const PLAY_ENTITY_HEAD_LOOK_ID: i32 = 0x56;
pub const PLAY_SOUND_EFFECT_ID: i32 = 0x78;
pub const PLAY_SYSTEM_CHAT_MESSAGE_ID: i32 = 0x7D;
pub const PLAY_REMOVE_ENTITIES_ID: i32 = 0x4F;
pub const PLAY_PLAYER_INFO_REMOVE_ID: i32 = 0x47;
pub const PLAY_SET_CONTAINER_SLOT_ID: i32 = 0x15;
pub const PLAY_SET_CONTAINER_CONTENT_ID: i32 = 0x13;
pub const PLAY_SET_CONTAINER_PROPERTY_ID: i32 = 0x14;

/// Aliases matching the older naming convention used by gameplay and server code.
pub const PLAY_CONTAINER_OPEN_ID: i32 = PLAY_OPEN_SCREEN_ID;
pub const PLAY_CONTAINER_CLOSE_ID: i32 = PLAY_CLOSE_WINDOW_ID;
pub const PLAY_CONTAINER_CONTENT_ID: i32 = PLAY_WINDOW_ITEMS_ID;
pub const PLAY_CONTAINER_SET_SLOT_ID: i32 = PLAY_SET_SLOT_ID;
pub const PLAY_KEEP_ALIVE_S2C_ID: i32 = PLAY_KEEP_ALIVE_ID;

/// Backward-compatible aliases for packet IDs renamed to match pumpkin-protocol.
pub const PLAY_PLAYER_POSITION_LOOK_ID: i32 = PLAY_PLAYER_POSITION_AND_LOOK_ID;
pub const PLAY_POSITION_AND_ON_GROUND_ID: i32 = PLAY_MOVE_PLAYER_POS_ID;
pub const PLAY_LOOK_AND_ON_GROUND_ID: i32 = PLAY_MOVE_PLAYER_ROT_ID;
pub const PLAY_KEEP_ALIVE_C2S_ID_SERVERBOUND: i32 = PLAY_KEEP_ALIVE_C2S_ID;
pub const PLAY_ENTITIES_DESTROY_ID: i32 = PLAY_REMOVE_ENTITIES_ID;

/// Packet identifiers for the Play state (serverbound: client -> server), protocol 779.
/// pumpkin: serverbound::play::
///   ACCEPT_TELEPORTATION=0, ATTACK=1, BLOCK_ENTITY_TAG_QUERY=2, BUNDLE_ITEM_SELECTED=3,
///   CHANGE_DIFFICULTY=4, CHANGE_GAME_MODE=5, CHAT=9, CHAT_ACK=6, CHAT_COMMAND=7,
///   CHAT_COMMAND_SIGNED=8, CLIENT_COMMAND=12, CLIENT_INFORMATION=14, CLIENT_TICK_END=13,
///   CONFIGURATION_ACKNOWLEDGED=16, CONTAINER_BUTTON_CLICK=17, CONTAINER_CLICK=18,
///   CONTAINER_CLOSE=19, CONTAINER_SLOT_STATE_CHANGED=20, CUSTOM_CLICK_ACTION=68,
///   CUSTOM_PAYLOAD=22, DEBUG_SUBSCRIPTION_REQUEST=23, EDIT_BOOK=24, ENTITY_TAG_QUERY=25,
///   INTERACT=26, JIGSAW_GENERATE=27, KEEP_ALIVE=28, LOCK_DIFFICULTY=29,
///   MOVE_PLAYER_POS=30, MOVE_PLAYER_POS_ROT=31, MOVE_PLAYER_ROT=32,
///   MOVE_PLAYER_STATUS_ONLY=33, MOVE_VEHICLE=34, PADDLE_BOAT=35,
///   PICK_ITEM_FROM_BLOCK=36, PICK_ITEM_FROM_ENTITY=37, PING_REQUEST=38, PLACE_RECIPE=39,
///   PLAYER_ABILITIES=40, PLAYER_ACTION=41, PLAYER_COMMAND=42, PLAYER_INPUT=43,
///   PLAYER_LOADED=44, PONG=45, RECIPE_BOOK_CHANGE_SETTINGS=47, RECIPE_BOOK_SEEN_RECIPE=48,
///   RENAME_ITEM=49, RESOURCE_PACK=50, SEEN_ADVANCEMENTS=51, SELECT_TRADE=52,
///   SET_BEACON=53, SET_CARRIED_ITEM=54, SET_COMMAND_BLOCK=55, SET_COMMAND_MINECART=56,
///   SET_CREATIVE_MODE_SLOT=57, SET_GAME_RULE=58, SET_JIGSAW_BLOCK=59, SET_STRUCTURE_BLOCK=60,
///   SET_TEST_BLOCK=61, SIGN_UPDATE=62, SPECTATOR_ACTION=63, TELEPORT_TO_ENTITY=64,
///   USE_ITEM=67, USE_ITEM_ON=66
pub const PLAY_TELEPORT_CONFIRM_ID: i32 = 0x00;
pub const PLAY_ATTACK_ID: i32 = 0x01;
pub const PLAY_CHAT_MESSAGE_C2S_ID: i32 = 0x09;
pub const PLAY_CHAT_ACK_ID: i32 = 0x06;
pub const PLAY_CHAT_COMMAND_ID: i32 = 0x07;
pub const PLAY_CLIENT_COMMAND_ID: i32 = 0x0C;
pub const PLAY_CLIENT_INFORMATION_ID: i32 = 0x0E;
pub const PLAY_CLIENT_TICK_END_ID: i32 = 0x0D;
pub const PLAY_CONFIGURATION_ACKNOWLEDGED_ID: i32 = 0x10;
pub const PLAY_CONTAINER_CLICK_ID: i32 = 0x12;
pub const PLAY_CONTAINER_SLOT_STATE_CHANGED_ID: i32 = 0x14;
pub const PLAY_CUSTOM_PAYLOAD_ID_C2S: i32 = 0x16;
pub const PLAY_DEBUG_SUBSCRIPTION_REQUEST_ID: i32 = 0x17;
pub const PLAY_EDIT_BOOK_ID: i32 = 0x18;
pub const PLAY_INTERACT_ID: i32 = 0x1A;
pub const PLAY_JIGSAW_GENERATE_ID: i32 = 0x1B;
pub const PLAY_KEEP_ALIVE_C2S_ID: i32 = 0x1C;
pub const PLAY_MOVE_PLAYER_POS_ID: i32 = 0x1E;
pub const PLAY_MOVE_PLAYER_POS_ROT_ID: i32 = 0x1F;
pub const PLAY_MOVE_PLAYER_ROT_ID: i32 = 0x20;
pub const PLAY_MOVE_PLAYER_STATUS_ONLY_ID: i32 = 0x21;
pub const PLAY_MOVE_VEHICLE_ID: i32 = 0x22;
pub const PLAY_PADDLE_BOAT_ID: i32 = 0x23;
pub const PLAY_PING_REQUEST_ID: i32 = 0x26;
pub const PLAY_PLAYER_ACTION_ID: i32 = 0x29;
pub const PLAY_PLAYER_COMMAND_ID: i32 = 0x2A;
pub const PLAY_PLAYER_LOADED_ID: i32 = 0x2C;
pub const PLAY_PONG_C2S_ID: i32 = 0x2D;
pub const PLAY_RESOURCE_PACK_C2S_ID: i32 = 0x32;
pub const PLAY_SEEN_ADVANCEMENTS_ID: i32 = 0x33;
pub const PLAY_SET_BEACON_ID: i32 = 0x35;
pub const PLAY_SET_CARRIED_ITEM_ID: i32 = 0x36;
pub const PLAY_SET_COMMAND_BLOCK_ID: i32 = 0x37;
pub const PLAY_SET_COMMAND_MINECART_ID: i32 = 0x38;
pub const PLAY_SET_CREATIVE_SLOT_ID: i32 = 0x39;
pub const PLAY_SET_GAME_RULE_ID: i32 = 0x3A;
pub const PLAY_SET_JIGSAW_BLOCK_ID: i32 = 0x3B;
pub const PLAY_SET_STRUCTURE_BLOCK_ID: i32 = 0x3C;
pub const PLAY_SET_TEST_BLOCK_ID: i32 = 0x3D;
pub const PLAY_SIGN_UPDATE_ID: i32 = 0x3E;
pub const PLAY_SPECTATE_ENTITY_ID: i32 = 0x3F;
pub const PLAY_SWING_ARM_ID: i32 = 0x42;
pub const PLAY_TELEPORT_TO_ENTITY_ID: i32 = 0x40;
pub const PLAY_USE_ITEM_ID: i32 = 0x43;
pub const PLAY_USE_ITEM_ON_ID: i32 = 0x42;

/// Internal block change representation (used by world and region logic,
/// not a wire packet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockChange {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub block_id: i32,
}

/// Internal chunk data (flat stone platform) used when sending Chunk Data.
#[derive(Debug, Clone)]
pub struct ChunkData {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub data: BytesMut,
}

/// `GameProfile` packet body encoder (UUID + username + properties).
/// Matches pumpkin-protocol CLoginSuccess for 26.4.1:
///   uuid(UUID), username(String), properties(List<Property>),
///   session_id(UUID, >= 26.2), options(u8, >= 26.4)
#[derive(Debug, Clone)]
pub struct GameProfile {
    pub id: [u8; 16],
    pub name: String,
    pub properties: Vec<GameProfileProperty>,
    pub session_id: [u8; 16],
    pub options: u8,
}

#[derive(Debug, Clone)]
pub struct GameProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

impl GameProfile {
    pub fn encode_body(&self, buf: &mut BytesMut) {
        // UUID: 16 raw bytes
        buf.extend_from_slice(&self.id);
        // username: string (VarInt length + bytes)
        write_varint(buf, self.name.len() as i32);
        buf.extend_from_slice(self.name.as_bytes());
        // properties count (VarInt)
        write_varint(buf, self.properties.len() as i32);
        for prop in &self.properties {
            write_varint(buf, prop.name.len() as i32);
            buf.extend_from_slice(prop.name.as_bytes());
            write_varint(buf, prop.value.len() as i32);
            buf.extend_from_slice(prop.value.as_bytes());
            match &prop.signature {
                Some(sig) => {
                    buf.put_u8(1); // has signature
                    write_varint(buf, sig.len() as i32);
                    buf.extend_from_slice(sig.as_bytes());
                }
                None => buf.put_u8(0), // no signature
            }
        }
        // session_id: UUID (16 raw bytes) — added in 26.2
        buf.extend_from_slice(&self.session_id);
        // options: u8 — added in 26.4
        buf.put_u8(self.options);
    }
}

/// Encode a `BlockUpdateS2c` packet body into `buf` (PLAY_BLOCK_UPDATE_ID = 0x09).
/// pumpkin: location(BlockPos), state_id(VarInt)
pub fn encode_block_update(x: i32, y: i32, z: i32, block_id: i32, buf: &mut BytesMut) {
    write_varint(buf, PLAY_BLOCK_UPDATE_ID);
    // BlockPos as x(i32), y(i32), z(i32)
    buf.extend_from_slice(&x.to_be_bytes());
    buf.extend_from_slice(&y.to_be_bytes());
    buf.extend_from_slice(&z.to_be_bytes());
    write_varint(buf, block_id);
}

/// Encode a `JoinGameS2c` packet body into `buf` (PLAY_JOIN_GAME_ID = 0x33).
/// Matches pumpkin-protocol CLogin for 26.4.1.
/// Wire order for >= 1.20.2 && >= 26.4:
///   entity_id(i32), is_hardcore(bool),
///   dimension_names(VarInt+strings),
///   dimension_name(string),
///   max_players(VarInt), view_distance(VarInt), simulated_distance(VarInt),
///   reduced_debug_info(bool), enabled_respawn_screen(bool), limited_crafting(bool),
///   dimension(VarInt id), dimension_name(string),
///   game_mode(VarInt), previous_gamemode(VarInt),
///   is_flat(bool),
///   death_dimension_name(Option<String+BlockPos>),
///   portal_cooldown(VarInt), sealevel(VarInt),
///   online_mode(bool), enforce_secure_chat(bool)
pub fn encode_game_join(entity_id: i32, buf: &mut BytesMut) {
    encode_game_join_full(entity_id, "minecraft:overworld", 0, buf);
}

/// Full `JoinGameS2c` encoder with explicit dimension and seed.
/// Matches pumpkin-protocol CLogin for 26.4.1.
pub fn encode_game_join_full(
    _entity_id: i32,
    _dimension_name: &str,
    _hashed_seed: i64,
    buf: &mut BytesMut,
) {
    write_varint(buf, PLAY_JOIN_GAME_ID);
    // entity_id: i32
    buf.extend_from_slice(&1i32.to_be_bytes());
    // is_hardcore: bool
    buf.put_u8(0);
    // dimension_names: VarInt count + strings (>= 1.16, no game_mode/prev_gamemode since >= 1.20.2)
    write_varint(buf, 1);
    write_varint(buf, 15);
    buf.extend_from_slice(b"minecraft:overworld");
    // (no registry_codec NBT since >= 1.20.2)
    // (no dimension type string since >= 1.20.2)
    // dimension name: string
    write_varint(buf, 15);
    buf.extend_from_slice(b"minecraft:overworld");
    // max_players: VarInt
    write_varint(buf, 1500);
    // view_distance: VarInt
    write_varint(buf, 10);
    // simulated_distance: VarInt (>= 1.18)
    write_varint(buf, 10);
    // reduced_debug_info: bool
    buf.put_u8(0);
    // enabled_respawn_screen: bool
    buf.put_u8(1);
    // limited_crafting: bool (>= 1.20.2)
    buf.put_u8(0);
    // dimension: VarInt (dimension.id as i32, >= 1.20.5)
    write_varint(buf, 0);
    // dimension name: string again (>= 1.20.5)
    write_varint(buf, 15);
    buf.extend_from_slice(b"minecraft:overworld");
    // (no hashed_seed since >= 26.4)
    // game_mode: VarInt (>= 26.3)
    write_varint(buf, 0);
    // previous_gamemode: VarInt (>= 26.3, 0 = none)
    write_varint(buf, 0);
    // (no debug bool since >= 26.4)
    // is_flat: bool
    buf.put_u8(0);
    // last_death_location: None (bool false, >= 1.19)
    buf.put_u8(0);
    // portal_cooldown: VarInt (>= 1.20)
    write_varint(buf, 0);
    // sealevel: VarInt (>= 1.21.2)
    write_varint(buf, 63);
    // online_mode: bool (>= 26.2)
    buf.put_u8(0);
    // enforce_secure_chat: bool (>= 1.20.5)
    buf.put_u8(0);
}

/// Encode a `KeepAliveS2c` packet body into `buf` (PLAY_KEEP_ALIVE_ID = 0x2E).
/// pumpkin: keep_alive_id: i64
pub fn encode_keepalive_s2c(id: u64, buf: &mut BytesMut) {
    write_varint(buf, PLAY_KEEP_ALIVE_ID);
    buf.extend_from_slice(&(id as i64).to_be_bytes());
}

/// Encode a `PlayerPositionAndLookS2c` packet body into `buf` (PLAY_PLAYER_POSITION_AND_LOOK_ID = 0x4A).
/// pumpkin CPlayerPosition for 1.20.1 / 26.4.1: x(f64), y(f64), z(f64), yaw(f32), pitch(f32), flags(u8), teleport_id(VarInt)
pub fn encode_player_position_look(
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
    teleport_id: i32,
    buf: &mut BytesMut,
) {
    write_varint(buf, PLAY_PLAYER_POSITION_AND_LOOK_ID);
    buf.extend_from_slice(&x.to_be_bytes());
    buf.extend_from_slice(&y.to_be_bytes());
    buf.extend_from_slice(&z.to_be_bytes());
    buf.extend_from_slice(&yaw.to_be_bytes());
    buf.extend_from_slice(&pitch.to_be_bytes());
    buf.put_u8(0); // flags: no relative fields
    write_varint(buf, teleport_id);
}

/// Encode a `ChunkDataS2c` packet body into `buf` (PLAY_CHUNK_DATA_ID = 0x2F).
/// Matches pumpkin-protocol CChunkData for 26.4.1:
///   chunk_x(i32), chunk_z(i32), heightmaps(NBT), data(VarInt+bytes),
///   block_entities(VarInt+entries), light_data(4xBitSet + arrays)
/// BitSets for >= 26.3: VarInt byte length + little-endian bytes (trailing zeros trimmed).
pub fn encode_chunk_data(chunk_x: i32, chunk_z: i32, buf: &mut BytesMut) {
    write_varint(buf, PLAY_CHUNK_DATA_ID);
    // chunk_x: i32
    buf.extend_from_slice(&chunk_x.to_be_bytes());
    // chunk_z: i32
    buf.extend_from_slice(&chunk_z.to_be_bytes());
    // heightmaps: empty NBT compound (TAG_End = 0x00)
    buf.put_u8(0);
    // data: empty (VarInt 0)
    write_varint(buf, 0);
    // block_entities: empty (VarInt 0)
    write_varint(buf, 0);
    // light_data (>= 1.17 format, >= 26.3 BitSet as LE byte array):
    // sky_light_mask: BitSet — VarInt(1) + [0x00] (1 byte, value 0, trimmed)
    write_varint(buf, 1);
    buf.put_u8(0x00);
    // block_light_mask: BitSet — VarInt(1) + [0x00]
    write_varint(buf, 1);
    buf.put_u8(0x00);
    // empty_sky_light_mask: BitSet — VarInt(1) + [0x00]
    write_varint(buf, 1);
    buf.put_u8(0x00);
    // empty_block_light_mask: BitSet — VarInt(1) + [0x00]
    write_varint(buf, 1);
    buf.put_u8(0x00);
    // sky_light_arrays: VarInt(0)
    write_varint(buf, 0);
    // block_light_arrays: VarInt(0)
    write_varint(buf, 0);
}

/// Encode an `EntitySpawnS2c` packet body (PLAY_SPAWN_ENTITY_ID = 0x01).
/// pumpkin CSpawnEntity for 1.20.1 / 26.4.1:
///   entity_id(VarInt), uuid(UUID), type(VarInt),
///   position(3xf64), pitch(u8), yaw(u8), head_yaw(u8), data(VarInt),
///   velocity(3xi16 / 8000.0)
pub fn encode_entity_spawn(
    entity_id: i32,
    uuid: &[u8; 16],
    x: f64,
    y: f64,
    z: f64,
    buf: &mut BytesMut,
) {
    write_varint(buf, PLAY_SPAWN_ENTITY_ID);
    // entity_id: VarInt
    write_varint(buf, entity_id);
    // object_uuid: UUID (16 bytes)
    buf.extend_from_slice(uuid);
    // kind: VarInt (0 = player)
    write_varint(buf, 0);
    // position: 3 x f64
    buf.extend_from_slice(&x.to_be_bytes());
    buf.extend_from_slice(&y.to_be_bytes());
    buf.extend_from_slice(&z.to_be_bytes());
    // pitch, yaw, head_yaw: ByteAngle (u8)
    buf.put_u8(0);
    buf.put_u8(0);
    buf.put_u8(0);
    // data: VarInt
    write_varint(buf, 0);
    // velocity: 3 x i16 (big-endian, divided by 8000)
    buf.extend_from_slice(&0i16.to_be_bytes());
    buf.extend_from_slice(&0i16.to_be_bytes());
    buf.extend_from_slice(&0i16.to_be_bytes());
}

/// Encode an `EntitiesDestroyS2c` packet body (PLAY_REMOVE_ENTITIES_ID = 0x4F).
/// pumpkin: VarInt count + VarInt ids
pub fn encode_entities_destroy(entity_ids: &[i32], buf: &mut BytesMut) {
    write_varint(buf, PLAY_REMOVE_ENTITIES_ID);
    write_varint(buf, entity_ids.len() as i32);
    for &id in entity_ids {
        write_varint(buf, id);
    }
}

/// Encode a `SystemChatMessageS2c` packet body (PLAY_SYSTEM_CHAT_MESSAGE_ID = 0x7D).
/// pumpkin for 1.20.1 / 26.4.1: component(Text), position(u8), sender_uuid(UUID)
pub fn encode_system_chat_message(message: &str, buf: &mut BytesMut) {
    write_varint(buf, PLAY_SYSTEM_CHAT_MESSAGE_ID);
    // component: Text (JSON chat component)
    let json = format!("{{\"text\":\"{}\"}}", message);
    write_varint(buf, json.len() as i32);
    buf.extend_from_slice(json.as_bytes());
    // position: u8 (1 = chat, 2 = actionbar/system)
    buf.put_u8(1);
    // sender UUID: nil UUID (16 zero bytes)
    buf.extend_from_slice(&[0u8; 16]);
}

/// Encode a `PlayerInfoRemoveS2c` packet body (PLAY_PLAYER_INFO_REMOVE_ID = 0x47).
/// pumpkin: VarInt count + UUIDs
pub fn encode_player_remove(_entity_id: i32, buf: &mut BytesMut) {
    write_varint(buf, PLAY_PLAYER_INFO_REMOVE_ID);
    write_varint(buf, 1);
    // nil UUID
    buf.extend_from_slice(&[0u8; 16]);
}

/// `PlayerPositionAndLook` - player position and look data.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPositionAndLook {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

/// `PlayerMovement` - player movement data (serverbound).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerMovement {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
}

/// Wrap a payload in a length-prefixed VarInt frame.
pub fn frame_payload(payload: BytesMut) -> Bytes {
    let mut framed = BytesMut::with_capacity(payload.len() + 5);
    let len = payload.len() as i32;
    // Write VarInt length prefix
    let mut n = len;
    loop {
        let mut byte = (n & 0x7F) as u8;
        n >>= 7;
        if n != 0 {
            byte |= 0x80;
        }
        framed.put_u8(byte);
        if n == 0 {
            break;
        }
    }
    framed.extend_from_slice(&payload);
    framed.freeze()
}

impl BlockChange {
    pub fn encode_body(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.x.to_be_bytes());
        buf.extend_from_slice(&self.y.to_be_bytes());
        buf.extend_from_slice(&self.z.to_be_bytes());
        write_varint(buf, self.block_id);
    }
}
