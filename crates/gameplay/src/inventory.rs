//! Inventory/containers system.
//!
//! Manages player inventories and container sync (chests, furnaces, etc.)
//! with container open/close and slot-change packets.

#![warn(rust_2018_idioms)]

use beryllium_protocol_codec::packets::{
    PLAY_CONTAINER_CLOSE_ID, PLAY_CONTAINER_CONTENT_ID, PLAY_CONTAINER_OPEN_ID,
    PLAY_CONTAINER_SET_SLOT_ID,
};
use bytes::{BufMut, BytesMut};

/// A stack of items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack {
    pub item_id: u32,
    pub count: u32,
    pub metadata: u8,
}

impl Stack {
    pub fn new(item_id: u32, count: u32) -> Self {
        Self {
            item_id,
            count,
            metadata: 0,
        }
    }
}

/// Container type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerType {
    Player,
    Chest,
    Generic,
}

/// A container with slots.
#[derive(Debug, Clone)]
pub struct Container {
    pub id: i32,
    pub r#type: ContainerType,
    pub slots: Vec<Option<Stack>>,
    pub title: String,
}

impl Container {
    pub fn player(id: i32) -> Self {
        Self {
            id,
            r#type: ContainerType::Player,
            slots: vec![None; 36],
            title: "Inventory".to_string(),
        }
    }

    pub fn chest(id: i32) -> Self {
        Self {
            id,
            r#type: ContainerType::Chest,
            slots: vec![None; 27],
            title: "Chest".to_string(),
        }
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn get(&self, slot: usize) -> Option<&Stack> {
        self.slots.get(slot).and_then(|s| s.as_ref())
    }

    pub fn set(&mut self, slot: usize, stack: Option<Stack>) {
        if let Some(s) = self.slots.get_mut(slot) {
            *s = stack;
        }
    }
}

/// Tracks open containers per player connection.
#[derive(Debug, Clone, Default)]
pub struct ContainerManager {
    /// Next container ID to assign.
    pub next_id: i32,
    /// Currently open containers, keyed by container ID.
    open: std::collections::HashMap<i32, Container>,
}

impl ContainerManager {
    pub fn new() -> Self {
        Self {
            next_id: 0,
            open: std::collections::HashMap::new(),
        }
    }

    /// Open a container and return its ID.
    pub fn open(&mut self, container: Container) -> i32 {
        let id = self.next_id;
        self.next_id += 1;
        self.open.insert(id, container);
        id
    }

    /// Close a container by ID, returning it if it was open.
    pub fn close(&mut self, id: i32) -> Option<Container> {
        self.open.remove(&id)
    }

    /// Get a reference to an open container.
    pub fn get(&self, id: i32) -> Option<&Container> {
        self.open.get(&id)
    }

    /// Get a mutable reference to an open container.
    pub fn get_mut(&mut self, id: i32) -> Option<&mut Container> {
        self.open.get_mut(&id)
    }

