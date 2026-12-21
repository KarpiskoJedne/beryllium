//! Minimal per-region tick profiler (placeholder for Phase 7).

/// A snapshot of a single tick's timing for one region.
#[derive(Debug, Clone, Default)]
pub struct TickSnapshot {
    pub region_id: u64,
    pub tick_nanos: u64,
    pub entity_nanos: u64,
    pub chunk_nanos: u64,
    pub alloc_bytes: u64,
}

/// Profiler collects snapshots; wiring happens in Phase 7.
#[derive(Debug, Default)]
pub struct Profiler {
    snapshots: Vec<TickSnapshot>,
}

impl Profiler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, snapshot: TickSnapshot) {
        self.snapshots.push(snapshot);
    }

    pub fn snapshots(&self) -> &[TickSnapshot] {
        &self.snapshots
    }
}
