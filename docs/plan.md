# Implementation Roadmap

Derived from `docs/issues.md` and the AGENTS.md current stage (priority order 1–5).
Target: 1,500+ players on 3 vCPU / 8 GB RAM.
Organization: KarpiskoJedne — https://github.com/KarpiskoJedne/beryllium

## Phase ordering
Phase 0 → 1 → 2 → 3 → 4 → 5 → 6 → 7. Do not start a phase until the previous phase's
exit criteria are met. Each phase maps to tasks in `docs/todo.md`.

---

## Phase 0 — Repo foundation & toolchain

**Goal.** A compilable, testable Cargo workspace matching the AGENTS.md crate dependency
direction (`core → protocol → net → world → storage → entity → server`) plus CI-style
verification scripts.

**Deliverables.**
- Cargo workspace with crates: `core`, `protocol`, `net`, `world`, `storage`, `entity`,
  `server`.
- `cargo check --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo test --workspace` passing (per AGENTS.md verification standard).
- `.gitignore`, `rustfmt.toml`, clippy with `-D warnings`.
- Basic logging/tracing in `core`.
- GitHub Actions CI (build, test, clippy, nightly release workflow).

**Exit criteria.** `cargo test --workspace` green; clippy clean; CI passes on push/PR.

**Bottlenecks addressed.** None directly; establishes the zero-allocation / no-global-lock
discipline every later phase depends on.

**Depends on.** Nothing.

---

## Phase 1 — Network connection & Handshake (Status Ping / Pong)

**Goal.** Accept TCP connections, decode VarInt-prefixed packets, respond to `Handshake` +
`Status Request` with `Status Response`, and handle `Ping` → `Pong`. (AGENTS.md stage 1.)

**Deliverables.**
- `protocol`: VarInt encode/decode; packet framing (length-prefixed VarInt); Handshake,
  Status Request, Status Response, Ping, Pong packets.
- `net`: tokio TCP listener; bounded per-connection send/receive queues; packet batching.
- Zero allocations in the read/dispatch path (pre-allocated byte buffers).

**Exit criteria.** A Minecraft client can ping the server and see motd/player count;
Ping/Pong round-trips without errors; `cargo test --workspace` green.

**Bottlenecks addressed.** Single-threaded net (tokio event loop + per-conn queues);
per-packet flush (batch + one flush/conn).

**Depends on.** Phase 0.

**RAM/CPU.** Minimal; a few MB per 100 idle connections.

---

## Phase 2 — Offline-mode login (Login → Configuration → Play)

**Goal.** Complete offline-mode login: `Login Start` → `Login Success`, `Configuration`
(registry/plugin data), `Join Game`, transition to Play. (AGENTS.md stage 2; no
encryption/auth yet.)

**Deliverables.**
- Login/Configuration/Play packet codecs.
- Per-connection session state machine
  (Handshaking → Status → Login → Configuration → Play).
- `PlayerSession` (UUID, profile, view distance, connection state).

**Exit criteria.** A client can join in offline mode and reach the Play state (can spawn).

**Bottlenecks addressed.** Per-connection state via message-passing instead of shared locks.

**Depends on.** Phase 1.

**RAM/CPU.** Small per-session struct; no entity yet.

---

## Phase 3 — KeepAlive + 1 static chunk (flat stone platform)

**Goal.** Keep the connection alive (`KeepAlive` ↔ response) and send exactly one static
chunk (flat stone platform at spawn) so a player can stand on it. (AGENTS.md stage 3.)

**Deliverables.**
- `world`: one 16×16×256 chunk, flat stone, palette/bitmask block storage.
- Chunk encoding (`MapChunk` packet) + send to joining players.
- `KeepAlive` ping/pong on a timer (bounded, no per-packet allocation).

**Exit criteria.** Client joins, sees stone platform, does not disconnect due to KeepAlive
timeout; stable TPS for 1 player.

**Bottlenecks addressed.** Chunk memory (single flat chunk), blocking I/O (none yet),
tick budget (one chunk only).

**Depends on.** Phase 2.

**RAM/CPU.** One chunk ~ tens of KB; trivial.

---

## Phase 4 — Multi-player movement sync + single block changes

**Goal.** Multiple players move simultaneously; positions broadcast to neighbors; a player
can break/place a single block and the update propagates. (AGENTS.md stage 4.)

**Deliverables.**
- Player position & look packets (`Player Position And Look`, `Teleport Confirm`,
  `Player Movement`).
- Interest management: broadcast movement/block-change packets only to nearby players
  (zero-copy fan-out from one serialized buffer).