    /// Number of open containers.
    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
}

// Container packet IDs (clientbound, Play state), 1.21.11 / protocol 774.
// Sourced from beryllium_protocol_codec::packets to stay in sync with the
// real protocol wire format.

/// Write a Minecraft string (VarInt length + UTF-8 bytes).
fn write_mc_string(buf: &mut BytesMut, s: &str) {
    crate_varint_write(buf, s.len() as i32);
    buf.extend_from_slice(s.as_bytes());
}

/// Write a VarInt.
fn crate_varint_write(buf: &mut BytesMut, value: i32) {
    let mut v = value as u32;
    loop {
        if (v & !0x7F) == 0 {
            buf.put_u8(v as u8);
            return;
        }
        buf.put_u8(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
}

/// Encode a Stack into a slot representation (item_id VarInt, count VarInt, metadata byte).
fn encode_stack(buf: &mut BytesMut, stack: &Option<Stack>) {
    match stack {
        Some(s) => {
            crate_varint_write(buf, s.item_id as i32);
            crate_varint_write(buf, s.count as i32);
            buf.put_u8(s.metadata);
        }
        None => {
            crate_varint_write(buf, -1); // empty slot
        }
    }
}

/// Encode Open Container packet (clientbound).
pub fn encode_container_open(container: &Container, window_title: &str) -> BytesMut {
    let mut buf = BytesMut::new();
    crate_varint_write(&mut buf, PLAY_CONTAINER_OPEN_ID);
    crate_varint_write(&mut buf, container.id);
    crate_varint_write(&mut buf, match container.r#type {
        ContainerType::Player => 0,
        ContainerType::Chest => 1,
        ContainerType::Generic => 2,
    });
    write_mc_string(&mut buf, window_title);
    crate_varint_write(&mut buf, container.slot_count() as i32);
    buf
}

/// Encode Close Container packet (clientbound).
pub fn encode_container_close(container_id: i32) -> BytesMut {
    let mut buf = BytesMut::new();
    crate_varint_write(&mut buf, PLAY_CONTAINER_CLOSE_ID);
    crate_varint_write(&mut buf, container_id);
    buf
}

/// Encode Set Container Content packet (clientbound): full slot sync.
pub fn encode_container_content(container_id: i32, container: &Container) -> BytesMut {
    let mut buf = BytesMut::new();
    crate_varint_write(&mut buf, PLAY_CONTAINER_CONTENT_ID);
    crate_varint_write(&mut buf, container_id);
    crate_varint_write(&mut buf, container.slots.len() as i32);
    for slot in &container.slots {
        encode_stack(&mut buf, slot);
    }
    buf
}

/// Encode Set Slot packet (clientbound): single slot update.
pub fn encode_container_set_slot(container_id: i32, slot: i32, stack: &Option<Stack>) -> BytesMut {
    let mut buf = BytesMut::new();
    crate_varint_write(&mut buf, PLAY_CONTAINER_SET_SLOT_ID);
    crate_varint_write(&mut buf, container_id);
    crate_varint_write(&mut buf, slot);
    encode_stack(&mut buf, stack);
    buf
}

/// Container click (serverbound): player clicked a slot in a container.
#[derive(Debug, Clone)]
pub struct ContainerClick {
    pub container_id: i32,
    pub slot: i32,
    pub button: i32,
    pub mode: i32,
    pub item: Option<Stack>,
}

impl ContainerClick {
    pub fn decode(payload: &mut &[u8]) -> Option<Self> {
        let container_id = crate_varint_read(payload)?;
        let slot = crate_varint_read(payload)?;
        let button = crate_varint_read(payload)?;
        let mode = crate_varint_read(payload)?;
        // Item: VarInt item_id (-1 = empty), VarInt count, byte metadata
        let item_id = crate_varint_read(payload)?;
        let item = if item_id == -1 {
            None
        } else {
            let count = crate_varint_read(payload)? as u32;
            let metadata = payload.first()?;
            *payload = &payload[1..];
            Some(Stack {
                item_id: item_id as u32,
                count,
                metadata: *metadata,
            })
        };
        Some(Self {
            container_id,
            slot,
            button,
            mode,
            item,
        })
    }
}

/// Read a VarInt from a byte slice.
fn crate_varint_read(buf: &mut &[u8]) -> Option<i32> {
    let mut result: i32 = 0;
    for i in 0..5 {
        let byte = buf.first()?;
        *buf = &buf[1..];
        result |= ((byte & 0x7F) as i32) << (7 * i);
        if (byte & 0x80) == 0 {
            return Some(result);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_container_has_36_slots() {
        let c = Container::player(0);
        assert_eq!(c.slot_count(), 36);
        assert!(c.slots.iter().all(|s| s.is_none()));
    }

    #[test]
    fn chest_container_has_27_slots() {
        let c = Container::chest(0);
        assert_eq!(c.slot_count(), 27);
    }

    #[test]
    fn container_manager_open_close() {
        let mut mgr = ContainerManager::new();
        let id = mgr.open(Container::player(0));
        assert_eq!(id, 0);
        assert_eq!(mgr.len(), 1);
        let closed = mgr.close(id);
        assert!(closed.is_some());
        assert_eq!(mgr.len(), 0);
    }

    #[test]
    fn encode_stack_roundtrip() {
        let mut buf = BytesMut::new();
        encode_stack(&mut buf, &Some(Stack::new(1, 64)));
        // VarInt(1) + VarInt(64) + u8(0) = 3 bytes
        assert_eq!(buf.len(), 3);

        let mut buf2 = BytesMut::new();
        encode_stack(&mut buf2, &None);
        // VarInt(-1) = 5 bytes (0xFF 0xFF 0xFF 0xFF 0x0F)
        assert_eq!(buf2.len(), 5);
    }

    #[test]
    fn container_open_packet() {
        let c = Container::chest(1);
        let buf = encode_container_open(&c, "Chest");
        // Parse back: packet_id(1) + container_id(1) + type(1) + title_len + title + slot_count(1)
        let mut body = &buf[..];
        let _pid = crate_varint_read(&mut body).unwrap();
        let cid = crate_varint_read(&mut body).unwrap();
        assert_eq!(cid, 1);
        let _ctype = crate_varint_read(&mut body).unwrap();
        let title_len = crate_varint_read(&mut body).unwrap() as usize;
        let title = std::str::from_utf8(body.get(..title_len).unwrap()).unwrap();
        assert_eq!(title, "Chest");
        body = body.get(title_len..).unwrap();
        let slot_count = crate_varint_read(&mut body).unwrap();
        assert_eq!(slot_count, 27);
    }

    #[test]
    fn container_click_decode() {
        let mut buf = BytesMut::new();
        crate_varint_write(&mut buf, beryllium_protocol_codec::packets::PLAY_CONTAINER_CLICK_ID);
        crate_varint_write(&mut buf, 0); // container_id
        crate_varint_write(&mut buf, 5); // slot
        crate_varint_write(&mut buf, 0); // button
        crate_varint_write(&mut buf, 1); // mode
        crate_varint_write(&mut buf, 1); // item_id = 1
        crate_varint_write(&mut buf, 64); // count
        buf.put_u8(0); // metadata
        let frame_payload = buf.freeze();

        let mut body = &frame_payload[..];
        let _pid = crate_varint_read(&mut body).unwrap(); // skip click packet id
        let click = ContainerClick::decode(&mut body).unwrap();
        assert_eq!(click.container_id, 0);
        assert_eq!(click.slot, 5);
        assert_eq!(click.mode, 1);
        let item = click.item.as_ref().unwrap();
        assert_eq!(item.item_id, 1);
        assert_eq!(item.count, 64);
    }
}
