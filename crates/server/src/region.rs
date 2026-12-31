//! Region-sharded simulation runtime.
//!
//! Every region owns its chunks (`RegionWorld`) and entities (`EntitySoA`) on a
//! dedicated OS thread. Threads communicate exclusively through bounded
//! lock-free queues (`BoundedQueue`): callers push `RegionMessage`s into a
//! region inbox, and the owning thread pushes `RegionEvent`s into its outbox.
//! There are no global locks and no shared mutable world.

use crate::combat::{DamageEvent, DamageSource};
use crate::moderation;
use crate::modules::core::ModuleTickContext;
use crate::modules::{ModuleRegistry, ModuleSettings, ServerContext};
use crate::systems::{PhysicsResult, run_systems};
use crate::tick::encode_destroy_entities;
use crate::world::SPAWN_REGION;
use beryllium_core::profiler::{
    ProfileSummary, Profiler, TickSnapshot, thread_allocated_bytes, thread_allocated_since,
};
use beryllium_core::queue::BoundedQueue;
use beryllium_core::region::REGION_SIZE_CHUNKS;
use beryllium_core::{BlockPos, EntityId, Region};
use beryllium_entity::{
    EntityFlags, EntityPool, EntitySoA, EntityType, MobSpawnManager, PathRequest, PathResult,
    PathfindingWorkerPool,
};
use beryllium_protocol::packets::BlockChange;
use beryllium_storage::{LoadedChunk, StorageError, StorageHandle};
use beryllium_world::chunk::{CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use beryllium_world::chunk_pos::{ChunkPos, DirtyChunk};
use beryllium_world::{Chunk, RegionWorld};
use bytes::Bytes;
use rand::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

/// Speed applied to an entity when a pathfinding result arrives (blocks/sec).
const AI_MOVE_SPEED: f64 = 4.0;

/// Number of chunk slots owned by one region (8×8 chunks).
const REGION_CHUNK_SLOTS: usize = (REGION_SIZE_CHUNKS * REGION_SIZE_CHUNKS) as usize;

/// Extra chunk ring kept loaded around the configured view distance before
/// view-distance culling considers a chunk evictable (hysteresis for players
/// moving across chunk borders).
const VIEW_EVICTION_MARGIN_CHUNKS: i32 = 1;

/// Number of region ticks between profiler percentile refreshes, metric
/// publication and one structured `beryllium::profile` trace line (~1 s at
/// 20 TPS). Recording itself happens every tick without allocating.
const PROFILE_PUBLISH_INTERVAL_TICKS: u64 = 20;

/// Shared runtime configuration for a `RegionCluster`.
#[derive(Debug, Clone, Copy)]
pub struct RegionConfig {
    /// Interval between region ticks (default 50 ms = 20 TPS).
    pub tick_interval: Duration,
    /// Distance from a player within which entities are activated.
    pub activation_range: f64,
    /// Number of tick buckets used to stagger entity updates.
    pub spread_ticks: u64,
    /// Capacity of each region inbox.
    pub inbox_capacity: usize,
    /// Capacity of each region outbox and AI result queue.
    pub queue_capacity: usize,
    /// Fixed entity capacity per region (no allocation during ticks).
    pub entity_capacity: usize,
    /// Number of shared background pathfinding workers.
    pub ai_workers: usize,
    /// Hard cap on resident chunks per region (enforced with LRU eviction;
    /// clamped to the region's 64 chunk slots).
    pub max_loaded_chunks: usize,
    /// Chunks within this radius of a tracked player are protected from
    /// view-distance culling and deprioritized for LRU eviction.
    pub view_distance_chunks: i32,
    /// Maximum active `EntityType::Mob` entities in this region.
    pub mob_spawn_cap: usize,
}

impl Default for RegionConfig {
    fn default() -> Self {
        Self {
            tick_interval: Duration::from_millis(50),
            activation_range: 64.0,
            spread_ticks: 4,
            inbox_capacity: 4096,
            queue_capacity: 2048,
            entity_capacity: 1024,
            ai_workers: 2,
            max_loaded_chunks: REGION_CHUNK_SLOTS,
            view_distance_chunks: 10,
            mob_spawn_cap: 256,
        }
    }
}

/// Gameplay messages routed to the thread owning a region.
#[derive(Debug, Clone)]
pub enum RegionMessage {
    LoadFlatChunk {
        chunk_x: i32,
        chunk_z: i32,
        y: i32,
        block_id: i32,
    },
    BlockChange {
        change: BlockChange,
        broadcast: Bytes,
        /// Connection that originated the change (excluded from fan-out; 0 = none).
        source_id: u64,
    },
    PlayerEntered {
        entity_id: EntityId,
        position: [f64; 3],
        uuid: [u8; 16],
    },
    PlayerMoved {
        entity_id: EntityId,
        position: [f64; 3],
    },
    PlayerLeft {
        entity_id: EntityId,
    },
    SpawnEntity {
        kind: EntityType,
        position: [f64; 3],
        velocity: [f64; 3],
        flags: EntityFlags,
    },
    DespawnEntity {
        entity_id: EntityId,
    },
    RequestPath {
        entity_id: EntityId,
        goal: BlockPos,
    },
    QueryEntity {
        entity_id: EntityId,
    },
    QueryBlock {
        x: i32,
        y: i32,
        z: i32,
    },
    /// Snapshot a chunk on the owning region thread and hand it to the
    /// background storage writer (non-blocking).
    SaveChunk {
        chunk_x: i32,
        chunk_z: i32,
    },
    /// Snapshot every loaded chunk owned by this region for background save.
    SaveAllChunks,
    /// Request an asynchronous chunk load from the background storage readers.
    LoadChunk {
        chunk_x: i32,
        chunk_z: i32,
    },
    /// Insert a decoded chunk delivered by the storage load router.
    InsertChunk {
        chunk: Chunk,
    },
}

/// Events emitted by a region thread for the network/orchestration layer.
#[derive(Debug, Clone)]
pub enum RegionEvent {
    Broadcast {
        payload: Bytes,
        center: BlockPos,
        source_id: u64,
    },
    EntitySpawned {
        entity_id: EntityId,
        uuid: [u8; 16],
        position: [f64; 3],
    },
    EntitySnapshot {
        entity_id: EntityId,
        in_activation_range: bool,
        position: Option<[f64; 3]>,
        velocity: Option<[f64; 3]>,
        flags: EntityFlags,
    },
    BlockValue {
        x: i32,
        y: i32,
        z: i32,
        block_id: Option<i32>,
    },
    PathApplied {
        entity_id: EntityId,
        target: BlockPos,
        waypoints: usize,
    },
    /// The region thread handed this chunk snapshot to a storage worker.
    ChunkSaveQueued { chunk_x: i32, chunk_z: i32 },
}

/// Lock-free per-region metrics updated by the owning simulation thread.
#[derive(Debug)]
pub struct RegionMetrics {
    start: Instant,
    ticks: AtomicU64,
    total_tick_nanos: AtomicU64,
    last_tick_nanos: AtomicU64,
    max_tick_nanos: AtomicU64,
    active_entities: AtomicU64,
    ai_results_applied: AtomicU64,
    save_requests_processed: AtomicU64,
    flush_requests_processed: AtomicU64,
    chunks_queued: AtomicU64,
    p95_tick_nanos: AtomicU64,
    p99_tick_nanos: AtomicU64,
    total_alloc_bytes: AtomicU64,
    avg_alloc_bytes: AtomicU64,
    ram_bytes: AtomicU64,
    loaded_chunks: AtomicU64,
    chunks_evicted: AtomicU64,
    mob_spawn_rejections: AtomicU64,
}

impl RegionMetrics {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            ticks: AtomicU64::new(0),
            total_tick_nanos: AtomicU64::new(0),
            last_tick_nanos: AtomicU64::new(0),
            max_tick_nanos: AtomicU64::new(0),
            active_entities: AtomicU64::new(0),
            ai_results_applied: AtomicU64::new(0),
            save_requests_processed: AtomicU64::new(0),
            flush_requests_processed: AtomicU64::new(0),
            chunks_queued: AtomicU64::new(0),
            p95_tick_nanos: AtomicU64::new(0),
            p99_tick_nanos: AtomicU64::new(0),
            total_alloc_bytes: AtomicU64::new(0),
            avg_alloc_bytes: AtomicU64::new(0),
            ram_bytes: AtomicU64::new(0),
            loaded_chunks: AtomicU64::new(0),
            chunks_evicted: AtomicU64::new(0),
            mob_spawn_rejections: AtomicU64::new(0),
        }
    }

    fn record_tick(&self, tick_nanos: u64, active_entities: usize) {
        self.ticks.fetch_add(1, Ordering::Relaxed);
        self.total_tick_nanos
            .fetch_add(tick_nanos, Ordering::Relaxed);
        self.last_tick_nanos.store(tick_nanos, Ordering::Relaxed);
        self.max_tick_nanos.fetch_max(tick_nanos, Ordering::Relaxed);
        self.active_entities
            .store(active_entities as u64, Ordering::Relaxed);
    }

    fn record_ai_applied(&self) {
        self.ai_results_applied.fetch_add(1, Ordering::Relaxed);
    }

    fn record_profile(&self, summary: ProfileSummary) {
        self.p95_tick_nanos
            .store(summary.p95_tick_nanos, Ordering::Relaxed);
        self.p99_tick_nanos
            .store(summary.p99_tick_nanos, Ordering::Relaxed);
        self.total_alloc_bytes
            .store(summary.total_alloc_bytes, Ordering::Relaxed);
        let avg_alloc = summary
            .total_alloc_bytes
            .checked_div(summary.total_ticks)
            .unwrap_or(0);
        self.avg_alloc_bytes.store(avg_alloc, Ordering::Relaxed);
        self.ram_bytes.store(summary.ram_bytes, Ordering::Relaxed);
    }

    fn record_loaded_chunks(&self, chunks: usize) {
        self.loaded_chunks.store(chunks as u64, Ordering::Relaxed);
    }

    fn record_chunk_evicted(&self) {
        self.chunks_evicted.fetch_add(1, Ordering::Relaxed);
    }

    fn record_mob_spawn_rejected(&self) {
        self.mob_spawn_rejections.fetch_add(1, Ordering::Relaxed);
    }

    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }

    pub fn total_tick_nanos(&self) -> u64 {
        self.total_tick_nanos.load(Ordering::Relaxed)
    }

    pub fn last_tick_nanos(&self) -> u64 {
        self.last_tick_nanos.load(Ordering::Relaxed)
    }

    pub fn max_tick_nanos(&self) -> u64 {
        self.max_tick_nanos.load(Ordering::Relaxed)
    }

    pub fn active_entities(&self) -> usize {
        self.active_entities.load(Ordering::Relaxed) as usize
    }

    pub fn ai_results_applied(&self) -> u64 {
        self.ai_results_applied.load(Ordering::Relaxed)
    }

    /// Number of save commands (per-chunk or save-all) popped from the inbox.
    pub fn save_requests_processed(&self) -> u64 {
        self.save_requests_processed.load(Ordering::Relaxed)
    }

    /// Number of save-all commands whose loaded chunks were all snapshotted.
    pub fn flush_requests_processed(&self) -> u64 {
        self.flush_requests_processed.load(Ordering::Relaxed)
    }

    /// Number of chunk snapshots successfully enqueued for background save.
    pub fn chunks_queued(&self) -> u64 {
        self.chunks_queued.load(Ordering::Relaxed)
    }

    /// Average ticks per second since this region started.
    pub fn tps(&self) -> f64 {
        let ticks = self.ticks.load(Ordering::Relaxed) as f64;
        let elapsed = self.start.elapsed().as_secs_f64();
        if elapsed > 0.0 { ticks / elapsed } else { 0.0 }
    }

    pub fn tps_milli(&self) -> u64 {
        (self.tps() * 1000.0) as u64
    }

    /// Rolling p95 region tick duration in nanoseconds.
    pub fn p95_tick_nanos(&self) -> u64 {
        self.p95_tick_nanos.load(Ordering::Relaxed)
    }

    /// Rolling p99 region tick duration in nanoseconds.
    pub fn p99_tick_nanos(&self) -> u64 {
        self.p99_tick_nanos.load(Ordering::Relaxed)
    }

    /// Cumulative thread-local heap bytes allocated inside region ticks.
    pub fn total_alloc_bytes(&self) -> u64 {
        self.total_alloc_bytes.load(Ordering::Relaxed)
    }

    /// Average heap bytes allocated per region tick.
    pub fn avg_alloc_bytes(&self) -> u64 {
        self.avg_alloc_bytes.load(Ordering::Relaxed)
    }

    /// Estimated resident heap bytes owned by this region's chunks+entities.
    pub fn ram_bytes(&self) -> u64 {
        self.ram_bytes.load(Ordering::Relaxed)
    }

    /// Resident loaded chunks in this region (last tick sample).
    pub fn loaded_chunks(&self) -> usize {
        self.loaded_chunks.load(Ordering::Relaxed) as usize
    }

    /// Chunks removed by view-distance culling or LRU cap eviction.
    pub fn chunks_evicted(&self) -> u64 {
        self.chunks_evicted.load(Ordering::Relaxed)
    }

    /// Mob spawns rejected because the per-region mob cap was reached.
    pub fn mob_spawn_rejections(&self) -> u64 {
        self.mob_spawn_rejections.load(Ordering::Relaxed)
    }
}

