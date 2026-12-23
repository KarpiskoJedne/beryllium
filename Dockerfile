# syntax=docker/dockerfile:1
# Beryllium Minecraft Server — multi-stage Docker build
#
# Stage 1: Build the Rust server binary
# Stage 2: Runtime image (distroless-like, minimal)

###############################################################################
# Stage 1 — Build
###############################################################################
FROM rust:1-bookworm AS builder

WORKDIR /beryllium

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl-dev \
    pkg-config \
    && rm -rf /var/lib/apt/lists/*

# Copy manifest files first for dependency caching
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY tools ./tools

# Build the server binary in release mode
# (panic="abort" + lto + codegen-units=1 in Cargo.toml for small, fast binary)
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/beryllium/target \
    cargo build --release --package beryllium-server --bin beryllium \
    && cp /beryllium/target/release/beryllium /beryllium/beryllium

###############################################################################
# Stage 2 — Runtime
###############################################################################
FROM debian:bookworm-slim AS runtime

WORKDIR /beryllium

# Install only runtime dependencies (no compiler)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd -r beryllium && useradd -r -g beryllium -d /beryllium beryllium \
    && mkdir -p /beryllium/world /beryllium/config \
    && chown -R beryllium:beryllium /beryllium

# Copy the built binary from the builder stage
COPY --from=builder /beryllium/beryllium /usr/local/bin/beryllium

# World data directory (mount a volume here for persistence)
VOLUME ["/beryllium/world"]

# Configuration directory (mount a volume here to customize)
VOLUME ["/beryllium/config"]

# Default Minecraft server port
EXPOSE 25565/tcp

# Run as non-root user
USER beryllium

# Healthcheck: verify the binary answers --version
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/usr/local/bin/beryllium", "--version"]

ENTRYPOINT ["/usr/local/bin/beryllium"]
CMD []