- Block change packet → apply to chunk in place + broadcast `Block Update`.
- Tick loop processes movement once per tick; no per-packet flush.

**Exit criteria.** N players (N ≥ 2 locally) see each other move; block changes visible to
nearby players; stable 20 TPS for N players in one region.

**Bottlenecks addressed.** Packet broadcast fan-out (single serialize + zero-copy);
locking (one region, one owner thread); tick-aligned movement.

**Depends on.** Phase 3.

**RAM/CPU.** Scales with players in one region; measures baseline per-player cost.

---

## Phase 5 — Entity subsystem & region sharding

**Goal.** Generalize Phase 4: many entities (players + mobs + items), region-sharded
simulation, entity activation range, tick spreading.

**Deliverables.**
- `entity`: SoA entity arrays (position, velocity, type, flags); object pooling.
- Region sharding: world split into regions; each region owned by one simulation thread;
  cross-region messages via bounded lock-free queues.
- Entity activation range (tick only entities near players).
- Tick spreading: stagger entity updates across ticks.
- Pathfinding/AI offloaded to background workers.

**Exit criteria.** M regions simulate in parallel; entities near players tick, far ones
sleep; no global locks; per-region TPS stable.

**Bottlenecks addressed.** Entity ticking overhead, AI/pathfinding, locking/contention,
single-threaded tick.

**Depends on.** Phase 4.

**RAM/CPU.** Entity memory bounded by activation range; CPU parallelized across vCPUs.

---

## Phase 6 — Custom storage, encryption, io_uring

**Goal.** Persist chunks asynchronously, encrypt connections, use io_uring for disk/net I/O.
(AGENTS.md stage 5; only after stages 1–4 are stable.)

**Deliverables.**
- `storage`: custom binary format (per-chunk records, LZ4/Zstd, CoW/WAL, background I/O).
- Async chunk save/load on dedicated threads; simulation never blocks on disk.
- AES/CFB8 encryption for connections (online mode optional; offline stays unencrypted).
- io_uring for disk (and optionally socket) I/O.

**Exit criteria.** Chunks save/load without TPS hitch; world persists across restarts;
encrypted connections work when enabled.

**Bottlenecks addressed.** Blocking disk I/O, Anvil region-file granularity, encryption CPU
cost (offloaded/batched).

**Depends on.** Phase 5.

**RAM/CPU.** Storage uses background threads; encryption adds per-packet CPU (batched).

---

## Phase 7 — Scale to 1,500+ players & profiling

**Goal.** Reach the player target on target hardware with stable TPS; instrument and
optimize.

**Deliverables.**
- Per-region TPS / RAM / allocation profiling (custom profiler in `core` + tracing).
- View-distance culling + chunk LRU eviction (cap total loaded chunks).
- Tune batch sizes for outbound packet coalescing.
- Entity activation range tuning; mob spawn caps per region.
- `tools/` load-testing bot suite to ramp to 1,500 players.
- Benchmarks: TPS vs player count, RAM vs player count, p99 tick time.

**Exit criteria.** Stable ≥18 TPS with 1,500 players on 3 vCPU / 8 GB RAM (and acceptable
TPS on 2 vCPU / 4 GB RAM); zero allocations in hot path verified; clippy/test green.

**Bottlenecks addressed.** All remaining scalability issues: chunk footprint, fan-out,
entity scaling, I/O.

**Depends on.** Phase 6.

**RAM/CPU.** Validation phase; RAM must stay < ~6 GB at 1,500 players on 8 GB.

---

## Verification standard (every phase)

- `cargo check --workspace`
- `cargo clippy --workspace --all-targets`
- `cargo test --workspace`
- If touching `world`, `net`, or `protocol`: explicitly note RAM/allocation impact.

---

## Traceability to `docs/issues.md`

| Issue | Solved in phase |
|---|---|
| Single-threaded tick loop | 5 |
| GC / object churn | 0 (discipline) + all |
| Chunk memory footprint | 3, 5, 7 |
| Chunk gen on game thread | 3 (static), 6 (async) |
| Packet broadcast fan-out | 4, 7 |
| Per-packet compress + flush | 1, 4, 7 |
| Blocking disk I/O / Anvil | 6, 7 |
| Locking / contention | 5 |
| Entity ticking overhead | 5, 7 |
| AI & pathfinding | 5 (bg workers) |
| Lighting on main thread | 6 |
| Mob spawning scans | 5 |
| Tick alignment / no prioritization | 5, 7 |
| Region-file granularity | 6 |
