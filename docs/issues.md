# Bottlenecks Analysis: PaperMC & Vanilla Minecraft Servers

> Repository: `beryllium` — high-performance native Minecraft server engine (Rust)
> Organization: KarpiskoJedne — https://github.com/KarpiskoJedne/beryllium
> References inspected: `paper-26.3-277.jar` (PaperMC), `minecraft_server.26.4.1.jar` (Vanilla)
> Target hardware: 3 vCPU / 8 GB RAM (baseline), 2 vCPU / 4 GB RAM (low-end)
> Player target: 1,500+ concurrent
>
> NOTE: No `PaperMC/` or `Vanilla/` source folders exist in the repo root. The references are
> compiled JAR files, so this analysis is based on the documented architectures of Vanilla
> (Mojang) and PaperMC (Spigot/CraftBukkit fork), not line-by-line source reading.

## Engine design principles we must honor (from AGENTS.md)
- Zero allocations in the tick/hot path: no `Vec::new`, `String::from`, `format!`, or `.clone()`
  in the simulation and packet-dispatch loops. Pre-allocated buffers + object pooling.
- No global locks: no `Arc<Mutex<World>>` or global `RwLock`. Spatial partitioning
  (regions/shards) + lock-free / bounded message-passing queues.
- Cache-friendly layout: SoA, flat arrays, bitmasks over pointer-chasing trees.
- I/O isolation: disk writes, chunk generation, lighting never block the simulation thread.
- Networking: batch/coalesce packets; never `flush()` after every small packet.
- Crate dependency direction: `core → protocol → net → world → storage → entity → server`.

---

## 1. Single-threaded main tick loop

**Root cause.** Vanilla (`MinecraftServer.run`/`tick`) and PaperMC run the entire game
simulation — entity ticking, chunk ticking, block events, mob spawning, lighting, and the
Netty→game handoff — on a single "main" thread. Netty handles socket I/O on its own event
loops, but every packet's game logic is applied on the main thread. One tick budget is
50 ms (20 TPS); anything longer drops TPS for everyone.

**Impact on 3 vCPU / 8 GB RAM.** A single core becomes the ceiling. With 1,500+ players,
entity/position updates alone exceed 50 ms, so TPS collapses while the other vCPUs sit idle.

**Rust design fix.** Shard the world into independent regions; simulate each region on its
own thread via bounded message-passing queues. Network threads only deserialize and enqueue;
no game logic on Netty loops. Parallel tick across vCPUs instead of one serial loop.

---

## 2. Java GC overhead & object churn

**Root cause.** Both servers are JVM-based. Every player movement, chat message, packet,
and chunk update allocates short-lived objects (ByteBuf, NBT compounds, entity position
packets, `Collection` copies). GC pauses (G1/ZGC on a constrained heap) cause micro-stutters
and TPS spikes; on a 4–8 GB heap the collector runs more often.

**Impact on 3 vCPU / 8 GB RAM.** GC steals CPU cycles from the single tick thread and adds
jitter; on 4 GB RAM the heap is tight enough that full GCs become frequent.

**Rust design fix.** Rust has no GC. Enforce the zero-allocation hot path: reuse pre-allocated
byte buffers for packets, object pools for entities/positions, avoid per-tick allocation in
the tick loop. Allocate only at connection/chunk-load boundaries.

---

## 3. Chunk memory footprint

**Root cause.** A loaded 16×16×256 chunk stores block states, block light, sky light,
biomes, entities, tile entities, and chunk sections. A populated chunk can be hundreds of
KB to a few MB. View distance (~10 chunks default) × players = chunks kept in RAM; with
players spread out the loaded set grows roughly O(players).

**Impact on 3 vCPU / 8 GB RAM.** At 1,500 players even modest view distances push loaded
chunks into the tens of thousands, consuming multiple GB of RAM and evicting CPU cache.

**Rust design fix.** Flat per-chunk block arrays with bitmask palettes, strict view-distance
culling, per-region chunk LRU eviction, and unloading chunks with no nearby players. Cap total
loaded chunks; migrate idle chunks to the custom storage format.

---

## 4. Chunk loading/generation on the game thread

**Root cause.** Vanilla generates/loads chunks synchronously on the main thread. PaperMC
offloads generation to a thread pool but still applies newly loaded chunks on the main thread,
and chunk population (ores, structures, lighting) remains a hitch source.

**Impact on 3 vCPU / 8 GB RAM.** Players crossing chunk boundaries cause 50 ms+ hitches
(TPS drops) on the single tick thread — the worst case on low-end hardware.

**Rust design fix.** Chunk generation and lighting run on dedicated background threads
(tokio `spawn_blocking` / io_uring). The simulation thread receives fully-built chunks via
a lock-free queue; never blocks waiting for generation.

---

## 5. Packet broadcast fan-out (O(N × M))

**Root cause.** When a player moves, breaks a block, or an entity updates, the server
broadcasts the packet to every nearby player. Each player receives a separate copy of the
same packet; cost grows with player count × local neighbor count. PaperMC compresses packets
but still sends one copy per recipient.

**Impact on 3 vCPU / 8 GB RAM.** CPU (serialization/compression per copy) and bandwidth scale
poorly; at 1,500 players in dense areas fan-out dominates the tick.

**Rust design fix.** Serialize each broadcast payload once into a pre-allocated buffer, then
fan out zero-copy slices to per-player send queues. Coalesce batches per connection per tick;
one flush per connection per tick (never per packet).

---

## 6. Per-packet compression & flush

