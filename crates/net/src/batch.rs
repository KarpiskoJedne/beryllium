//! Outbound packet batching: coalesce per connection, flush once per tick.

use bytes::BytesMut;

/// A batch of outbound payloads for a single connection.
#[derive(Default)]
pub struct OutboundBatch {
    pub payloads: Vec<BytesMut>,
}

impl OutboundBatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, payload: BytesMut) {
        self.payloads.push(payload);
    }

    pub fn len(&self) -> usize {
        self.payloads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.payloads.is_empty()
    }

    pub fn clear(&mut self) {
        self.payloads.clear();
    }
}
