//! Region-sharded simulation runtime.
//!
//! Every region owns its chunks (`RegionWorld`) and entities (`EntitySoA`) on a
//! dedicated OS thread. Threads communicate exclusively through bounded
//! lock-free queues (`BoundedQueue`): callers push `RegionMessage`s into a
//! region inbox, and the owning thread pushes `RegionEvent`s into its outbox.
//! There are no global locks and no shared mutable world.

use crate::world::SPAWN_REGION;
use beryllium_core::queue::BoundedQueue;
use beryllium_core::{BlockPos, EntityId, Region};
use beryllium_entity::{
    EntityFlags, EntityPool, EntitySoA, EntityType, PathRequest, PathResult, PathfindingWorkerPool,
};
use beryllium_protocol::packets::BlockChange;
use beryllium_world::RegionWorld;
use bytes::Bytes;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{debug, warn};

/// Speed applied to an entity when a pathfinding result arrives (blocks/sec).
const AI_MOVE_SPEED: f64 = 4.0;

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
}

impl Default for RegionConfig {
    fn default() -> Self {
        Self {
            tick_interval: Duration::from_millis(50),
            activation_range: 64.0,
            spread_ticks: 4,
            inbox_capacity: 1024,
            queue_capacity: 1024,
            entity_capacity: 1024,
            ai_workers: 2,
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

    /// Average ticks per second since this region started.
    pub fn tps(&self) -> f64 {
        let ticks = self.ticks.load(Ordering::Relaxed) as f64;
        let elapsed = self.start.elapsed().as_secs_f64();
        if elapsed > 0.0 { ticks / elapsed } else { 0.0 }
    }

    pub fn tps_milli(&self) -> u64 {
        (self.tps() * 1000.0) as u64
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
}

impl RegionCluster {
    /// Spawn one simulation thread per region.
    pub fn spawn<I>(regions: I, config: RegionConfig) -> Self
    where
        I: IntoIterator<Item = Region>,
    {
        let mut unique = Vec::new();
        for region in regions {
            if !unique.contains(&region) {
                unique.push(region);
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

            let entity_id_base = 1_000_000u64 + ((index as u64) << 32);
            let shard = RegionShard::new(
                region,
                config,
                Arc::clone(&ai_pool),
                Arc::clone(&inbox),
                Arc::clone(&outbox),
                ai_results,
                Arc::clone(&metrics),
                entity_id_base,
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

        Self {
            handles,
            ai_pool: Some(ai_pool),
            shutdown,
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

    pub fn regions(&self) -> impl Iterator<Item = Region> + '_ {
        self.handles.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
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

struct RegionShard {
    region: Region,
    world: RegionWorld,
    entities: EntitySoA,
    pool: EntityPool,
    inbox: Arc<BoundedQueue<RegionMessage>>,
    outbox: Arc<BoundedQueue<RegionEvent>>,
    ai_requests: Arc<PathfindingWorkerPool>,
    ai_results: Arc<BoundedQueue<PathResult>>,
    metrics: Arc<RegionMetrics>,
    player_positions: Vec<[f64; 3]>,
    activation_range: f64,
    spread_ticks: u64,
    tick_dt: f64,
    tick: u64,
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
    ) -> Self {
        let mut world = RegionWorld::new(region);
        if region == SPAWN_REGION {
            world.load_flat_chunk(0, 0, 64, 1);
        }
        let entities = EntitySoA::with_capacity(config.entity_capacity);
        let pool = EntityPool::with_capacity_and_next_id(config.entity_capacity, entity_id_base);
        let spread_ticks = config.spread_ticks.max(1);
        let tick_dt = config.tick_interval.as_secs_f64() * spread_ticks as f64;
        let player_positions = Vec::with_capacity(config.entity_capacity);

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
            activation_range: config.activation_range,
            spread_ticks,
            tick_dt,
            tick: 0,
        }
    }

    fn tick(&mut self) {
        let started = Instant::now();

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

        let stats = self.entities.simulate(
            self.tick,
            self.tick_dt,
            self.spread_ticks,
            &self.player_positions,
            self.activation_range,
        );
        self.tick = self.tick.wrapping_add(1);

        while let Some(result) = self.ai_results.try_pop() {
            self.apply_path(result);
        }

        let elapsed_nanos = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        self.metrics.record_tick(elapsed_nanos, stats.active);
    }

    fn handle_message(&mut self, message: RegionMessage) {
        match message {
            RegionMessage::LoadFlatChunk {
                chunk_x,
                chunk_z,
                y,
                block_id,
            } => {
                if !self.world.load_flat_chunk(chunk_x, chunk_z, y, block_id) {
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
                if self
                    .world
                    .apply_block_change(change.x, change.y, change.z, change.block_id)
                {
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
                }
            }
            RegionMessage::PlayerEntered {
                entity_id,
                position,
            } => {
                if let Some(slot) = self.entities.slot_of(entity_id) {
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
                    warn!(
                        region = %self.region,
                        entity_id = entity_id.value(),
                        "region entity capacity exhausted; player not spawned"
                    );
                }
            }
            RegionMessage::PlayerMoved {
                entity_id,
                position,
            } => {
                if let Some(slot) = self.entities.slot_of(entity_id) {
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
            }
            RegionMessage::SpawnEntity {
                kind,
                position,
                velocity,
                flags,
            } => {
                if let Some((entity_id, _slot)) =
                    self.entities
                        .spawn_from_pool(&mut self.pool, kind, position, velocity, flags)
                {
                    if self
                        .outbox
                        .try_push(RegionEvent::EntitySpawned { entity_id })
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