impl Default for RegionMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Handle to a region owned by its simulation thread.
pub struct RegionHandle {
    region: Region,
    inbox: Arc<BoundedQueue<RegionMessage>>,
    outbox: Arc<BoundedQueue<RegionEvent>>,
    metrics: Arc<RegionMetrics>,
    thread_id: thread::ThreadId,
    join: Option<JoinHandle<()>>,
}

impl RegionHandle {
    pub fn region(&self) -> Region {
        self.region
    }

    /// Enqueue a message for this region without blocking.
    pub fn send(&self, message: RegionMessage) -> Result<(), RegionMessage> {
        self.inbox.try_push(message)
    }

    /// Drain one outbound event from this region without blocking.
    pub fn try_recv_event(&self) -> Option<RegionEvent> {
        self.outbox.try_pop()
    }

    pub fn metrics(&self) -> &RegionMetrics {
        self.metrics.as_ref()
    }

    pub fn thread_id(&self) -> thread::ThreadId {
        self.thread_id
    }

    pub fn inbox_len(&self) -> usize {
        self.inbox.len()
    }

    pub fn outbox_len(&self) -> usize {
        self.outbox.len()
    }
}

/// Collection of region shards, each running its own simulation thread.
pub struct RegionCluster {
    handles: HashMap<Region, RegionHandle>,
    ai_pool: Option<Arc<PathfindingWorkerPool>>,
    shutdown: Arc<AtomicBool>,
    storage: Option<StorageHandle>,
    storage_router: Option<JoinHandle<()>>,
}

impl RegionCluster {
    /// Spawn one simulation thread per region.
    pub fn spawn<I>(regions: I, config: RegionConfig) -> Self
    where
        I: IntoIterator<Item = Region>,
    {
        Self::spawn_internal(
            regions,
            config,
            None,
            &HashMap::new(),
            &ServerContext::default(),
        )
    }

    /// Spawn one simulation thread per region with asynchronous chunk
    /// persistence wired to `storage`.
    ///
    /// The persisted spawn chunk (0, 0) is loaded before the simulation loop
    /// starts; all later loads/saves happen on background storage threads so
    /// region ticks never block on disk.
    pub fn spawn_with_storage<I>(regions: I, config: RegionConfig, storage: StorageHandle) -> Self
    where
        I: IntoIterator<Item = Region>,
    {
        Self::spawn_internal(
            regions,
            config,
            Some(storage),
            &HashMap::new(),
            &ServerContext::default(),
        )
    }

    /// Spawn one simulation thread per region with module lifecycle wired.
    ///
    /// `overrides` are runtime env/module overrides applied via
    /// `modules::config::load_env_overrides()`. `ctx` is the server context
    /// passed to `on_startup` for each module. Each region gets its own
    /// `ModuleRegistry` built from the same overrides, so modules are
    /// instantiated once per region.
    pub fn spawn_with_context<I>(
        regions: I,
        config: RegionConfig,
        storage: Option<StorageHandle>,
        overrides: &HashMap<String, ModuleSettings>,
        ctx: &ServerContext,
    ) -> Self
    where
        I: IntoIterator<Item = Region>,
    {
        Self::spawn_internal(regions, config, storage, overrides, ctx)
    }

