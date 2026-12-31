# Task Checklist

Ordered, actionable tasks mapped to `docs/plan.md` phases. Use `- [ ]` and check off as
done. Start with immediate setup and vertical-slice (Phases 0–4) tasks.

## Phase 0 — Repo foundation & toolchain

- [x] Initialize Cargo workspace (`Cargo.toml` at root, `workspace` members)
- [x] Create crates: `core`, `protocol`, `net`, `world`, `storage`, `entity`, `server`
- [x] Enforce crate dependency direction
      (`core → protocol → net → world → storage → entity → server`)
- [x] Add `.gitignore`, `rustfmt.toml`, clippy config (deny warnings)
- [x] Add verification script:
      `cargo check --workspace && cargo clippy --workspace --all-targets && cargo test --workspace`
      (`make verify` / `.github/workflows/ci.yml`)
- [x] Add basic `tracing`/`log` setup in `core` / server
- [x] Add GitHub Actions CI (build, test, clippy, nightly release)
- [x] `cargo test --workspace` green; clippy clean; CI passes on push/PR

## Phase 1 — Network connection & Handshake (Status Ping / Pong)

- [x] `protocol`: VarInt encode/decode
- [x] `protocol`: packet framing (length-prefixed VarInt) + packet registry
- [x] `protocol`: Handshake, Status Request, Status Response, Ping, Pong packets
- [x] `net`: tokio TCP listener + per-connection send/receive queues
- [x] `net`: zero-allocation read/dispatch path (pre-allocated byte buffers)
- [x] `net`: batch outbound packets; one flush per connection per tick
- [x] Handshake → Status Response → Ping/Pong round-trip works
- [x] Integration test: client pings server, receives motd
- [x] `cargo test --workspace` green

## Phase 2 — Offline-mode login (Login → Configuration → Play)

- [x] `protocol`: Login Start, Login Success, Disconnect packets
- [ ] `protocol`: Configuration packets (registry data, finish configuration)
      — finish-configuration + plugin-message placeholder present; registry data pending
- [x] `protocol`: Join Game, Player Spawn Position packets
- [x] `net`: per-connection session state machine
      (Handshaking→Status→Login→Configuration→Play)
- [x] `core`: `PlayerSession` (UUID, profile, view distance, connection state)
- [x] Offline-mode login flow end-to-end (no auth/encryption)
- [x] Integration test: client joins, reaches Play state
- [x] `cargo test --workspace` green

## Phase 3 — KeepAlive + 1 static chunk (flat stone platform)

- [x] `world`: `Chunk` type, 16×16×256 block storage with palette/bitmask
- [x] `world`: generate one flat stone platform chunk at spawn
- [x] `protocol`: `MapChunk` packet encode
- [x] `net`: send `MapChunk` to joining players on Play entry
- [x] `net`: `KeepAlive` packet + timer, `KeepAlive` response handling
- [x] No allocations in KeepAlive/tick path (pooled buffers)
- [ ] Integration test: client joins, stands on stone, stays connected
- [ ] Stable 20 TPS for 1 player
- [x] `cargo test --workspace` green

## Phase 4 — Multi-player movement sync + single block changes

- [x] `protocol`: Player Position And Look, Teleport Confirm, Player Movement packets
- [x] `protocol`: Block Update / Block Change packets
- [x] `world`: apply block change to chunk in place (no realloc)
- [x] `net`: interest management — broadcast movement/block updates to nearby players only
- [x] `net`: zero-copy fan-out — serialize once, share `Bytes` to per-connection queues
- [x] `net`: one flush per connection per tick (no per-packet flush)
- [x] Tick loop: process all player movement once per tick (non-blocking socket polling)
- [x] Integration test: N ≥ 2 players see each other move; block changes visible nearby
- [ ] Stable 20 TPS for N players in one region (benchmark pending)
- [x] `cargo test --workspace` green; note RAM impact of `world`/`net`/`protocol`

**RAM/allocation impact (Phase 4):**
- `protocol`: fixed-size movement/block payloads decode from slices; `KeepAlive` payload is
  fixed 8 bytes; partial-frame decoding no longer panics or allocates.
- `world`: one 16×256×16 `Vec<i32>` spawn chunk (~256 KiB) held by the server `WorldState`;
  block changes mutate in place through `Chunk::set_block` with no reallocation. Region
  sharding will replace the single chunk in Phase 5.
- `net`: outbound payloads use reference-counted `Bytes` instead of `BytesMut`, so one
  serialized movement/block-change frame is shared across nearby recipients with an O(1)
  refcount clone (no deep copy per recipient). Read buffers stay pre-allocated at 64 KiB per
  connection and the inbound queue capacity is reused between ticks. Transient encode
  buffers are still allocated per event; pooling/batching is tuning work for Phase 7.

## Phase 5 — Entity subsystem & region sharding

