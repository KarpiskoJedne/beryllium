# Contributing to Beryllium

Thank you for your interest in contributing to **Beryllium** — a high-performance,
native Minecraft server engine in Rust targeting 1,500+ players on low-end hardware.

## Getting started

1. Fork the repository and clone your fork.
2. Create a feature branch: `git checkout -b feature/your-feature`.
3. Make your changes following the coding guidelines below.
4. Verify with `make verify` (or `cargo fmt --all -- --check`, `cargo clippy ...`, `cargo test ...`).
5. Commit with a conventional commit message (e.g. `feat: ...`, `fix: ...`).
6. Push and open a pull request.

## Coding guidelines

- Follow the crate dependency direction: `core → protocol → net → world → storage → entity → server`.
- **Zero allocations in the tick/hot path.** No `Vec::new`, `String::from`, `format!`, or `.clone()`
  in the simulation and packet-dispatch loops. Use pre-allocated buffers and object pools.
- **No global locks.** No `Arc<Mutex<World>>` or global `RwLock`. Use region sharding +
  lock-free/bounded message-passing queues.
- **Cache-friendly layout:** prefer SoA, flat arrays, bitmasks over pointer-chasing trees.
- **I/O isolation:** disk writes, chunk generation, and lighting never block the simulation thread.
- **Networking:** batch/coalesce packets; never `flush()` after every small packet.

## Verification

Before opening a PR, run:

```sh
make verify
```

This runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`,
and `cargo check --workspace`.

## Python tools

The `tools/` directory contains Python utilities (load testing, benchmarks, converters).
Follow PEP 8 and run `ruff` before committing:

```sh
cd tools && ruff check . && ruff format --check .
```

## License

By contributing, you agree that your contributions will be licensed under the MIT License.
