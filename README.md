# beryllium

High-performance, native Minecraft server engine in Rust.

Target: 1,500+ concurrent players on low-end hardware (3 vCPU / 8 GB RAM,
2 vCPU / 4 GB RAM).

## Architecture

Cargo workspace with strict dependency direction:

```
core -> protocol -> net -> world -> storage -> entity -> server
```

- `core` — shared types, IDs, allocators, profiler, math
- `protocol` — packet serialization/deserialization, VarInt, compression, encryption, version translation
- `net` — async I/O (tokio / epoll / io_uring), packet batching, session management
- `world` — chunks (16×16×16), palettes, collision bitmasks, regions/shards (no `protocol` dep)
- `storage` — custom binary world storage format (LZ4/Zstd, CoW/WAL, background I/O)
- `entity` — entities, players, collisions, simplified AI and pathfinding
- `server` — entry point, configuration, region and network orchestration
- `tools/` — load-testing bots and format converters

## Design principles (hot path)

- Zero allocations in the tick/packet-dispatch loop.
- No global locks: region sharding + message passing.
- Cache-friendly SoA / flat arrays / bitmasks.
- I/O isolation: disk writes, chunk generation, lighting never block the simulation thread.
- Batch/coalesce packets; never `flush()` per packet.

## Verification (every change)

```sh
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Roadmap

See `docs/plan.md` for the phased roadmap, `docs/issues.md` for the bottleneck analysis
of PaperMC/Vanilla, and `docs/todo.md` for the ordered task checklist.

## License

MIT
