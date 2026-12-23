//! Per-region tick profiler and optional allocation-counting allocator.
//!
//! Hot-path recording writes into a pre-allocated ring buffer and only updates
//! plain counters, so `Profiler::record` never allocates. Percentiles are
//! refreshed into a reusable scratch buffer on demand (for example once per
//! second from the region thread) and cached for lock-free metric readers.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Default number of recent tick samples retained per region.
pub const DEFAULT_PROFILE_SAMPLES: usize = 512;

/// A snapshot of a single tick's timing and footprint for one region.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickSnapshot {
    /// Packed region grid coordinate (see `Region::packed_id`).
    pub region_id: u64,
    /// Total work time for this region tick.
    pub tick_nanos: u64,
    /// Time spent simulating entities during this tick.
    pub entity_nanos: u64,
    /// Time spent on chunk bookkeeping (dirty snapshots / LRU culling).
    pub chunk_nanos: u64,
    /// Heap bytes allocated on the owning thread during this tick.
    pub alloc_bytes: u64,
    /// Estimated resident bytes owned by this region (chunks + entities).
    pub ram_bytes: u64,
}

/// Cached aggregate view of a profiler's rolling window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProfileSummary {
    pub samples: usize,
    pub total_ticks: u64,
    pub avg_tick_nanos: u64,
    pub max_tick_nanos: u64,
    pub p95_tick_nanos: u64,
    pub p99_tick_nanos: u64,
    pub total_alloc_bytes: u64,
    pub ram_bytes: u64,
}

/// Fixed-capacity rolling tick profiler for a single region.
#[derive(Debug)]
pub struct Profiler {
    samples: Box<[TickSnapshot]>,
    scratch: Vec<u64>,
    next: usize,
    len: usize,
    total_ticks: u64,
    total_tick_nanos: u64,
    max_tick_nanos: u64,
    total_alloc_bytes: u64,
    last_ram_bytes: u64,
    cached_p95_tick_nanos: u64,
    cached_p99_tick_nanos: u64,
    started: Instant,
}

