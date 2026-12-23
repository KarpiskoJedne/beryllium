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

- [ ] `storage`: custom binary format spec (per-chunk records, LZ4/Zstd, CoW/WAL)
- [ ] `storage`: async chunk save/load on dedicated background threads
- [ ] `world`: chunk load/save via storage (simulation never blocks on disk)
- [ ] `net`: AES/CFB8 encryption for connections (online mode)
- [ ] `net`: io_uring for disk I/O (and socket I/O if beneficial)
- [ ] Integration test: world persists across server restart; no TPS hitch on save
- [ ] Integration test: encrypted connection works when enabled
- [ ] `cargo test --workspace` green

## Phase 7 — Scale to 1,500+ players & profiling

- [ ] `core`: custom profiler (per-region TPS, RAM, allocations)
- [ ] View-distance culling + chunk LRU eviction (cap total loaded chunks)
- [ ] Tune batch sizes for outbound packet coalescing
- [ ] Tune entity activation range & mob spawn caps per region
- [ ] `tools/`: load-testing bot suite to ramp players
- [ ] Benchmark: TPS vs player count (target ≥18 TPS at 1,500 on 3 vCPU / 8 GB)
- [ ] Benchmark: RAM vs player count (target < ~6 GB at 1,500 on 8 GB)
- [ ] Benchmark: p99 tick time
- [ ] Test on 2 vCPU / 4 GB RAM low-end target
- [ ] Final: `cargo check --workspace`, `cargo clippy --workspace --all-targets`,
        `cargo test --workspace` green
- [ ] Zero allocations in hot path verified

## Immediate next step

Phase 5 is implemented and tested (SoA entities, object pool, region sharding,
lock-free queues, activation range, tick spreading, background pathfinding, and
per-region TPS metrics). Proceed to Phase 6: custom storage, encryption, and
io_uring on dedicated background threads.