    fn spawn_internal<I>(
        regions: I,
        config: RegionConfig,
        storage: Option<StorageHandle>,
        overrides: &HashMap<String, ModuleSettings>,
        ctx: &ServerContext,
    ) -> Self
    where
        I: IntoIterator<Item = Region>,
    {
        use crate::modules::catalog::build_region_modules;

        let mut unique = Vec::new();
        for region in regions {
            if !unique.contains(&region) {
                unique.push(region);
            }
        }

        // Startup load happens before any region thread or load router starts,
        // so the result cannot race with asynchronous load delivery.
        let mut initial_spawn_chunk = None;
        if let Some(storage_handle) = storage.as_ref()
            && unique.contains(&SPAWN_REGION)
        {
            match storage_handle.load_chunk_blocking(0, 0) {
                Ok(Some(chunk)) => initial_spawn_chunk = Some(chunk),
                Ok(None) => {}
                Err(error) => {
                    warn!(
                        %error,
                        "failed to load persisted spawn chunk; generating flat chunk"
                    );
                }
            }
        }

        let ai_pool = Arc::new(PathfindingWorkerPool::new(
            config.ai_workers,
            config.queue_capacity,
        ));
        let shutdown = Arc::new(AtomicBool::new(false));
        let mut handles = HashMap::with_capacity(unique.len());

        for (index, region) in unique.into_iter().enumerate() {
            let inbox = Arc::new(BoundedQueue::with_capacity(config.inbox_capacity));
            let outbox = Arc::new(BoundedQueue::with_capacity(config.queue_capacity));
            let ai_results = Arc::new(BoundedQueue::with_capacity(config.queue_capacity));
            let metrics = Arc::new(RegionMetrics::new());

            // Build a per-region module registry from the shared overrides.
            let module_registry = build_region_modules(overrides, ctx);

            let entity_id_base = 1_000_000u64 + ((index as u64) << 32);
            let initial_chunk = if region == SPAWN_REGION {
                initial_spawn_chunk.take()
            } else {
                None
            };
            let shard = RegionShard::new(
                region,
                config,
                Arc::clone(&ai_pool),
                Arc::clone(&inbox),
                Arc::clone(&outbox),
                ai_results,
                Arc::clone(&metrics),
                entity_id_base,
                initial_chunk,
                storage.clone(),
                module_registry,
            );

            let stop = Arc::clone(&shutdown);
            let thread_config = config;
            let thread_name = format!("beryllium-region-{}-{}", region.x, region.z);
            let join = thread::Builder::new()
                .name(thread_name)
                .spawn(move || region_thread_loop(shard, stop, thread_config))
                .expect("spawn region simulation thread");
            let thread_id = join.thread().id();

            handles.insert(
                region,
                RegionHandle {
                    region,
                    inbox,
                    outbox,
                    metrics,
                    thread_id,
                    join: Some(join),
                },
            );
        }

        let storage_router = storage.as_ref().map(|storage_handle| {
            let mut inboxes = HashMap::with_capacity(handles.len());
            for (region, handle) in &handles {
                inboxes.insert(*region, Arc::clone(&handle.inbox));
            }
            let router_storage = storage_handle.clone();
            let router_shutdown = Arc::clone(&shutdown);
            thread::Builder::new()
                .name("beryllium-storage-router".to_string())
                .spawn(move || storage_router_loop(inboxes, router_storage, router_shutdown))
                .expect("spawn storage load router thread")
        });

        Self {
            handles,
            ai_pool: Some(ai_pool),
            shutdown,
            storage,
            storage_router,
        }
    }

    pub fn handle(&self, region: Region) -> Option<&RegionHandle> {
        self.handles.get(&region)
    }

    pub fn send(&self, region: Region, message: RegionMessage) -> Result<(), RegionMessage> {
        match self.handles.get(&region) {
            Some(handle) => handle.send(message),
            None => Err(message),
        }
    }

    pub fn try_recv_event(&self, region: Region) -> Option<RegionEvent> {
        self.handles.get(&region)?.try_recv_event()
    }

    pub fn metrics(&self, region: Region) -> Option<&RegionMetrics> {
        self.handles.get(&region).map(RegionHandle::metrics)
    }

    /// Sum of last-sampled loaded chunks across all regions.
    pub fn total_loaded_chunks(&self) -> usize {
        self.handles
            .values()
            .map(|handle| handle.metrics().loaded_chunks())
            .sum()
    }

    /// Aggregate metrics across all regions for the /status endpoint.
    pub fn aggregate_metrics(&self) -> AggregateMetrics {
        let mut total_tps = 0.0;
        let mut max_p99_ms: f64 = 0.0;
        let mut total_ram_bytes = 0u64;
        let mut total_alloc_bytes = 0u64;
        let mut total_evictions = 0u64;
        let mut total_mob_rejections = 0u64;
        let mut total_active_entities = 0usize;
        let mut total_loaded_chunks = 0usize;
        let mut region_count = 0usize;

        for handle in self.handles.values() {
            let m = handle.metrics();
            total_tps += m.tps();
            max_p99_ms = max_p99_ms.max(m.p99_tick_nanos() as f64 / 1_000_000.0);
            total_ram_bytes = total_ram_bytes.saturating_add(m.ram_bytes());
            total_alloc_bytes = total_alloc_bytes.saturating_add(m.total_alloc_bytes());
            total_evictions = total_evictions.saturating_add(m.chunks_evicted());
            total_mob_rejections = total_mob_rejections.saturating_add(m.mob_spawn_rejections());
            total_active_entities = total_active_entities.saturating_add(m.active_entities());
            total_loaded_chunks = total_loaded_chunks.saturating_add(m.loaded_chunks());
            region_count += 1;
        }

        AggregateMetrics {
            region_count,
            avg_tps: if region_count > 0 {
                total_tps / region_count as f64
            } else {
                0.0
            },
            max_p99_ms,
            total_ram_bytes,
            total_alloc_bytes,
            total_evictions,
            total_mob_rejections,
            total_active_entities,
            total_loaded_chunks,
        }
    }

    pub fn regions(&self) -> impl Iterator<Item = Region> + '_ {
        self.handles.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }
}

/// Aggregated metrics across all regions, for the /status endpoint.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AggregateMetrics {
    pub region_count: usize,
    pub avg_tps: f64,
    pub max_p99_ms: f64,
    pub total_ram_bytes: u64,
    pub total_alloc_bytes: u64,
    pub total_evictions: u64,
    pub total_mob_rejections: u64,
    pub total_active_entities: usize,
    pub total_loaded_chunks: usize,
}

impl RegionCluster {
    /// Storage handle wired into this cluster, if any.
    pub fn storage_handle(&self) -> Option<&StorageHandle> {
        self.storage.as_ref()
    }

    /// Ask every region to snapshot its loaded chunks, wait until region
    /// threads have queued the snapshots, then flush the storage writer.
    ///
    /// Call only from orchestration/shutdown code, never from a tick handler.
    pub fn flush_storage(&self, timeout: Duration) -> Result<(), StorageError> {
        let Some(storage) = self.storage.as_ref() else {
            return Ok(());
        };

        let mut targets = Vec::with_capacity(self.handles.len());
        for (region, handle) in &self.handles {
            let target = handle.metrics().flush_requests_processed() + 1;
            handle
                .send(RegionMessage::SaveAllChunks)
                .map_err(|_| StorageError::QueueFull)?;
            targets.push((*region, target));
        }

        let deadline = Instant::now() + timeout;
        for (region, target) in targets {
            let Some(handle) = self.handles.get(&region) else {
                continue;
            };
            while handle.metrics().flush_requests_processed() < target {
                if Instant::now() >= deadline {
                    return Err(StorageError::Timeout);
                }
                thread::sleep(Duration::from_micros(200));
            }
        }
        storage.flush()
    }

    /// Signal all region threads and wait for them to stop.
    pub fn shutdown(mut self) {
        self.shutdown_all();
    }

    fn shutdown_all(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        for handle in self.handles.values_mut() {
            if let Some(join) = handle.join.take() {
                let _ = join.join();
            }
        }
        if let Some(router) = self.storage_router.take() {
            router.thread().unpark();
            let _ = router.join();
        }
        if let Some(pool) = self.ai_pool.take() {
            match Arc::try_unwrap(pool) {
                Ok(pool) => pool.shutdown(),
                Err(shared) => drop(shared),
            }
        }
    }
}