**Root cause.** Packet compression (zlib/deflate) is applied per packet and `flush()` is
called frequently, forcing small syscalls and preventing TCP coalescing. Compression is
CPU-bound and on the hot path.

**Impact on 3 vCPU / 8 GB RAM.** Wastes vCPU cycles on compression that could serve more
players; frequent flushes increase syscall overhead and latency.

**Rust design fix.** Compress batched payloads (not per-packet), on a background thread or
with SIMD zlib; send one coalesced TCP segment per connection per tick; no per-packet flush.

---

## 7. Blocking disk I/O (Anvil region files & world save)

**Root cause.** Vanilla stores the world in Anvil `.mca` region files (32×32 chunks per file).
Saving/loading reads/writes whole regions and can block the main thread; file I/O is
synchronous and not chunk-granular.

**Impact on 3 vCPU / 8 GB RAM.** Auto-save causes world-wide hitches; disk latency on
constrained VPS storage directly freezes the single tick thread.

**Rust design fix.** Custom binary storage format (LZ4/Zstd, CoW/WAL, background I/O) per
AGENTS.md stage 5. All disk I/O on dedicated threads via bounded queues; simulation never
blocks on disk.

---

## 8. Locking & contention on chunks/entities

**Root cause.** Chunk access is guarded by `synchronized`/`ReentrantLock`; entity lists are
iterated under locks. Netty threads and the game thread contend on the same chunk/entity
monitors.

**Impact on 3 vCPU / 8 GB RAM.** Lock convoy and context-switch overhead serialize work that
could run in parallel; under load the tick thread stalls waiting for locks.

**Rust design fix.** Region-sharded ownership: each region's chunks/entities owned by one
simulation thread; cross-region communication via lock-free MPMC/SPSC bounded queues. No
`Arc<Mutex<World>>` anywhere.

---

## 9. Entity ticking overhead

**Root cause.** Every living entity (mobs, items, projectiles, players) is ticked every tick
(or every 2 ticks) — AI, movement, collision, inventory. Cost is O(entities) per tick on the
main thread.

**Impact on 3 vCPU / 8 GB RAM.** At 1,500 players plus mobs/items, entity updates alone exceed
the 50 ms tick budget; TPS drops linearly with entity count.

**Rust design fix.** Entity activation range (tick only entities near players), SoA entity
arrays for cache-friendly iteration, tick spreading (stagger entity updates across ticks), and
region-sharded parallel entity ticking.

---

## 10. AI & pathfinding per mob

**Root cause.** Each mob runs a goal-selector + pathfinder (A*-like) every tick on the main
thread. Pathfinding is one of the most expensive per-entity operations.

**Impact on 3 vCPU / 8 GB RAM.** With hundreds of mobs across many loaded chunks, pathfinding
becomes a top CPU consumer on the single tick thread.

**Rust design fix.** Pathfinding offloaded to background workers; results applied via
message-passing; cache-friendly navigation bitmasks; mob AI only when activated/near players.

---

## 11. Lighting computation on the main thread

**Root cause.** Block-light/sky-light relighting on block placement/breaking runs
synchronously on the main thread and can cascade across many chunk sections.

**Impact on 3 vCPU / 8 GB RAM.** Block changes near players cause lighting hitches; with many
builders/miners this compounds.

**Rust design fix.** Lighting computed on background threads as part of chunk generation;
block-light updates applied asynchronously; dirty-region incremental relighting.

---

## 12. Mob spawning scans

**Root cause.** Spawning scans loaded chunks for valid spawn positions (light level, block
type, player proximity) every tick/spawn cycle on the main thread.

**Impact on 3 vCPU / 8 GB RAM.** O(loaded chunks) per spawn cycle; with thousands of loaded
chunks this is a recurring main-thread cost.

**Rust design fix.** Spawning handled per-region on region threads; spawn-chunk candidate
lists precomputed and updated incrementally, not full scans each tick.

---

## 13. Tick-aligned processing with no prioritization

**Root cause.** Everything runs once per 50 ms tick with no work prioritization; a slow
subsystem (e.g., save) delays all others, causing cascading lag (TPS drop → more entities
queued → slower tick).

**Impact on 3 vCPU / 8 GB RAM.** On low-end hardware one slow tick cascades; recovery is slow
because there's no backpressure or prioritization.

**Rust design fix.** Prioritized, bounded work queues per region; backpressure on network
ingress; shed non-critical work (spawning, non-vital AI) when a region approaches its tick
budget; per-region TPS monitoring.

---

## 14. Region-file granularity (32 × 32 chunks per .mca)

**Root cause.** Anvil groups 32×32 chunks into one region file, so reading/writing one chunk
touches a multi-MB file and the filesystem caches whole regions.

**Impact on 3 vCPU / 8 GB RAM.** Poor I/O amplification and cache usage; chunk load/save reads
more data than needed.

**Rust design fix.** Per-chunk (or small group) storage units in the custom format; fixed-size
chunk records for direct seek/read; background chunk cache.

---

## Summary: what we must not replicate

| Vanilla/PaperMC trait | Our Rust replacement |
|---|---|
| Single main tick thread | Region-sharded, multi-threaded simulation |
| JVM GC pauses | Zero-allocation hot path, no GC |
| `synchronized` chunks/entities | Lock-free queues, thread-owned regions |
| Synchronous chunk gen/lighting/save | Background threads + io_uring |
| Per-packet compress + flush | Batched compress, one flush/conn/tick |
| O(N×M) packet copies | Single serialize + zero-copy fan-out |
| Anvil `.mca` region files | Custom LZ4/Zstd CoW/WAL per-chunk storage |
