# Changelog

All notable changes to Beryllium will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Initial repository structure with Cargo workspace (`core`, `protocol`, `net`,
  `world`, `storage`, `entity`, `server`).
- Phase 1: TCP listener, VarInt packet framing, Handshake/Status ping/pong.
- Phase 2: offline-mode login (`Login Start` → `Login Success` → `Join Game` →
  Play), `PlayerSession`, and session state machine.
- Phase 3: `KeepAlive` timer/response handling and static flat stone spawn chunk
  (`MapChunk` + `PlayerSpawnPosition`).
- Phase 4: multi-player movement sync and single block changes with
  interest-based, zero-copy `Bytes` broadcast fan-out and mutable in-memory
  spawn chunk (`WorldState`).
- Phase 5: SoA entity storage with pooled slots/flags, region sharding
  (`Region`/`RegionWorld`) with one simulation thread per region, lock-free
  bounded MPMC queues for cross-region messages, entity activation range and
  tick spreading, background pathfinding worker pool, per-region TPS metrics,
  and sharded network tick routing (`run_sharded_tick`).
- Phase 6: custom binary chunk storage (`BRST` descriptor, per-chunk `BRCH`
  records with None/LZ4/Zstd compression and FNV-1a checksums, copy-on-write
  temp+rename writes, `BWAL` write-ahead log replay) on dedicated background
  writer/reader threads with bounded lock-free queues and `io_uring` disk I/O
  (with standard file I/O fallback), plus asynchronous region chunk save/load
  orchestration (`RegionCluster::spawn_with_storage`, `flush_storage`).
- `net`: opt-in AES-128/CFB8 connection encryption (Minecraft CFB8 stream state
  per direction) over coalesced tick batches; offline mode remains plaintext.
- `net::Connection` with per-connection bounded queues and zero-allocation hot path.
- `net::dispatcher` for packet dispatch and session state transitions.
- `core`: `EntityId`, `BlockPos`, `TickRate`, `Profiler`.
- `protocol`: VarInt encode/decode, length-prefixed framing, packet definitions.
- `world`: flat 16×16×256 chunk with palette, region sharding.
- `storage`: format spec + WAL placeholder.
- `entity`: SoA storage + object pool.
- `server`: config + tokio entry point with tick loop.
- Dockerfile (multi-stage build), docker-compose.yml.
- GitHub Actions CI (build, test, clippy, fmt) and release workflows.
- Python load-testing tools under `tools/`.
- Professional repository files: LICENSE, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY,
  CHANGELOG, Makefile, .pre-commit-config.yaml.
- Phase 7: per-region tick profiler in `core` (`Profiler`, `TickSnapshot`, `ProfileSummary`) with fixed-capacity rolling sample ring, allocation-free `record`, rolling p95/p99 tick percentiles, and optional `CountingAllocator` for per-thread allocation sampling.
- Phase 7: view-distance culling + hard loaded-chunk cap with LRU eviction in `RegionWorld`/`RegionShard`; chunks outside tracked players' view distance are saved and unloaded, and resident chunks are evicted LRU-first when over `max_loaded_chunks`.
- Phase 7: `RegionConfig` gains `max_loaded_chunks`, `view_distance_chunks`, and `mob_spawn_cap`; per-region mob spawns are rejected once the mob cap is reached (`mob_spawn_rejections` metric).
- Phase 7: `RegionMetrics` now reports p95/p99 tick nanos, cumulative/average alloc bytes, estimated RAM bytes, loaded chunk count, evictions, and mob-spawn rejections; one structured `beryllium::profile` trace line per region every ~1 s.
- Phase 7: tunable outbound batching — `OUTBOUND_BATCH_CAPACITY` (32) and `WRITE_BUFFER_INITIAL_CAPACITY` (16 KiB) per connection; `flush_outbound` reserves exact batch size so steady-state flushes reuse retained capacity.
- Phase 7: `run_sharded_tick_with_scratch` uses caller-retained scratch buffers to remove transient per-tick allocations from the network loop.
- Phase 7: `ServerConfig::from_env` / `from_env_checked` parse `BERYLLIUM_*` environment variables for Docker/Kubernetes deployments; `main.rs` enforces `max_players` connection gating and logs final per-region profile on shutdown.
- Phase 7: `tools/loadtest/loadtest.py` rewritten as a full status/login/play bot suite (offline login, movement at configurable Hz, KeepAlive responses, deterministic bot placement, JSON output, live progress).
- Phase 7: `tools/benchmark.py` benchmark runner that spawns a release server per player count, drives the load bots, samples server RSS, parses `beryllium::profile` tracing for TPS/p99/RAM/allocations, and writes JSON summaries.
- `RegionWorld::ram_bytes` and `Chunk::heap_bytes` approximate resident chunk memory for profiling.
- `EntitySoA::count_type`, `ram_bytes`, and player-always-active activation culling.
- Docker multi-stage build now creates writable `/beryllium/world` and `/beryllium/config` owned by the `beryllium` user; `docker-compose.yml` environment variables map to `BERYLLIUM_*` config.
- GitHub Actions: repaired `docker.yml` (valid `raw` nightly tag instead of invalid `type=nightly`), enhanced `release.yml` with tagged releases, nightly release publishing (`nightly` tag), and release artifact uploads.

### Changed
- None yet

### Deprecated
- None yet

### Removed
- None yet

### Fixed
- Server accept loop no longer blocks the network tick while waiting for new
  connections; `listener.accept()` is polled concurrently with the tick timer.
- Partial frame headers no longer panic in `read_frame`.
- `Handshake` port encoding now matches the big-endian `u16` wire format.
- `PlayerMovement` decode validates its full 33-byte payload.
- `KeepAlive` encode writes the full 8-byte payload expected by the decoder.
- `MapChunk` payloads are now length-prefixed when sent on Play entry.

### Security
- None yet