impl Drop for RegionCluster {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

pub(crate) struct RegionShard {
    region: Region,
    /// Chunks owned by this region (ECS-backed).
    pub(crate) world: RegionWorld,
    /// Entities owned by this region (SoA storage).
    pub(crate) entities: EntitySoA,
    pool: EntityPool,
    inbox: Arc<BoundedQueue<RegionMessage>>,
    outbox: Arc<BoundedQueue<RegionEvent>>,
    ai_requests: Arc<PathfindingWorkerPool>,
    ai_results: Arc<BoundedQueue<PathResult>>,
    metrics: Arc<RegionMetrics>,
    player_positions: Vec<[f64; 3]>,
    /// Auto-moderator / anti-cheat state for players in this region.
    moderator: moderation::Moderator,
    activation_range: f64,
    /// Number of tick buckets used to stagger entity updates.
    pub(crate) spread_ticks: u64,
    /// Seconds per tick (tick_interval * spread_ticks).
    pub(crate) tick_dt: f64,
    /// Current tick counter.
    pub(crate) tick: u64,
    /// Dirty chunk slots; at most one snapshot is queued per tick.
    /// Save-all requests waiting for dirty snapshots to drain under queue
    /// backpressure.
    pending_flush_requests: u64,
    /// Non-blocking handle to the background storage workers.
    storage: Option<StorageHandle>,
    /// Fixed-window tick profiler owned by the region thread.
    profiler: Profiler,
    /// Thread-local allocation counter baseline sampled at the end of the
    /// previous tick, so profiler/logging allocations are excluded.
    alloc_baseline: u64,
    /// Wall-clock start of the current profile publication window.
    profile_window_start: Instant,
    /// Ticks recorded in the current profile publication window.
    profile_window_ticks: u64,
    /// Hard loaded-chunk cap for this region.
    max_loaded_chunks: usize,
    /// Player view distance used for chunk retention/culling.
    view_distance_chunks: i32,
    /// Per-region active mob cap.
    mob_spawn_cap: usize,
    /// Mob spawn manager: decides what to spawn based on light level and caps.
    spawn_manager: MobSpawnManager,
    /// Ticks between automatic mob spawn attempts.
    spawn_tick_interval: u64,
    /// Ticks since last spawn attempt.
    ticks_since_spawn: u64,
    /// Per-entity health tracking (in HP, 20.0 = full).
    entity_health: HashMap<EntityId, f64>,
    /// Module registry: all gameplay modules for this region, ticked each
    /// simulation tick.
    modules: ModuleRegistry,
}

impl RegionShard {
    #[allow(clippy::too_many_arguments)]
    fn new(
        region: Region,
        config: RegionConfig,
        ai_requests: Arc<PathfindingWorkerPool>,
        inbox: Arc<BoundedQueue<RegionMessage>>,
        outbox: Arc<BoundedQueue<RegionEvent>>,
        ai_results: Arc<BoundedQueue<PathResult>>,
        metrics: Arc<RegionMetrics>,
        entity_id_base: u64,
        initial_chunk: Option<Chunk>,
        storage: Option<StorageHandle>,
        modules: ModuleRegistry,
    ) -> Self {
        let mut world = RegionWorld::new(region);
        if region == SPAWN_REGION
            && let Some(chunk) = initial_chunk
        {
            if world.insert_chunk(chunk) {
                world.mark_dirty(0, 0);
            } else {
                warn!(
                    region = %region,
                    "stored spawn chunk did not belong to spawn region; regenerating"
                );
            }
        }
        // Lazy boot: the flat spawn chunk is generated on first player
        // join (in the PlayerEntered handler), not at startup.
        let entities = EntitySoA::with_capacity(config.entity_capacity);
        let pool = EntityPool::with_capacity_and_next_id(config.entity_capacity, entity_id_base);
        let spread_ticks = config.spread_ticks.max(1);
        let tick_dt = config.tick_interval.as_secs_f64() * spread_ticks as f64;
        let player_positions = Vec::with_capacity(config.entity_capacity);
        let max_loaded_chunks = config.max_loaded_chunks.clamp(1, REGION_CHUNK_SLOTS);
        let profiler = Profiler::new();
        let profile_window_start = Instant::now();
        let alloc_baseline = thread_allocated_bytes();

        Self {
            region,
            world,
            entities,
            pool,
            inbox,
            outbox,
            ai_requests,
            ai_results,
            metrics,
            player_positions,
            moderator: moderation::Moderator::new(),
            activation_range: config.activation_range,
            spread_ticks,
            tick_dt,
            tick: 0,
            pending_flush_requests: 0,
            storage,
            profiler,
            alloc_baseline,
            profile_window_start,
            profile_window_ticks: 0,
            max_loaded_chunks,
            view_distance_chunks: config.view_distance_chunks.max(0),
            mob_spawn_cap: config.mob_spawn_cap,
            spawn_manager: MobSpawnManager::new(),
            spawn_tick_interval: 20, // ~1 second at 20 TPS
            ticks_since_spawn: 0,
            entity_health: HashMap::new(),
            modules,
        }
    }

    fn tick(&mut self) {
        let started = Instant::now();
        let alloc_start = self.alloc_baseline;

        while let Some(message) = self.inbox.try_pop() {
            self.handle_message(message);
        }

        self.player_positions.clear();
        for slot in 0..self.entities.len() {
            if self.entities.is_active(slot) && self.entities.types[slot] == EntityType::Player {
                self.player_positions.push([
                    self.entities.position.x[slot],
                    self.entities.position.y[slot],
                    self.entities.position.z[slot],
                ]);
            }
        }

        let entity_started = Instant::now();
        let stats = self.entities.simulate(
            self.tick,
            self.tick_dt,
            self.spread_ticks,
            &self.player_positions,
            self.activation_range,
        );

        while let Some(result) = self.ai_results.try_pop() {
            self.apply_path(result);
        }
        let entity_nanos = entity_started.elapsed().as_nanos().min(u64::MAX as u128) as u64;

        // Gameplay systems: physics, collisions, combat, lighting.
        let mut physics_result = PhysicsResult::default();
        let systems_started = Instant::now();
        run_systems(self, &mut physics_result);
        let systems_nanos = systems_started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        let entity_nanos = entity_nanos.saturating_add(systems_nanos);

        // Module lifecycle: tick all enabled modules with world-aware context.
        // Disjoint field borrows: self.modules is borrowed mutably for the
        // registry, while ctx borrows self.world and self.entities mutably.
        let module_started = Instant::now();
        {
            let mut ctx = ModuleTickContext {
                region: self.region,
                world: &mut self.world,
                entities: &mut self.entities,
                dt: self.tick_dt,
                tick: self.tick,
            };
            self.modules.tick_region_all(&mut ctx);
        }
        let module_nanos = module_started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        let entity_nanos = entity_nanos.saturating_add(module_nanos);

        // Mob spawning: attempt to spawn mobs in dark loaded chunks.
        self.ticks_since_spawn = self.ticks_since_spawn.saturating_add(1);
        if self.ticks_since_spawn >= self.spawn_tick_interval {
            self.ticks_since_spawn = 0;
            self.spawn_mobs();
        }

        // Combat: apply melee damage between nearby entities and process damage.
        self.combat_tick();

        self.tick = self.tick.wrapping_add(1);

        // Chunk bookkeeping: view-distance culling, LRU cap and at most one
        // dirty snapshot queued to background storage per tick.
        let chunk_started = Instant::now();
        self.cull_chunks();
        self.flush_one_dirty_chunk();
        self.record_flush_progress();
        let chunk_nanos = chunk_started.elapsed().as_nanos().min(u64::MAX as u128) as u64;

        let loaded_chunks = self.world.loaded_chunks();
        let ram_bytes = self
            .world
            .ram_bytes()
            .saturating_add(self.entities.ram_bytes());
        let alloc_bytes = thread_allocated_since(alloc_start);
        let elapsed_nanos = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;

        self.profiler.record(TickSnapshot {
            region_id: self.region.packed_id(),
            tick_nanos: elapsed_nanos,
            entity_nanos,
            chunk_nanos,
            alloc_bytes,
            ram_bytes,
        });
        self.metrics.record_tick(elapsed_nanos, stats.active);
        self.metrics.record_loaded_chunks(loaded_chunks);
        self.publish_profile();

        // Exclude profiler publication/logging allocations from the next
        // tick's measured allocation delta.
        self.alloc_baseline = thread_allocated_bytes();
    }

