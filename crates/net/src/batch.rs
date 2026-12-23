//! Outbound packet batching: coalesce per connection, flush once per tick.

use bytes::Bytes;

/// Initial capacity of the per-connection outbound payload batch.
///
/// A busy player typically receives a handful of movement broadcasts plus
/// periodic KeepAlive/block updates per tick; 32 slots cover that burst
/// without reallocating the `Vec` during steady-state ticks.
pub const OUTBOUND_BATCH_CAPACITY: usize = 32;

/// Initial capacity of the reusable per-connection coalescing write buffer.
///
/// 16 KiB holds several ticks of batched movement/block-change frames and a
/// single `MapChunk` join payload before needing to grow. The buffer is
/// retained for the lifetime of the connection, so growth happens at most a
/// few times (join burst) and never shrinks.
pub const WRITE_BUFFER_INITIAL_CAPACITY: usize = 16 * 1024;

/// A batch of outbound payloads for a single connection.
#[derive(Default)]
pub struct OutboundBatch {
    pub payloads: Vec<Bytes>,
}

impl OutboundBatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, payload: Bytes) {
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
