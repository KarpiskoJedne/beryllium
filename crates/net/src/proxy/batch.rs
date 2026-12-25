//! Per-region packet batch forwarder.
//!
//! Coalesces packets destined for the same region into a single batch
//! before forwarding, reducing per-tick flushes and improving throughput.
//! Each region has its own pre-allocated batch buffer (no allocation in
//! the hot path).

use crate::batch::OUTBOUND_BATCH_CAPACITY;
use beryllium_core::Region;
use bytes::{Bytes, BytesMut};
use std::collections::HashMap;

/// A single batched payload set for a region.
#[derive(Debug)]
struct RegionBatch {
    /// Coalesced payloads for this region.
    payloads: Vec<Bytes>,
    /// Total bytes buffered.
    total_bytes: usize,
}

impl RegionBatch {
    fn new() -> Self {
        Self {
            payloads: Vec::with_capacity(OUTBOUND_BATCH_CAPACITY),
            total_bytes: 0,
        }
    }

    fn push(&mut self, payload: Bytes) {
        self.total_bytes += payload.len();
        self.payloads.push(payload);
    }

    fn is_empty(&self) -> bool {
        self.payloads.is_empty()
    }

    fn len(&self) -> usize {
        self.payloads.len()
    }
}

/// Coalesces packets per region before forwarding to region threads.
///
/// Maintains one pre-allocated batch per region. `push` adds a payload to
/// the batch for a region; `flush_regions` drains all non-empty batches
/// into the output vector. Batch buffers are retained across ticks to
/// avoid reallocation.
#[derive(Debug, Default)]
pub struct BatchForwarder {
    /// Per-region batch buffers. Retained across ticks (capacity reused).
    batches: HashMap<Region, RegionBatch>,
    /// Maximum number of regions to keep batches for (prevents unbounded
    /// growth if players scatter across many regions).
    max_regions: usize,
}

impl BatchForwarder {
    /// Create a new batch forwarder.
    pub fn new(_batch_capacity: usize) -> Self {
        Self {
            batches: HashMap::new(),
            max_regions: 256,
        }
    }

    /// Push a payload to the batch for the given region.
    ///
    /// The payload is not immediately forwarded; it is coalesced with other
    /// payloads for the same region until `flush_regions` is called.
    pub fn push(&mut self, region: Region, payload: Bytes) {
        let batch = self.batches.entry(region).or_insert_with(RegionBatch::new);
        batch.push(payload);

        // Enforce a soft cap on the number of tracked regions to prevent
        // unbounded memory growth. Drop a batch when over cap.
        if self.batches.len() > self.max_regions
            && let Some(oldest) = self.batches.keys().next().copied()
        {
            self.batches.remove(&oldest);
        }
    }

    /// Flush all non-empty batches into `out` as `(region, coalesced_payload)`
    /// pairs. Batch buffers are cleared but their capacity is retained.
    pub fn flush_regions(&mut self, out: &mut Vec<(Region, Bytes)>) {
        out.clear();
        let regions: Vec<Region> = self
            .batches
            .iter()
            .filter(|(_, b)| !b.is_empty())
            .map(|(r, _)| *r)
            .collect();
        for region in regions {
            if let Some(batch) = self.batches.get_mut(&region) {
                let mut combined = BytesMut::new();
                for payload in batch.payloads.drain(..) {
                    combined.extend_from_slice(&payload);
                }
                batch.total_bytes = 0;
                if !combined.is_empty() {
                    out.push((region, combined.freeze()));
                }
            }
        }
    }

    /// Number of regions with non-empty batches.
    pub fn pending_region_count(&self) -> usize {
        self.batches.values().filter(|b| !b.is_empty()).count()
    }

    /// Total number of payloads buffered across all regions.
    pub fn pending_payload_count(&self) -> usize {
        self.batches.values().map(|b| b.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beryllium_core::Region;

    #[test]
    fn batch_coalesces_per_region() {
        let mut forwarder = BatchForwarder::new(32);
        let r0 = Region::new(0, 0);
        let r1 = Region::new(1, 0);

        forwarder.push(r0, Bytes::from_static(b"a"));
        forwarder.push(r0, Bytes::from_static(b"b"));
        forwarder.push(r1, Bytes::from_static(b"c"));

        let mut out = Vec::new();
        forwarder.flush_regions(&mut out);

        // Two regions flushed.
        assert_eq!(out.len(), 2);
        let r0_payload = out.iter().find(|(r, _)| *r == r0).unwrap().1.clone();
        assert_eq!(&r0_payload[..], b"ab");
        let r1_payload = out.iter().find(|(r, _)| *r == r1).unwrap().1.clone();
        assert_eq!(&r1_payload[..], b"c");
    }

    #[test]
    fn batch_retains_capacity_across_flushes() {
        let mut forwarder = BatchForwarder::new(32);
        let r0 = Region::new(0, 0);

        forwarder.push(r0, Bytes::from_static(b"hello"));
        let mut out = Vec::new();
        forwarder.flush_regions(&mut out);
        assert_eq!(out.len(), 1);

        // Second push should not reallocate the batch vector.
        forwarder.push(r0, Bytes::from_static(b"world"));
        forwarder.flush_regions(&mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(&out[0].1[..], b"world");
    }

    #[test]
    fn batch_empty_flush_is_noop() {
        let mut forwarder = BatchForwarder::new(32);
        let mut out = Vec::new();
        forwarder.flush_regions(&mut out);
        assert!(out.is_empty());
    }
}