impl Profiler {
    /// Create a profiler with the default rolling window.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_PROFILE_SAMPLES)
    }

    /// Create a profiler whose ring retains at least `capacity` tick samples.
    ///
    /// The ring and percentile scratch buffer are allocated once here; all
    /// subsequent `record` calls are allocation-free.
    pub fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            samples: vec![TickSnapshot::default(); capacity].into_boxed_slice(),
            scratch: Vec::with_capacity(capacity),
            next: 0,
            len: 0,
            total_ticks: 0,
            total_tick_nanos: 0,
            max_tick_nanos: 0,
            total_alloc_bytes: 0,
            last_ram_bytes: 0,
            cached_p95_tick_nanos: 0,
            cached_p99_tick_nanos: 0,
            started: Instant::now(),
        }
    }

    /// Capacity of the rolling sample ring.
    pub fn capacity(&self) -> usize {
        self.samples.len()
    }

    /// Number of valid samples currently retained (up to `capacity`).
    pub fn sample_count(&self) -> usize {
        self.len
    }

    /// Record one tick snapshot without allocating.
    pub fn record(&mut self, snapshot: TickSnapshot) {
        let index = self.next;
        self.samples[index] = snapshot;
        self.next = (index + 1) % self.samples.len();
        if self.len < self.samples.len() {
            self.len += 1;
        }
        self.total_ticks = self.total_ticks.saturating_add(1);
        self.total_tick_nanos = self.total_tick_nanos.saturating_add(snapshot.tick_nanos);
        if snapshot.tick_nanos > self.max_tick_nanos {
            self.max_tick_nanos = snapshot.tick_nanos;
        }
        self.total_alloc_bytes = self.total_alloc_bytes.saturating_add(snapshot.alloc_bytes);
        self.last_ram_bytes = snapshot.ram_bytes;
    }

    /// Recompute rolling percentiles into the pre-allocated scratch buffer.
    ///
    /// Does not allocate; intended to be called periodically rather than on
    /// every tick.
    pub fn refresh_percentiles(&mut self) {
        self.scratch.clear();
        for sample in &self.samples[..self.len] {
            self.scratch.push(sample.tick_nanos);
        }
        self.scratch.sort_unstable();
        self.cached_p95_tick_nanos = percentile_sorted(&self.scratch, 95);
        self.cached_p99_tick_nanos = percentile_sorted(&self.scratch, 99);
    }

    /// Refresh percentiles and return a copy of the aggregate summary.
    pub fn summary(&mut self) -> ProfileSummary {
        self.refresh_percentiles();
        ProfileSummary {
            samples: self.len,
            total_ticks: self.total_ticks,
            avg_tick_nanos: self.avg_tick_nanos(),
            max_tick_nanos: self.max_tick_nanos,
            p95_tick_nanos: self.cached_p95_tick_nanos,
            p99_tick_nanos: self.cached_p99_tick_nanos,
            total_alloc_bytes: self.total_alloc_bytes,
            ram_bytes: self.last_ram_bytes,
        }
    }

    /// Retained rolling tick samples (ring order is not guaranteed after wrap).
    pub fn samples(&self) -> &[TickSnapshot] {
        &self.samples[..self.len]
    }

    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    pub fn total_tick_nanos(&self) -> u64 {
        self.total_tick_nanos
    }

    pub fn avg_tick_nanos(&self) -> u64 {
        self.total_tick_nanos
            .checked_div(self.total_ticks)
            .unwrap_or(0)
    }

    pub fn max_tick_nanos(&self) -> u64 {
        self.max_tick_nanos
    }

    /// Cached p95 from the last `refresh_percentiles` call.
    pub fn p95_tick_nanos(&self) -> u64 {
        self.cached_p95_tick_nanos
    }

    /// Cached p99 from the last `refresh_percentiles` call.
    pub fn p99_tick_nanos(&self) -> u64 {
        self.cached_p99_tick_nanos
    }

    pub fn total_alloc_bytes(&self) -> u64 {
        self.total_alloc_bytes
    }

    pub fn avg_alloc_bytes(&self) -> u64 {
        self.total_alloc_bytes
            .checked_div(self.total_ticks)
            .unwrap_or(0)
    }

    pub fn last_ram_bytes(&self) -> u64 {
        self.last_ram_bytes
    }

    /// Ticks recorded per wall-clock second since this profiler was created.
    pub fn tps(&self) -> f64 {
        let elapsed = self.started.elapsed().as_secs_f64();
        if elapsed > 0.0 {
            self.total_ticks as f64 / elapsed
        } else {
            0.0
        }
    }
}

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

/// Nearest-rank percentile over a non-empty sorted slice (`p` in 0..=100).
fn percentile_sorted(sorted: &[u64], percentile: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * percentile).div_ceil(100);
    let index = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted[index]
}

// ── Optional allocation counters ────────────────────────────────────────────
//
// `CountingAllocator` is a thin wrapper around the system allocator that can be
// installed with `#[global_allocator]` by the server binary or by tests. It
// tracks thread-local allocated bytes (for per-region tick deltas) plus global
// allocation counters. Reading the thread-local counter inside the allocator is
// const-initialized and never allocates itself.

thread_local! {
    static THREAD_ALLOCATED_BYTES: Cell<u64> = const { Cell::new(0) };
}

static GLOBAL_ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);
static GLOBAL_ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static GLOBAL_DEALLOCATIONS: AtomicU64 = AtomicU64::new(0);

#[inline]
fn record_allocation(size: usize) {
    let bytes = size as u64;
    let _ = THREAD_ALLOCATED_BYTES.try_with(|cell| cell.set(cell.get().wrapping_add(bytes)));
    GLOBAL_ALLOCATED_BYTES.fetch_add(bytes, Ordering::Relaxed);
    GLOBAL_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
}

