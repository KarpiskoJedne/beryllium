# Troubleshooting Guide

This guide addresses common issues, error messages, and performance bottlenecks encountered while operating or developing the Beryllium Minecraft server engine.

---

## 1. `game_profile` Decoder Error

### Symptoms
Server panics or terminates immediately upon player login with a stack trace pointing to `game_profile` decoding, often displaying:
```text
thread 'tokio-runtime-worker' panicked at 'index out of bounds: the len is ... but the index is ...'
```

### Cause
Minecraft client handshake or login packets containing malformed or truncated binary payloads for the player's `GameProfile` (UUID, username, or texture properties) caused unchecked slice slicing in older protocol parsers.

### Fix
Beryllium includes a bounds-checked decoder in `crates/protocol/src/translator/game_profile.rs`. 
- Ensure your build is up-to-date (`git pull && cargo build --release`).
- The decoder gracefully checks slice boundaries and returns `None` on truncated input instead of panicking, allowing protocol translation to safely reject malformed connection attempts with a clean disconnect packet.

---

## 2. Connection Refused

### Symptoms
Minecraft clients fail to connect, receiving:
```text
io.netty.channel.ConnectTimeoutException: Connection refused: no further information
```

### Causes
1. The server is not running or failed to bind to the configured port (`BERYLLIUM_PORT`).
2. A firewall or security group is blocking TCP traffic on port 25565.
3. The server reached its configured player limit (`BERYLLIUM_MAX_PLAYERS`).

### Fix
- Verify server binding by checking stdout logs for `Server listening on 0.0.0.0:25565`.
- Check environment variables:
  ```bash
  export BERYLLIUM_BIND_ADDRESS=0.0.0.0
  export BERYLLIUM_PORT=25565
  ```
- Test local connectivity:
  ```bash
  nc -zv localhost 25565
  ```

---

## 3. Clientbound Packets Routed to mTLS Batch Forwarder (Dead End)

### Symptoms
Packets destined for connected clients fail to reach the socket and instead hang or trigger unreachable error branches in proxy routing.

### Cause
In early architectures, clientbound packets were incorrectly routed through an internal mTLS batch forwarder designed for multi-node proxy clusters, which acts as a dead end in a single-binary setup.

### Fix
- Clientbound packets must be enqueued directly into the client connection queue rather than the mTLS forwarder.
- Verify that `crates/net/src/connection.rs` invokes `conn.enqueue_outbound(packet)` directly:
  ```rust
  // Correct routing incrates/net/src/connection.rs
  pub fn send_packet(&mut self, packet: Packet) {
      self.enqueue_outbound(packet);
  }
  ```

---

## 4. Lag Spikes and TPS Drops

### Symptoms
Server TPS drops below 20.0 (e.g., 14–18 TPS), and players experience rubber-banding or block-lag.

### Causes
1. Too many system or entity modules enabled simultaneously without tick spreading.
2. High entity counts in unoptimized regions.
3. Synchronous disk I/O blocking the main simulation tick thread during chunk saving or loading.

### Fix
1. **Enable Tick Spreading**: Activate `system_tick_spreading` to stagger entity AI and block updates across multiple ticks.
2. **Disable Unused Modules**: Only enable required block and mob modules. Disabled modules consume zero resources.
3. **Isolate Disk I/O**: Ensure `BERYLLIUM_USE_IO_URING=true` is enabled on Linux systems, and increase `BERYLLIUM_STORAGE_READ_WORKERS` to offload chunk loading to background worker threads.

---

## 5. Protocol Version Mismatch

### Symptoms
Clients joining with different Minecraft versions receive:
```text
Outdated client! Please use 1.21.11
```
or
```text
Outdated server!
```

### Fix
Beryllium natively translates protocol versions **393 through 779** (Minecraft 1.13 up to the latest versions) directly into internal protocol **774 (1.21.11)**. 
- Ensure clients are running a supported version between 393 and 779.
- If testing custom versions, register the corresponding translator in `crates/protocol/src/translator/`.
