# Task Checklist

Ordered, actionable tasks mapped to `docs/plan.md` phases. Use `- [ ]` and check off as
done. Start with immediate setup and vertical-slice (Phases 0–4) tasks.

## Phase 0 — Repo foundation & toolchain

- [ ] Initialize Cargo workspace (`Cargo.toml` at root, `workspace` members)
- [ ] Create crates: `core`, `protocol`, `net`, `world`, `storage`, `entity`, `server`
- [ ] Enforce crate dependency direction
      (`core → protocol → net → world → storage → entity → server`)
- [ ] Add `.gitignore`, `rustfmt.toml`, clippy config (deny warnings)
- [ ] Add verification script:
      `cargo check --workspace && cargo clippy --workspace --all-targets && cargo test --workspace`
- [ ] Add basic `tracing`/`log` setup in `core`
- [ ] Add GitHub Actions CI (build, test, clippy, nightly release)
- [ ] `cargo test --workspace` green; clippy clean; CI passes on push/PR

## Phase 1 — Network connection & Handshake (Status Ping / Pong)

- [ ] `protocol`: VarInt encode/decode
- [ ] `protocol`: packet framing (length-prefixed VarInt) + packet registry
- [ ] `protocol`: Handshake, Status Request, Status Response, Ping, Pong packets
- [ ] `net`: tokio TCP listener + per-connection bounded send/receive queues
- [ ] `net`: zero-allocation read/dispatch path (pre-allocated byte buffers)
- [ ] `net`: batch outbound packets; one flush per connection per tick
- [ ] Handshake → Status Response → Ping/Pong round-trip works
- [ ] Integration test: client pings server, receives motd
- [ ] `cargo test --workspace` green

## Phase 2 — Offline-mode login (Login → Configuration → Play)

- [ ] `protocol`: Login Start, Login Success, Disconnect packets
- [ ] `protocol`: Configuration packets (registry data, finish configuration)
- [ ] `protocol`: Join Game, Player Spawn Position packets
- [ ] `net`: per-connection session state machine
      (Handshaking→Status→Login→Configuration→Play)
- [ ] `core`: `PlayerSession` (UUID, profile, view distance, connection state)
- [ ] Offline-mode login flow end-to-end (no auth/encryption)
- [ ] Integration test: client joins, reaches Play state
- [ ] `cargo test --workspace` green

## Phase 3 — KeepAlive + 1 static chunk (flat stone platform)

- [ ] `world`: `Chunk` type, 16×16×256 block storage with palette/bitmask
- [ ] `world`: generate one flat stone platform chunk at spawn
- [ ] `protocol`: `MapChunk` packet encode
- [ ] `net`: send `MapChunk` to joining players on Play entry
- [ ] `net`: `KeepAlive` packet + timer, `KeepAlive` response handling
- [ ] No allocations in KeepAlive/tick path (pooled buffers)
- [ ] Integration test: client joins, stands on stone, stays connected
- [ ] Stable 20 TPS for 1 player
- [ ] `cargo test --workspace` green

## Phase 4 — Multi-player movement sync + single block changes

- [ ] `protocol`: Player Position And Look, Teleport Confirm, Player Movement packets
- [ ] `protocol`: Block Update / Block Change packets
- [ ] `world`: apply block change to chunk in place (no realloc)
- [ ] `net`: interest management — broadcast movement/block updates to nearby players only
- [ ] `net`: zero-copy fan-out — serialize once, slice to per-connection queues
- [ ] `net`: one flush per connection per tick (no per-packet flush)
- [ ] Tick loop: process all player movement once per tick
- [ ] Integration test: N ≥ 2 players see each other move; block changes visible nearby
- [ ] Stable 20 TPS for N players in one region
- [ ] `cargo test --workspace` green; note RAM impact of `world`/`net`/`protocol`

## Phase 5 — Entity subsystem & region sharding

- [ ] `entity`: SoA entity arrays (position, velocity, type, flags)
- [ ] `entity`: object pool for entity allocation/reuse (zero alloc in tick)
- [ ] `core`: `Region` type; world split into independent regions
- [ ] `net`/`server`: each region owned by one simulation thread
- [ ] Bounded lock-free MPMC/SPSC queues for cross-region messages
- [ ] Entity activation range (tick only entities near players)
- [ ] Tick spreading: stagger entity updates across ticks
- [ ] Pathfinding/AI offloaded to background workers
- [ ] Per-region TPS monitoring
- [ ] No `Arc<Mutex<World>>` or global `RwLock` anywhere
- [ ] Integration test: M regions simulate in parallel; stable per-region TPS
- [ ] `cargo test --workspace` green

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

Start with Phase 0 task 1: initialize the Cargo workspace. Do not proceed to Phase 1
until Phase 0's exit criteria pass.