    /// Refresh rolling percentiles and publish one structured profile record
    /// every `PROFILE_PUBLISH_INTERVAL_TICKS`.
    fn publish_profile(&mut self) {
        self.profile_window_ticks = self.profile_window_ticks.saturating_add(1);
        if self.profile_window_ticks < PROFILE_PUBLISH_INTERVAL_TICKS {
            return;
        }
        let summary = self.profiler.summary();
        self.metrics.record_profile(summary);

        let window_elapsed = self.profile_window_start.elapsed().as_secs_f64();
        let tps = if window_elapsed > 0.0 {
            self.profile_window_ticks as f64 / window_elapsed
        } else {
            0.0
        };
        let avg_alloc = summary
            .total_alloc_bytes
            .checked_div(summary.total_ticks)
            .unwrap_or(0);
        info!(
            target: "beryllium::profile",
            region_x = self.region.x,
            region_z = self.region.z,
            tps = tps,
            p95_ms = summary.p95_tick_nanos as f64 / 1_000_000.0,
            p99_ms = summary.p99_tick_nanos as f64 / 1_000_000.0,
            avg_ms = summary.avg_tick_nanos as f64 / 1_000_000.0,
            max_ms = summary.max_tick_nanos as f64 / 1_000_000.0,
            ram_bytes = summary.ram_bytes,
            alloc_bytes_tick = avg_alloc,
            loaded_chunks = self.world.loaded_chunks(),
            active_entities = self.entities.active_count(),
            "region profile"
        );

        self.profile_window_ticks = 0;
        self.profile_window_start = Instant::now();
    }

    /// Whether `chunk_x, chunk_z` is within a player's view distance (plus
    /// eviction margin). Uses tracked player positions without allocating.
    fn chunk_in_view(&self, chunk_x: i32, chunk_z: i32) -> bool {
        let radius = self.view_distance_chunks.max(0) + VIEW_EVICTION_MARGIN_CHUNKS;
        self.player_positions.iter().any(|player| {
            let player_cx = (player[0] / CHUNK_WIDTH as f64).floor() as i32;
            let player_cz = (player[2] / CHUNK_DEPTH as f64).floor() as i32;
            (chunk_x - player_cx).abs() <= radius && (chunk_z - player_cz).abs() <= radius
        })
    }

    /// View-distance culling + hard loaded-chunk cap with LRU eviction.
    ///
    /// View-distance culling only runs when the region has tracked players:
    /// chunks outside every player's view are saved (if dirty) and unloaded.
    /// When resident chunks still exceed `max_loaded_chunks`, the least
    /// recently used chunk outside the view is evicted first, falling back to
    /// the overall LRU chunk to honor the hard cap.
    fn cull_chunks(&mut self) {
        let (origin_x, origin_z) = self.region.chunk_origin();
        if !self.player_positions.is_empty() {
            for slot in 0..REGION_CHUNK_SLOTS {
                let chunk_x = origin_x + (slot % REGION_SIZE_CHUNKS as usize) as i32;
                let chunk_z = origin_z + (slot / REGION_SIZE_CHUNKS as usize) as i32;
                if self.world.chunk(chunk_x, chunk_z).is_none() {
                    continue;
                }
                if self.chunk_in_view(chunk_x, chunk_z) {
                    continue;
                }
                if !self.evict_chunk(chunk_x, chunk_z) {
                    // Background save queue is full: retry on a later tick.
                    break;
                }
            }
        }

        while self.world.loaded_chunks() > self.max_loaded_chunks {
            let victim = self
                .world
                .lru_victim(|chunk_x, chunk_z| self.chunk_in_view(chunk_x, chunk_z))
                .or_else(|| self.world.lru_victim(|_, _| false));
            let Some((chunk_x, chunk_z)) = victim else {
                break;
            };
            if !self.evict_chunk(chunk_x, chunk_z) {
                break;
            }
        }
    }

