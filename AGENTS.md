# AGENTS.md — High-Performance Minecraft Server Engine (Rust)

## Project Goal
A native, multi-threaded Minecraft server engine in Rust, designed for maximum stability and player capacity on constrained hardware (baseline target benchmark: 3 vCPU, 8 GB RAM).

## Architecture (Cargo Workspace)
The project is split into isolated crates. Strictly follow the dependency direction:
- `crates/core` — shared types, IDs, allocators, profiler, math (zero dependencies on higher layers)
- `crates/protocol` — packet serialization/deserialization, VarInt, compression, encryption, version translation
- `crates/net` — async I/O (`tokio` / `epoll` / `io_uring`), packet batching, session management
- `crates/world` — chunks (16x16x16), palettes, collision bitmasks, regions/shards (zero dependency on `protocol`!)
- `crates/storage` — custom binary world storage format (LZ4/Zstd, CoW/WAL, background I/O)
- `crates/entity` — entities, players, collisions, simplified AI and pathfinding
- `crates/server` — entry point, configuration, region and network orchestration
- `tools/` — load-testing bots and format converters

## Hard Performance Rules (Hot-Path)
1. **No allocations in the tick loop:** forbid `Vec::new()`, `String::from()`, `format!()`, and `.clone()` inside main simulation and packet dispatch loops. Use pre-allocated buffers and object pooling.
2. **No global locks:** do not use `Arc<Mutex<World>>` or a global `RwLock`. Use spatial partitioning (regions/shards) and message passing (lock-free / bounded queues).
3. **Cache-friendly data layout:** prefer SoA (Structure of Arrays), flat arrays, and bitmasks over deep trees and pointer chasing.
4. **I/O isolation:** disk writes, chunk generation, and lighting calculations must never block the simulation thread.
5. **Networking:** always batch/coalesce packets before sending; never call `flush()` after every small packet.

## Verification Standards
After every code change, run:
- `cargo check --workspace`
- `cargo clippy --workspace --all-targets`
- `cargo test --workspace`

If you modify `crates/world`, `crates/net`, or `crates/protocol`, explicitly note any potential impact on RAM usage and allocations.

## Current Stage (Priority Order)
1. Network connection and Handshake (Status Ping / Pong)
2. Offline Mode login (`Login` -> `Configuration` -> `Play`)
3. `KeepAlive` + sending 1 static chunk (flat stone platform)
4. Multi-player movement synchronization and single block changes
5. Only after steps 1–4: custom `storage` format, AES/CFB8 encryption, and `io_uring` optimizations