/// Global allocator wrapper that records allocation activity.
///
/// Install it as the binary's `#[global_allocator]` to enable per-tick
/// allocation profiling. When not installed the counters and thread-local
/// allocation deltas simply remain zero.
#[derive(Debug, Clone, Copy, Default)]
pub struct CountingAllocator;

// SAFETY: every method forwards to `System` with the caller's valid layout and
// pointer, and only performs relaxed atomic / const-initialized thread-local
// bookkeeping on the side.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            record_allocation(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        GLOBAL_DEALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            record_allocation(new_size);
        }
        new_ptr
    }
}

/// Heap bytes allocated so far on the current thread.
///
/// Zero until `CountingAllocator` is installed as the global allocator.
pub fn thread_allocated_bytes() -> u64 {
    THREAD_ALLOCATED_BYTES.try_with(Cell::get).unwrap_or(0)
}

/// Heap bytes allocated on the current thread since `start` was sampled.
pub fn thread_allocated_since(start: u64) -> u64 {
    thread_allocated_bytes().wrapping_sub(start)
}

/// Total bytes allocated through `CountingAllocator` across all threads.
pub fn global_allocated_bytes() -> u64 {
    GLOBAL_ALLOCATED_BYTES.load(Ordering::Relaxed)
}

/// Total allocation calls observed by `CountingAllocator`.
pub fn global_allocations() -> u64 {
    GLOBAL_ALLOCATIONS.load(Ordering::Relaxed)
}

/// Total deallocation calls observed by `CountingAllocator`.
pub fn global_deallocations() -> u64 {
    GLOBAL_DEALLOCATIONS.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiler_aggregates_and_ring_wrap() {
        let mut profiler = Profiler::with_capacity(4);
        assert_eq!(profiler.capacity(), 4);
        for index in 1..=6u64 {
            profiler.record(TickSnapshot {
                region_id: 7,
                tick_nanos: index * 1_000,
                entity_nanos: index * 100,
                chunk_nanos: index * 10,
                alloc_bytes: index,
                ram_bytes: 1024,
            });
        }
        assert_eq!(profiler.sample_count(), 4);
        assert_eq!(profiler.total_ticks(), 6);
        assert_eq!(profiler.avg_tick_nanos(), 3_500);
        assert_eq!(profiler.max_tick_nanos(), 6_000);
        assert_eq!(profiler.total_alloc_bytes(), 21);
        assert_eq!(profiler.last_ram_bytes(), 1024);

        let summary = profiler.summary();
        assert_eq!(summary.samples, 4);
        assert_eq!(summary.p95_tick_nanos, 6_000);
        assert_eq!(summary.p99_tick_nanos, 6_000);
        assert_eq!(summary.ram_bytes, 1024);
    }

    #[test]
    fn profiler_percentiles_use_nearest_rank() {
        let mut sorted: Vec<u64> = (1..=100).collect();
        assert_eq!(percentile_sorted(&sorted, 50), 50);
        assert_eq!(percentile_sorted(&sorted, 95), 95);
        assert_eq!(percentile_sorted(&sorted, 99), 99);
        sorted.clear();
        assert_eq!(percentile_sorted(&sorted, 99), 0);
    }

    #[test]
    fn recording_profiler_does_not_allocate() {
        let mut profiler = Profiler::with_capacity(8);
        profiler.refresh_percentiles();
        let before = thread_allocated_bytes();
        for index in 0..8 {
            profiler.record(TickSnapshot {
                region_id: 1,
                tick_nanos: 50_000 + index,
                ..TickSnapshot::default()
            });
        }
        profiler.refresh_percentiles();
        let allocated = thread_allocated_since(before);
        assert_eq!(
            allocated, 0,
            "profiler record/refresh allocated {allocated} bytes"
        );
    }
}
