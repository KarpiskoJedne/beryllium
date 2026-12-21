//! Length-prefixed VarInt packet framing.

use bytes::{Buf, BufMut, BytesMut};

/// A single Minecraft packet frame (length prefix + payload).
#[derive(Debug, Clone)]
pub struct PacketFrame {
    pub payload: BytesMut,
}

impl PacketFrame {
    pub fn new(payload: BytesMut) -> Self {
        Self { payload }
    }

    pub fn len(&self) -> usize {
        self.payload.len()
    }

    pub fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }
}

/// Read a frame from a buffer, returning None if incomplete.
pub fn read_frame(buf: &mut BytesMut) -> Option<PacketFrame> {
    if buf.is_empty() {
        return None;
    }
    let (_value, consumed) = crate::varint::read_varint(buf).unwrap();
    if buf.len() < consumed {
        return None;
    }
    let length = crate::varint::read_varint(buf).unwrap().0 as usize;
    if buf.len() < consumed + length {
        return None;
    }
    buf.advance(consumed);
    let payload = buf.split_to(length);
    Some(PacketFrame::new(payload))
}

/// Write a frame into a buffer.
pub fn write_frame(buf: &mut impl BufMut, payload: &[u8]) {
    crate::varint::write_varint(buf, payload.len() as i32);
    buf.put_slice(payload);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;

    #[test]
    fn frame_roundtrip() {
        let payload = b"hello world";
        let mut out = BytesMut::new();
        write_frame(&mut out, payload);
        let mut mutable = BytesMut::from(&out[..]);
        let frame = read_frame(&mut mutable).unwrap();
        assert_eq!(&frame.payload[..], payload);
    }
}
