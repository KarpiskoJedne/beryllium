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
