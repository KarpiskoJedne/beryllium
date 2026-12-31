# Beryllium User Guide

## Installation

### From Source

Ensure you have Rust 1.82+ installed (via [rustup](https://rustup.rs/)).

```bash
git clone https://github.com/beryllium/beryllium.git
cd beryllium
cargo build --release
```

The compiled binary will be available at `target/release/beryllium`.

### Docker

```bash
docker build -t beryllium/beryllium .
docker run -p 25565:25565 -e BERYLLIUM_PORT=25565 beryllium/beryllium:latest
```

## Environment Variables

Beryllium is fully configurable via `BERYLLIUM_*` environment variables. All variables are optional and fall back to sensible defaults optimized for a 3 vCPU / 8 GB RAM baseline.

| Variable | Default | Description |
|----------|---------|-------------|
| `BERYLLIUM_BIND_ADDRESS` | `0.0.0.0` | Network address to bind the Minecraft server socket |
| `BERYLLIUM_PORT` | `25565` | Main TCP port for Minecraft client connections |
| `BERYLLIUM_MOTD` | `A Beryllium Server Engine` | Message of the Day displayed on server list ping |
| `BERYLLIUM_MAX_PLAYERS` | `1500` | Maximum concurrent player capacity |
| `BERYLLIUM_VIEW_DISTANCE` | `10` | Default player view distance in chunks |
| `BERYLLIUM_ONLINE_MODE` | `false` | Enable Mojang/Microsoft session authentication |
| `BERYLLIUM_ENCRYPTION_KEY` | unset | AES-128 key (32 hex characters) for network encryption |
| `BERYLLIUM_WORLD_DIR` | `world` | Directory path for world storage, chunks, and WAL |
| `BERYLLIUM_STORAGE_COMPRESSION` | `zstd` | Chunk compression format (`none`, `lz4`, `zstd`) |
| `BERYLLIUM_USE_IO_URING` | `true` | Enable Linux `io_uring` for high-performance async disk I/O |
| `BERYLLIUM_STORAGE_READ_WORKERS` | `2` | Number of background worker threads for chunk loading |
| `BERYLLIUM_STATUS_PORT` | `8080` | HTTP status and monitoring endpoint port |

## Module Enable/Disable

Beryllium follows a Minestom-style modular architecture. Every block type, mob, and gameplay mechanic is implemented as an isolated, toggleable module.

- **Disabled by default**: Unused modules consume **zero CPU and zero RAM**. They are omitted from execution ticks and component registries entirely.
- **Enabling modules**: Modules can be configured programmatically via the `ModuleRegistry` during server startup or through configuration files.

Example of configuring modules in Rust:

```rust
use beryllium_server::modules::*;

let mut registry = ModuleRegistry::new();
registry.register(Box::new(BlockStoneModule::default()));
registry.register(Box::new(MobZombieModule::default()));
registry.register(Box::new(SystemPhysicsModule::default()));
```

To enable a module, set its `enabled` flag to `true` either in code or via config bindings.

## Port Configuration

- **Minecraft Server Port**: Configured via `BERYLLIUM_PORT` (default: `25565`). Handles TCP connections, protocol handshake, login state, and gameplay traffic.
- **Status Endpoint**: Configured via `BERYLLIUM_STATUS_PORT` (default: `8080`). Exposes HTTP health checks (`/healthz`), TPS metrics, and memory usage for monitoring tools.

## How to Run the Server

### Development Mode

```bash
cargo run --release
```

### Production Execution

```bash
# Set custom environment variables for high concurrency
export BERYLLIUM_PORT=25565
export BERYLLIUM_MAX_PLAYERS=2500
export BERYLLIUM_USE_IO_URING=true
export BERYLLIUM_STORAGE_COMPRESSION=zstd

# Run optimized binary
./target/release/beryllium
```