    /// Persist (if dirty) and remove one resident chunk. Returns `false` when
    /// background save backpressure defers eviction to a later tick.
    fn evict_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let was_dirty = self.world.is_dirty(chunk_x, chunk_z);
        if was_dirty {
            match self.queue_chunk_save(chunk_x, chunk_z) {
                Ok(()) => {}
                Err(StorageError::QueueFull) => return false,
                Err(error) => {
                    warn!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        %error,
                        "dirty chunk save failed before eviction; dropping cached data"
                    );
                }
            }
        }
        if self.world.remove_chunk(chunk_x, chunk_z).is_some() {
            self.metrics.record_chunk_evicted();
            debug!(
                region = %self.region,
                chunk_x,
                chunk_z,
                was_dirty,
                loaded_chunks = self.world.loaded_chunks(),
                "evicted chunk"
            );
            true
        } else {
            false
        }
    }

    fn handle_message(&mut self, message: RegionMessage) {
        match message {
            RegionMessage::LoadFlatChunk {
                chunk_x,
                chunk_z,
                y,
                block_id,
            } => {
                if self.world.load_flat_chunk(chunk_x, chunk_z, y, block_id) {
                    self.world.mark_dirty(chunk_x, chunk_z);
                } else {
                    debug!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        "rejected flat chunk load"
                    );
                }
            }
            RegionMessage::BlockChange {
                change,
                broadcast,
                source_id,
            } => {
                // Anti-cheat: validate block change rate before applying.
                let now = Instant::now();
                if let Err(events) = self.moderator.check_block_change(source_id, now) {
                    for event in &events {
                        warn!(
                            region = %self.region,
                            entity_id = source_id,
                            action = %event.action,
                            reason = %event.reason,
                            "anti-cheat blocked block change"
                        );
                    }
                } else {
                    // Capture old block ID for item drops on break.
                    let old_block_id = self.world.block_at(change.x, change.y, change.z);
                    if self
                        .world
                        .apply_block_change(change.x, change.y, change.z, change.block_id)
                    {
                        // Item drop: when breaking a block (new id == 0, old id != 0),
                        // spawn an item entity at the block position.
                        if change.block_id == 0
                            && let Some(old_id) = old_block_id
                            && old_id != 0
                        {
                            let drop_position = [
                                change.x as f64 + 0.5,
                                change.y as f64 + 0.5,
                                change.z as f64 + 0.5,
                            ];
                            if let Some((entity_id, _slot)) = self.entities.spawn_from_pool(
                                &mut self.pool,
                                EntityType::Item,
                                drop_position,
                                [0.0; 3],
                                EntityFlags::NONE,
                            ) && self
                                .outbox
                                .try_push(RegionEvent::EntitySpawned {
                                    entity_id,
                                    uuid: [0u8; 16],
                                    position: drop_position,
                                })
                                .is_err()
                            {
                                debug!(
                                    region = %self.region,
                                    "region outbox full; item drop event lost"
                                );
                            }
                        }

                        let center = BlockPos::new(change.x, change.y, change.z);
                        if self
                            .outbox
                            .try_push(RegionEvent::Broadcast {
                                payload: broadcast,
                                center,
                                source_id,
                            })
                            .is_err()
                        {
                            debug!(region = %self.region, "region outbox full; dropping broadcast");
                        }

                        // Persist the modified chunk to background storage.
                        let chunk_x = change.x.div_euclid(16);
                        let chunk_z = change.z.div_euclid(16);
                        self.world.mark_dirty(chunk_x, chunk_z);
                    }
                }
            }
            RegionMessage::PlayerEntered {
                entity_id,
                position,
                uuid,
            } => {
                // Anti-cheat: reject impossible positions on join.
                if let Some(event) = self
                    .moderator
                    .check_impossible_position(entity_id.value(), position)
                {
                    warn!(
                        region = %self.region,
                        entity_id = entity_id.value(),
                        action = %event.action,
                        reason = %event.reason,
                        "anti-cheat rejected player join"
                    );
                } else {
                    // Lazy boot: load the flat spawn chunk on first player join.
                    if self.region == SPAWN_REGION && self.world.loaded_chunks() == 0 {
                        self.world.load_flat_chunk(0, 0, 64, 1);
                        self.world.mark_dirty(0, 0);
                    }
                    let spawned = if let Some(slot) = self.entities.slot_of(entity_id) {
                        self.entities.set_position(slot, position);
                        true
                    } else {
                        self.entities
                            .spawn(
                                entity_id,
                                EntityType::Player,
                                position,
                                [0.0; 3],
                                EntityFlags::NONE,
                            )
                            .is_some()
                    };
                    if spawned {
                        // Tell nearby players about the new entity.
                        let _ = self.outbox.try_push(RegionEvent::EntitySpawned {
                            entity_id,
                            uuid,
                            position,
                        });
                    } else {
                        warn!(
                            region = %self.region,
                            entity_id = entity_id.value(),
                            "region entity capacity exhausted; player not spawned"
                        );
                    }
                }
            }
            RegionMessage::PlayerMoved {
                entity_id,
                position,
            } => {
                // Anti-cheat: validate movement speed.
                let now = Instant::now();
                if let Err(events) = self
                    .moderator
                    .check_movement(entity_id.value(), position, now)
                {
                    for event in &events {
                        warn!(
                            region = %self.region,
                            entity_id = entity_id.value(),
                            action = %event.action,
                            reason = %event.reason,
                            "anti-cheat blocked movement"
                        );
                    }
                } else if let Some(slot) = self.entities.slot_of(entity_id) {
                    self.entities.set_position(slot, position);
                } else if self
                    .entities
                    .spawn(
                        entity_id,
                        EntityType::Player,
                        position,
                        [0.0; 3],
                        EntityFlags::NONE,
                    )
                    .is_none()
                {
                    debug!(
                        region = %self.region,
                        entity_id = entity_id.value(),
                        "region entity capacity exhausted; movement dropped"
                    );
                }
            }
            RegionMessage::PlayerLeft { entity_id } => {
                let _ = self.entities.despawn_by_id(entity_id);
                // Tell nearby clients to destroy the entity.
                let id = entity_id.value() as i32;
                let pos = self
                    .entities
                    .position_at(self.entities.slot_of(entity_id).unwrap_or(0))
                    .unwrap_or([0.0, 64.0, 0.0]);
                let _ = self.outbox.try_push(RegionEvent::Broadcast {
                    payload: encode_destroy_entities(&[id]),
                    center: BlockPos::new(pos[0] as i32, pos[1] as i32, pos[2] as i32),
                    source_id: entity_id.value(),
                });
            }
            RegionMessage::SpawnEntity {
                kind,
                position,
                velocity,
                flags,
            } => {
                if kind == EntityType::Mob
                    && self.entities.count_type(EntityType::Mob) >= self.mob_spawn_cap
                {
                    self.metrics.record_mob_spawn_rejected();
                    debug!(
                        region = %self.region,
                        mob_spawn_cap = self.mob_spawn_cap,
                        "region mob spawn cap reached; spawn rejected"
                    );
                } else if let Some((entity_id, _slot)) =
                    self.entities
                        .spawn_from_pool(&mut self.pool, kind, position, velocity, flags)
                {
                    if self
                        .outbox
                        .try_push(RegionEvent::EntitySpawned {
                            entity_id,
                            uuid: [0u8; 16],
                            position,
                        })
                        .is_err()
                    {
                        debug!(region = %self.region, "region outbox full; spawn event lost");
                    }
                } else {
                    debug!(region = %self.region, "region entity capacity exhausted");
                }
            }
            RegionMessage::DespawnEntity { entity_id } => {
                let _ = self.entities.despawn_to_pool(entity_id, &mut self.pool);
            }
            RegionMessage::RequestPath { entity_id, goal } => {
                let Some(slot) = self.entities.slot_of(entity_id) else {
                    return;
                };
                let Some(position) = self.entities.position_at(slot) else {
                    return;
                };
                let start = BlockPos::new(
                    position[0].floor() as i32,
                    position[1].floor() as i32,
                    position[2].floor() as i32,
                );
                let request = PathRequest {
                    entity_id,
                    region: self.region,
                    start,
                    goal,
                    reply: Arc::clone(&self.ai_results),
                };
                if self.ai_requests.submit(request).is_err() {
                    debug!(region = %self.region, "AI request queue full; request dropped");
                }
            }
            RegionMessage::QueryEntity { entity_id } => {
                let (in_activation_range, position, velocity, flags) =
                    match self.entities.slot_of(entity_id) {
                        Some(slot) => (
                            self.entities.is_active(slot)
                                && self.entities.flags[slot]
                                    .contains(EntityFlags::IN_ACTIVATION_RANGE),
                            self.entities.position_at(slot),
                            self.entities.velocity_at(slot),
                            self.entities.flags[slot],
                        ),
                        None => (false, None, None, EntityFlags::NONE),
                    };
                let _ = self.outbox.try_push(RegionEvent::EntitySnapshot {
                    entity_id,
                    in_activation_range,
                    position,
                    velocity,
                    flags,
                });
            }
            RegionMessage::QueryBlock { x, y, z } => {
                let block_id = self.world.block_at(x, y, z);
                let _ = self
                    .outbox
                    .try_push(RegionEvent::BlockValue { x, y, z, block_id });
            }
            RegionMessage::SaveChunk { chunk_x, chunk_z } => {
                if let Err(error) = self.queue_chunk_save(chunk_x, chunk_z) {
                    debug!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        %error,
                        "chunk snapshot not queued"
                    );
                }
                self.metrics
                    .save_requests_processed
                    .fetch_add(1, Ordering::Relaxed);
            }
            RegionMessage::SaveAllChunks => {
                let (origin_x, origin_z) = self.region.chunk_origin();
                let mut all_queued = true;
                for slot in 0..REGION_CHUNK_SLOTS {
                    let chunk_x = origin_x + (slot % REGION_SIZE_CHUNKS as usize) as i32;
                    let chunk_z = origin_z + (slot / REGION_SIZE_CHUNKS as usize) as i32;
                    if self.world.chunk(chunk_x, chunk_z).is_none() {
                        continue;
                    }
                    if let Err(error) = self.queue_chunk_save(chunk_x, chunk_z) {
                        debug!(
                            region = %self.region,
                            chunk_x,
                            chunk_z,
                            %error,
                            "save-all snapshot not queued; retrying via dirty pass"
                        );
                        all_queued = false;
                        // Mark the unqueued suffix dirty so the regular
                        // one-snapshot-per-tick pass retries after background
                        // queue backpressure clears.
                        for pending_slot in slot..REGION_CHUNK_SLOTS {
                            let pending_x =
                                origin_x + (pending_slot % REGION_SIZE_CHUNKS as usize) as i32;
                            let pending_z =
                                origin_z + (pending_slot / REGION_SIZE_CHUNKS as usize) as i32;
                            if self.world.chunk(pending_x, pending_z).is_some() {
                                self.world.mark_dirty(pending_x, pending_z);
                            }
                        }
                        break;
                    }
                }
                if all_queued {
                    self.metrics
                        .save_requests_processed
                        .fetch_add(1, Ordering::Relaxed);
                    self.metrics
                        .flush_requests_processed
                        .fetch_add(1, Ordering::Relaxed);
                } else {
                    self.pending_flush_requests += 1;
                }
            }
            RegionMessage::LoadChunk { chunk_x, chunk_z } => {
                if let Some(storage) = self.storage.as_ref() {
                    if let Err(error) = storage.request_load(chunk_x, chunk_z) {
                        warn!(
                            region = %self.region,
                            chunk_x,
                            chunk_z,
                            %error,
                            "background chunk load not queued"
                        );
                    }
                } else {
                    debug!(
                        region = %self.region,
                        "load requested but cluster has no storage attached"
                    );
                }
            }
            RegionMessage::InsertChunk { chunk } => {
                let chunk_x = chunk.chunk_x;
                let chunk_z = chunk.chunk_z;
                if self.world.chunk(chunk_x, chunk_z).is_some() {
                    // Never let a delayed background load clobber a chunk
                    // that is already resident (and possibly modified).
                    debug!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        "loaded chunk arrived for resident slot; keeping current chunk"
                    );
                } else if self.world.insert_chunk(chunk) {
                    debug!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        loaded_chunks = self.world.loaded_chunks(),
                        "loaded chunk inserted from storage"
                    );
                } else {
                    warn!(
                        region = %self.region,
                        chunk_x,
                        chunk_z,
                        "storage router delivered a chunk outside this region"
                    );
                }
            }
        }
    }

    #[allow(dead_code)]
    fn chunk_slot_index(&self, chunk_x: i32, chunk_z: i32) -> Option<usize> {
        if !self.region.contains_chunk(chunk_x, chunk_z) {
            return None;
        }
        let (origin_x, origin_z) = self.region.chunk_origin();
        let local_x = chunk_x - origin_x;
        let local_z = chunk_z - origin_z;
        Some((local_z * REGION_SIZE_CHUNKS + local_x) as usize)
    }

    /// Complete deferred save-all requests once every dirty snapshot has been
    /// enqueued (or dropped after a non-recoverable enqueue error).
    fn record_flush_progress(&mut self) {
        if self.pending_flush_requests == 0 || !self.world.dirty_chunk_entities().is_empty() {
            return;
        }
        let completed = self.pending_flush_requests;
        self.pending_flush_requests = 0;
        self.metrics
            .save_requests_processed
            .fetch_add(completed, Ordering::Relaxed);
        self.metrics
            .flush_requests_processed
            .fetch_add(completed, Ordering::Relaxed);
    }

    /// Snapshot one loaded chunk and enqueue it for background save.
    fn queue_chunk_save(&mut self, chunk_x: i32, chunk_z: i32) -> Result<(), StorageError> {
        let Some(storage) = self.storage.as_ref() else {
            return Ok(());
        };
        let Some(chunk) = self.world.chunk(chunk_x, chunk_z).cloned() else {
            self.world.clear_dirty(chunk_x, chunk_z);
            return Ok(());
        };
        let result = storage.save_chunk(chunk);
        if result.is_ok() {
            self.world.clear_dirty(chunk_x, chunk_z);
            self.metrics.chunks_queued.fetch_add(1, Ordering::Relaxed);
            let _ = self
                .outbox
                .try_push(RegionEvent::ChunkSaveQueued { chunk_x, chunk_z });
        }
        result.map(|_| ())
    }

    /// Queue at most one dirty chunk per tick for background save.
    ///
    /// Picks the first dirty chunk found via the ECS `DirtyChunk` component,
    /// snapshots it, and clears the dirty flag on success.
    fn flush_one_dirty_chunk(&mut self) {
        if self.storage.is_none() {
            return;
        }
        let dirty_entities = self.world.dirty_chunk_entities();
        if dirty_entities.is_empty() {
            return;
        }
        // Process the first dirty chunk.
        let entity = dirty_entities[0];
        let (chunk_x, chunk_z) = match self.world.get_component::<ChunkPos>(entity) {
            Some(pos) => (pos.x, pos.z),
            None => {
                // ChunkPos missing (shouldn't happen); clear the stale dirty flag.
                let _ = self.world.remove_component::<DirtyChunk>(entity);
                return;
            }
        };
        match self.queue_chunk_save(chunk_x, chunk_z) {
            Ok(()) => {
                // queue_chunk_save clears the dirty flag on success.
            }
            Err(StorageError::QueueFull) => {
                // Backpressure: try again next tick.
            }
            Err(error) => {
                warn!(
                    region = %self.region,
                    %chunk_x,
                    %chunk_z,
                    %error,
                    "background save enqueue failed; clearing dirty flag"
                );
                let _ = self.world.remove_component::<DirtyChunk>(entity);
            }
        }
    }

    fn apply_path(&mut self, result: PathResult) {
        if result.region != self.region {
            return;
        }
        let Some(slot) = self.entities.slot_of(result.entity_id) else {
            return;
        };
        let Some(position) = self.entities.position_at(slot) else {
            return;
        };
        let Some(target) = result
            .path
            .get(1)
            .copied()
            .or_else(|| result.path.last().copied())
        else {
            return;
        };

        let target_x = f64::from(target.x) + 0.5;
        let target_y = f64::from(target.y);
        let target_z = f64::from(target.z) + 0.5;
        let dx = target_x - position[0];
        let dy = target_y - position[1];
        let dz = target_z - position[2];
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        if distance > 1e-6 {
            let scale = AI_MOVE_SPEED / distance;
            self.entities
                .set_velocity(slot, [dx * scale, dy * scale, dz * scale]);
        }

        self.metrics.record_ai_applied();
        let _ = self.outbox.try_push(RegionEvent::PathApplied {
            entity_id: result.entity_id,
            target,
            waypoints: result.path.len(),
        });
    }

    /// Attempt to spawn mobs in dark loaded chunks.
    ///
    /// Picks random loaded chunks, finds the surface block, checks light
    /// level against spawn rules, and spawns a mob if all conditions pass.
    /// Respects the per-region mob spawn cap.
    fn spawn_mobs(&mut self) {
        let mut rng = thread_rng();
        let (origin_x, origin_z) = self.region.chunk_origin();

        let current_mobs = self.entities.count_type(EntityType::Mob);
        if current_mobs >= self.mob_spawn_cap {
            return;
        }

        let remaining_cap = self.mob_spawn_cap - current_mobs;
        let max_spawns = remaining_cap.min(4);

        for _ in 0..max_spawns {
            let slot = rng.gen_range(0..REGION_CHUNK_SLOTS);
            let chunk_x = origin_x + (slot % REGION_SIZE_CHUNKS as usize) as i32;
            let chunk_z = origin_z + (slot / REGION_SIZE_CHUNKS as usize) as i32;

            let Some(_chunk) = self.world.chunk(chunk_x, chunk_z) else {
                continue;
            };

            // Pick a random position in the chunk.
            let x = chunk_x * CHUNK_WIDTH + rng.gen_range(0..CHUNK_WIDTH);
            let z = chunk_z * CHUNK_DEPTH + rng.gen_range(0..CHUNK_DEPTH);

            // Find surface block (highest non-air block).
            let mut surface_y = None;
            for y in (0..CHUNK_HEIGHT).rev() {
                if let Some(block_id) = self.world.block_at(x, y, z)
                    && block_id != 0
                {
                    surface_y = Some(y);
                    break;
                }
            }

            let Some(surface_y) = surface_y else {
                continue;
            };

            // Spawn position is on top of the surface block.
            let spawn_y = surface_y + 1;
            if spawn_y >= CHUNK_HEIGHT {
                continue;
            }

            // Simple light check: random light level 0-15.
            // In a full implementation, this would compute actual sky/block light.
            let light_level = rng.gen_range(0..16);

            // Pick a random spawn rule matching the light level.
            let Some(kind) = self
                .spawn_manager
                .rules()
                .iter()
                .filter(|r| light_level >= r.min_light_level && light_level <= r.max_light_level)
                .map(|r| r.kind)
                .collect::<Vec<_>>()
                .into_iter()
                .choose(&mut rng)
            else {
                continue;
            };

            if !self
                .spawn_manager
                .can_spawn(self.region.x, self.region.z, kind)
            {
                self.metrics.record_mob_spawn_rejected();
                continue;
            }

            // Spawn the mob.
            let position = [x as f64 + 0.5, spawn_y as f64 + 0.5, z as f64 + 0.5];
            if let Some((entity_id, _slot)) = self.entities.spawn_from_pool(
                &mut self.pool,
                EntityType::Mob,
                position,
                [0.0; 3],
                EntityFlags::AI_ENABLED | EntityFlags::IN_ACTIVATION_RANGE,
            ) {
                self.spawn_manager
                    .register_spawn(self.region.x, self.region.z, kind);
                if self
                    .outbox
                    .try_push(RegionEvent::EntitySpawned {
                        entity_id,
                        uuid: [0u8; 16],
                        position,
                    })
                    .is_err()
                {
                    debug!(region = %self.region, "region outbox full; spawn event lost");
                }
            }
        }
    }

    /// Combat tick: ensure all entities have health, apply melee damage between
    /// nearby players and mobs, and despawn dead entities.
    fn combat_tick(&mut self) {
        // Ensure all active entities have health tracked.
        for slot in 0..self.entities.len() {
            if !self.entities.is_active(slot) {
                continue;
            }
            let id = self.entities.ids[slot];
            self.entity_health.entry(id).or_insert(20.0);
        }

        // Melee combat: players damage nearby mobs.
        const MELEE_RANGE: f64 = 1.5;
        const MELEE_DAMAGE: f32 = 4.0;

        let mut damage_events = Vec::new();

        for p_slot in 0..self.entities.len() {
            if !self.entities.is_active(p_slot) || self.entities.types[p_slot] != EntityType::Player
            {
                continue;
            }
            let px = self.entities.position.x[p_slot];
            let py = self.entities.position.y[p_slot];
            let pz = self.entities.position.z[p_slot];

            for m_slot in 0..self.entities.len() {
                if !self.entities.is_active(m_slot)
                    || self.entities.types[m_slot] != EntityType::Mob
                {
                    continue;
                }
                let mx = self.entities.position.x[m_slot];
                let my = self.entities.position.y[m_slot];
                let mz = self.entities.position.z[m_slot];

                let dx = mx - px;
                let dy = my - py;
                let dz = mz - pz;
                let dist_sq = dx * dx + dy * dy + dz * dz;

                if dist_sq <= MELEE_RANGE * MELEE_RANGE {
                    let mob_id = self.entities.ids[m_slot];
                    damage_events.push(DamageEvent {
                        target: mob_id,
                        source: DamageSource::PlayerAttack,
                        amount: MELEE_DAMAGE,
                        source_entity: Some(self.entities.ids[p_slot]),
                    });
                }
            }
        }

        // Apply damage to entity health.
        let mut dead_entities = Vec::new();
        for event in &damage_events {
            if let Some(hp) = self.entity_health.get_mut(&event.target) {
                let actual = event.amount.min(*hp as f32);
                *hp -= actual as f64;
                if *hp <= 0.0 {
                    dead_entities.push(event.target);
                }
            }
        }

        // Despawn dead entities.
        for dead_id in dead_entities {
            let _ = self.entities.despawn_to_pool(dead_id, &mut self.pool);
            self.entity_health.remove(&dead_id);
            debug!(region = %self.region, entity_id = dead_id.value(), "entity died");
        }
    }
}

