# Changelog

All notable changes to Beryllium will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Initial repository structure with Cargo workspace (`core`, `protocol`, `net`,
  `world`, `storage`, `entity`, `server`).
- Phase 1: TCP listener, VarInt packet framing, Handshake/Status ping/pong.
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
- None yet

### Security
- None yet
