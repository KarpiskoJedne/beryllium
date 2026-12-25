# Beryllium User Guide

## Installation

### From Source

```bash
git clone https://github.com/beryllium/beryllium.git
cd beryllium
cargo build --release
```

### Docker

```bash
docker run -p 25565:25565 -e BERYLLIUM_PORT=25565 beryllium/beryllium:latest
```

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `BERYLLIUM_BIND_ADDRESS` | `0.0.0.0` | Bind address |
| `BERYLLIUM_PORT` | `25565` | Server port |
| `BERYLLIUM_MOTD` | `A Beryllium Server` | Server MOTD |
| `BERYLLIUM_MAX_PLAYERS` | `1500` | Maximum players |
| `BERYLLIUM_VIEW_DISTANCE` | `10` | View distance (chunks) |
| `BERYLLIUM_ONLINE_MODE` | `false` | Enable online mode |
| `BERYLLIUM_ENCRYPTION_KEY` | unset | AES-128 key (32 hex chars) |
| `BERYLLIUM_WORLD_DIR` | `world` | World directory |
| `BERYLLIUM_STORAGE_COMPRESSION` | `zstd` | Compression (none/lz4/zstd) |
| `BERYLLIUM_USE_IO_URING` | `true` | Use io_uring for disk I/O |
| `BERYLLIUM_STORAGE_READ_WORKERS` | `2` | Background chunk workers |

## Module Configuration

Modules are enabled programmatically via `.module()` calls. Disabled modules cost zero CPU/RAM.

Example enabling modules:

```rust
use beryllium_server::modules::*;

let mut registry = ModuleRegistry::new();
registry.register(Box::new(BlockStoneModule::default()));
registry.register(Box::new(MobZombieModule::default()));
registry.register(Box::new(SystemPhysicsModule::default()));
```

## Port Configuration

The server listens on `BERYLLIUM_PORT` (default 25565). A status HTTP endpoint runs on port 8080.

## Protocol Support

Beryllium supports Minecraft protocol versions 393 (1.13) through 779 (26.4.1), with internal translation to protocol 774 (1.21.11).
