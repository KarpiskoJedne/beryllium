# beryllium

High-performance, native Minecraft server engine in Rust.

**Target:** 1,500+ concurrent players on low-end hardware (3 vCPU / 8 GB RAM,
2 vCPU / 4 GB RAM).

[![CI](https://github.com/KarpiskoJedne/beryllium/actions/workflows/ci.yml/badge.svg)](https://github.com/KarpiskoJedne/beryllium/actions/workflows/ci.yml)
[![Release](https://github.com/KarpiskoJedne/beryllium/actions/workflows/release.yml/badge.svg)](https://github.com/KarpiskoJedne/beryllium/actions/workflows/release.yml)
[![Docker](https://github.com/KarpiskoJedne/beryllium/actions/workflows/docker.yml/badge.svg)](https://github.com/KarpiskoJedne/beryllium/actions/workflows/docker.yml)

## Architecture

Cargo workspace with strict dependency direction:

```
core -> protocol -> net -> world -> storage -> entity -> server
```

| Crate | Responsibility |
|-------|----------------|
| `core` | Shared types, IDs, allocators, profiler, math |
| `protocol` | Packet serialization/deserialization, VarInt, compression, encryption, version translation |
| `net` | Async I/O (tokio / epoll / io_uring), packet batching, session management |
| `world` | Chunks (16×16×256), palettes, collision bitmasks, regions/shards |
| `storage` | Custom binary world storage (LZ4/Zstd, CoW/WAL, background I/O) |
| `entity` | Entities, players, collisions, simplified AI and pathfinding |
| `server` | Entry point, configuration, region and network orchestration |
| `tools/` | Python load-testing bots, benchmarks, format converters |

## Design principles (hot path)

- Zero allocations in the tick/packet-dispatch loop.
- No global locks: region sharding + message passing.
- Cache-friendly SoA / flat arrays / bitmasks.
- I/O isolation: disk writes, chunk generation, lighting never block the simulation thread.
- Batch/coalesce packets; never `flush()` per packet.

## Quick start

### With Docker Compose (recommended)

```sh
docker compose up -d
```

### From source

```sh
# Clone
git clone https://github.com/KarpiskoJedne/beryllium.git
cd beryllium

# Verify (format, clippy, tests)
make verify

# Build release binary
make build

# Run
make run
```

The server listens on `0.0.0.0:25565` by default.

## Python tools

Load-testing and benchmarking tools live in `tools/`:

```sh
cd tools
pip install -r requirements.txt
python loadtest/loadtest.py --bots 100 --host 127.0.0.1 --port 25565
```

## Roadmap

See `docs/plan.md` for the phased roadmap, `docs/issues.md` for the bottleneck
analysis of PaperMC/Vanilla, and `docs/todo.md` for the ordered task checklist.

## License

MIT — see `LICENSE`.