- [x] `entity`: SoA entity arrays (position, velocity, type, flags)
- [x] `entity`: object pool for entity allocation/reuse (zero alloc in tick)
- [x] `core`: `Region` type; world split into independent regions
- [x] `net`/`server`: each region owned by one simulation thread
- [x] Bounded lock-free MPMC/SPSC queues for cross-region messages
- [x] Entity activation range (tick only entities near players)
- [x] Tick spreading: stagger entity updates across ticks
- [x] Pathfinding/AI offloaded to background workers
- [x] Per-region TPS monitoring
- [x] No `Arc<Mutex<World>>` or global `RwLock` anywhere
- [x] Integration test: M regions simulate in parallel; stable per-region TPS
- [x] `cargo test --workspace` green

**RAM/allocation impact (Phase 5):**
- `world`: `RegionWorld` owns a fixed 64-slot chunk table (8×8 chunks per
  region); each loaded chunk still allocates a ~256 KiB `Vec<i32>` until chunk
  storage and LRU eviction in Phases 6–7. The spawn region loads one flat chunk
  (~256 KiB); `apply_block_change` mutates it in place without reallocating.
- `entity`: `EntitySoA` preallocates component vectors (position, velocity,
  flags, active, ids, types) to a fixed per-region capacity (default 1024,
  ~90 KiB/region), and `EntityPool` slots are reused from a free list so spawns
  and despawns never reallocate in ticks. Activation culling and tick spreading
  iterate flat arrays with no per-entity allocation. Pathfinding workers allocate
  bounded `Vec<BlockPos>` results (≤256 steps) off the region thread; the region
  only applies the returned waypoint. `BoundedQueue` rings are preallocated at
  startup (power-of-two capacity), so message passing does not allocate.
- `server`/`net`: `run_sharded_tick` keeps the zero-copy `Bytes` fan-out and
  routes movement/block changes through bounded region inboxes; block-change
  broadcasts return via region outboxes as the same shared `Bytes`. `net` and
  `protocol` were unchanged. Transient per-tick routing vectors still allocate
  and remain a Phase 7 tuning target.

## Phase 6 — Custom storage, encryption, io_uring

- [x] `storage`: custom binary format spec (per-chunk records, LZ4/Zstd, CoW/WAL)
- [x] `storage`: async chunk save/load on dedicated background threads
- [x] `world`: chunk load/save via storage (simulation never blocks on disk)
- [x] `net`: AES/CFB8 encryption for connections (online mode)
- [x] `net`: io_uring for disk I/O (and socket I/O if beneficial)
- [x] Integration test: world persists across server restart; no TPS hitch on save
- [x] Integration test: encrypted connection works when enabled
- [x] `cargo test --workspace` green

**RAM/allocation impact (Phase 6):**
- `storage`: `BRST` format descriptor, per-chunk `BRCH` CoW record files under
  `chunks/r.<rx>.<rz>/c.<cx>.<cz>.brc` (34-byte header + compressed payload,
  FNV-1a checksum), and an append-only `BWAL` log replayed/truncated on startup.
  Dedicated writer and reader threads use bounded `BoundedQueue` rings
  (preallocated at open; default 256 jobs / 512 results), so producers only
  enqueue and never touch disk. One save snapshot owns ~256 KiB (`Chunk`
  blocks) until the writer completes it; compression scratch buffers and
  record buffers are allocated/freed on the writer thread. Loads read at most
  one bounded record (~525 KiB max) per reader job and return a `Chunk`
  (~256 KiB). Linux reads/writes use `io_uring::IoUring` with transparent
  fallback to standard file I/O; records are temp-written, fsynced, renamed,
  then WAL-truncated for crash safety.
- `server`/`world`: `RegionShard` adds a fixed `[bool; 64]` dirty mask and at
  most one snapshot is queued per region tick (round-robin), so saves read
  the chunk copy on the region thread but compression, checksums and disk I/O
  stay off it. `RegionCluster::spawn_with_storage` loads the persisted spawn
  chunk before threads start and runs a lock-free load-router thread for
  on-demand `LoadChunk` results. `RegionWorld`/`Chunk` layout is unchanged.
  Explicit save requests/`flush_storage` during shutdown snapshot loaded
  chunks (a boundary allocation, not per-tick when clean); pooling snapshots
  and zero-allocation serialization remain Phase 7 tuning.
- `net`: `Connection` adds a reusable `write_buf` (8 KiB initial capacity per
  connection) so batched tick writes and CFB8 encryption happen in place with
  one `write_all`/flush; offline connections keep `crypto = None`. Enabling
  encryption stores one AES-128 key schedule (~192 B) and a 16-byte CFB8 shift
  state per direction, reuses the existing read/write buffers, and performs
  byte-wise CFB8 only over bytes read/written (no per-packet heap allocation).
  `protocol` was unchanged this phase.