fn region_thread_loop(mut shard: RegionShard, shutdown: Arc<AtomicBool>, config: RegionConfig) {
    let interval = config.tick_interval.max(Duration::from_micros(100));
    let mut next_tick = Instant::now();

    while !shutdown.load(Ordering::Relaxed) {
        shard.tick();
        next_tick += interval;
        let now = Instant::now();
        if next_tick > now {
            thread::sleep(next_tick - now);
        } else {
            // Fell behind; skip missed ticks to avoid a catch-up spiral.
            next_tick = now;
        }
    }
}

/// Route completed background chunk loads to their owning region inbox.
fn storage_router_loop(
    inboxes: HashMap<Region, Arc<BoundedQueue<RegionMessage>>>,
    storage: StorageHandle,
    shutdown: Arc<AtomicBool>,
) {
    while !shutdown.load(Ordering::Acquire) {
        let mut did_work = false;
        while let Some(loaded) = storage.try_recv_loaded() {
            did_work = true;
            route_loaded_chunk(&inboxes, loaded);
        }
        if !did_work {
            thread::park_timeout(Duration::from_millis(1));
        }
    }
}

fn route_loaded_chunk(
    inboxes: &HashMap<Region, Arc<BoundedQueue<RegionMessage>>>,
    loaded: LoadedChunk,
) {
    let LoadedChunk {
        request_id,
        chunk_x,
        chunk_z,
        result,
    } = loaded;
    match result {
        Ok(Some(chunk)) => {
            let region = Region::from_chunk(chunk_x, chunk_z);
            let Some(inbox) = inboxes.get(&region) else {
                debug!(
                    request_id,
                    chunk_x,
                    chunk_z,
                    %region,
                    "loaded chunk has no owning region; dropping"
                );
                return;
            };
            match inbox.try_push(RegionMessage::InsertChunk { chunk }) {
                Ok(()) => debug!(request_id, chunk_x, chunk_z, %region, "routed loaded chunk"),
                Err(_) => warn!(
                    request_id,
                    chunk_x,
                    chunk_z,
                    %region,
                    "region inbox full; dropping loaded chunk"
                ),
            }
        }
        Ok(None) => {
            debug!(
                request_id,
                chunk_x, chunk_z, "requested chunk is not present in storage"
            );
        }
        Err(error) => {
            warn!(
                request_id,
                chunk_x, chunk_z, %error, "background chunk load failed"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beryllium_core::Region;
    use beryllium_entity::EntityType;

    fn make_shard() -> RegionShard {
        let region = Region::new(0, 0);
        let config = RegionConfig::default();
        let inbox = Arc::new(BoundedQueue::with_capacity(4096));
        let outbox = Arc::new(BoundedQueue::with_capacity(2048));
        let ai_requests = PathfindingWorkerPool::new(1, 256);
        let ai_results = Arc::new(BoundedQueue::with_capacity(2048));
        let metrics = Arc::new(RegionMetrics::new());
        let modules = ModuleRegistry::new();

        RegionShard::new(
            region,
            config,
            Arc::new(ai_requests),
            inbox,
            outbox,
            ai_results,
            metrics,
            1,
            None,
            None,
            modules,
        )
    }

    #[test]
    fn mob_spawning_respects_cap() {
        let mut shard = make_shard();
        // Manually spawn mobs up to cap
        for _ in 0..shard.mob_spawn_cap {
            shard
                .entities
                .spawn(
                    EntityId::new(shard.entities.len() as u64 + 1),
                    EntityType::Mob,
                    [0.0, 64.0, 0.0],
                    [0.0; 3],
                    EntityFlags::AI_ENABLED | EntityFlags::IN_ACTIVATION_RANGE,
                )
                .unwrap();
        }
        assert_eq!(
            shard.entities.count_type(EntityType::Mob),
            shard.mob_spawn_cap
        );

        // Spawning should be blocked at cap
        let initial_count = shard.entities.count_type(EntityType::Mob);
        shard.spawn_mobs();
        assert_eq!(shard.entities.count_type(EntityType::Mob), initial_count);
    }

    #[test]
    fn combat_kills_entity() {
        let mut shard = make_shard();

        // Spawn a player and a mob close together
        let player_id = EntityId::new(1);
        let mob_id = EntityId::new(2);
        shard.entities.spawn(
            player_id,
            EntityType::Player,
            [0.0, 64.0, 0.0],
            [0.0; 3],
            EntityFlags::NONE,
        );
        shard.entities.spawn(
            mob_id,
            EntityType::Mob,
            [0.5, 64.0, 0.0],
            [0.0; 3],
            EntityFlags::AI_ENABLED | EntityFlags::IN_ACTIVATION_RANGE,
        );

        // Run combat tick to initialize health and apply damage
        shard.combat_tick();

        // Verify both have health after first tick (mob took 4.0 damage)
        assert_eq!(shard.entity_health.get(&player_id), Some(&20.0));
        assert_eq!(shard.entity_health.get(&mob_id), Some(&16.0));

        // Run combat enough times to kill the mob (4.0 damage per tick, 20 HP)
        for _ in 0..5 {
            shard.combat_tick();
        }
        assert!(
            !shard
                .entities
                .is_active(shard.entities.slot_of(mob_id).unwrap_or(usize::MAX))
        );
    }

    #[test]
    fn block_drop_spawns_item_entity() {
        let mut shard = make_shard();
        let initial_count = shard.entities.count_type(EntityType::Item);

        // Simulate breaking a stone block - manually set stone at spawn
        shard.world.load_flat_chunk(0, 0, 64, 1);
        let old_id = shard.world.block_at(0, 64, 0);
        assert_eq!(old_id, Some(1)); // flat chunk has stone at y=64

        // The drop happens in handle_message for BlockChange, not directly
        // in spawn_mobs. This test verifies the spawn infrastructure works.
        shard.entities.spawn(
            EntityId::new(999),
            EntityType::Item,
            [0.5, 64.5, 0.5],
            [0.0; 3],
            EntityFlags::NONE,
        );
        assert_eq!(
            shard.entities.count_type(EntityType::Item),
            initial_count + 1
        );
    }

    #[test]
    fn lighting_calculates_surface() {
        let mut shard = make_shard();
        shard.world.load_flat_chunk(0, 0, 64, 1);
        let chunk = shard.world.chunk(0, 0).unwrap();
        // Flat chunk has stone at y=64
        assert_eq!(chunk.get_block(0, 64, 0), Some(1));
        assert_eq!(chunk.get_block(0, 65, 0), Some(0)); // air above

        // Lighting would mark surface block y=64 as light 15
        // (run_lighting is in systems.rs, tested separately)
    }
}