- Encrypted connections are opt-in (`Connection::enable_encryption` /
  `new_encrypted`, or `ServerConfig::online_mode` with `encryption_key`);
  offline mode remains unencrypted.

## Phase 7 — Scale to 1,500+ players & profiling

- [x] `core`: custom profiler (per-region TPS, RAM, allocations)
- [x] View-distance culling + chunk LRU eviction (cap total loaded chunks)
- [x] Tune batch sizes for outbound packet coalescing
- [x] Tune entity activation range & mob spawn caps per region
- [x] `tools/`: load-testing bot suite to ramp players
- [x] Benchmark: TPS vs player count (runner `tools/benchmark.py`; target ≥18 TPS at 1,500 on 3 vCPU / 8 GB not yet measured on target hardware)
- [x] Benchmark: RAM vs player count (runner `tools/benchmark.py`; target < ~6 GB at 1,500 on 8 GB not yet measured on target hardware)
- [x] Benchmark: p99 tick time (profiler + `tools/benchmark.py`)
- [ ] Test on 2 vCPU / 4 GB RAM low-end target
- [x] Final: `cargo check --workspace`, `cargo clippy --workspace --all-targets`,
        `cargo test --workspace` green
- [ ] Zero allocations in hot path verified (profiler recording verified allocation-free; full end-to-end measurement pending)

**RAM/allocation impact (Phase 7):**
- `core`: `Profiler` pre-allocates one fixed sample ring + percentile scratch buffer; `record` is allocation-free. `CountingAllocator` (optional `#[global_allocator]`) adds relaxed atomics + a const-initialized thread-local cell; zero runtime overhead when not installed as global allocator. `thread_allocated_bytes` reads a const-initialized `Cell` without allocating.
- `world`: `RegionWorld` adds a `last_used: Vec<u64>` stamp table (8 bytes × 64 slots = 512 B/region) and `Chunk::heap_bytes`/`RegionWorld::ram_bytes` profiling helpers (no per-tick allocation; iterates flat slot table).
- `entity`: `EntitySoa::count_type` and `ram_bytes` iterate flat component vectors without allocating; activation culling treats players as always-active (avoids O(entities × players) scan at 1,500+ players).
- `server`: `RegionShard` owns a fixed `Profiler` and samples RAM/allocations each tick; structured `beryllium::profile` tracing lines emitted every ~1 s. `run_sharded_tick_with_scratch` uses caller-retained scratch buffers, removing transient per-tick `to_close`/`pending`/`joined` allocations after warm-up. `Connection` outbound batch capacity raised to 32 and write buffer to 16 KiB so steady-state flushes reuse retained capacity (at most one growth during join burst).
- `net`: `flush_outbound` reserves the exact batch size once per tick so large bursts grow at most once; no per-packet allocation.


## Module System (Phase 7 extension)

- [x] `modules/core.rs`: `ModuleTickContext` with `region`, `world`, `entities`, `dt`, `tick`
- [x] `modules/core.rs`: `on_region_tick` hook on `Module` trait (default no-op)
- [x] `modules/core.rs`: `block_change` extended with `previous_block_id` parameter
- [x] `modules/core.rs`: `ModuleRegistry::tick_region_all`, `set_enabled_by_str`, `get_by_str`, `get_mut_by_str`
- [x] `modules/catalog.rs`: `build_region_modules()` builds all 210 modules from env overrides
- [x] `modules/vanilla_data.rs`: embedded mcdata (blocks, entities, attributes, biomes, items) via `include_str!` + `OnceLock`
- [x] `modules/vanilla.rs`: lookup API (`block_info`, `entity_info`, `can_break`, `mob_data`, etc.)
- [x] `modules/core.rs`: `declare_data_block_module!` and `declare_data_mob_module!` macros
- [x] 81 block modules rewritten with data-driven logic (hardness, diggable, block change rejection)
- [x] 40 mob modules rewritten with data-driven hitbox data and configurable stats
- [x] 26 system modules rewritten with `on_region_tick` hooks
- [x] Module lifecycle wired into `RegionShard`: `startup_all`, `tick_region_all`, `shutdown_all`
- [x] `RegionCluster::spawn_with_context()`: passes `ServerContext` and env overrides to regions
- [x] `main.rs`: loads env overrides, builds `ServerContext`, uses `spawn_with_context`
- [x] `cargo check --workspace`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` all green

**Module counts:** 210 total (112 block, 58 mob, 26 system, 14 gameplay/lighting/inventory/misc).
**Data coverage:** 1166 blocks, 157 entities (15 mobs), 35 attributes, 65 biomes, 1505 items from mcdata.

## Immediate next step

Phase 6 is implemented and tested (custom binary per-chunk storage with
LZ4/Zstd, CoW/WAL, background writer/reader workers, io_uring with fallback,
async region chunk persistence, and opt-in AES-128/CFB8 connection encryption).
Proceed to Phase 7: scale to 1,500+ players and profiling.
