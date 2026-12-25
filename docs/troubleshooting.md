# Troubleshooting

## `game_profile` Decoder Error

**Symptoms:** Server crashes or disconnects on login with "malformed game_profile packet".

**Cause:** The GameProfile packet contains truncated or malformed data (UUID, username, or properties).

**Fix:** Bounds-checked decoding in `crates/protocol/src/translator/game_profile.rs`. The decoder now returns `None` on truncated input instead of panicking. Protocol translation converts the payload to the client's expected version format.

## Connection Refused

**Symptoms:** Client cannot connect to the server.

**Causes:**
1. Server not listening on the configured port (`BERYLLIUM_PORT`)
2. Firewall blocking the port
3. Max players reached (`BERYLLIUM_MAX_PLAYERS`)

**Fix:** Check `BERYLLIUM_BIND_ADDRESS` and `BERYLLIUM_PORT`. Ensure the port is open in your firewall.

## Lag Spikes

**Symptoms:** TPS drops below 20, players experience rubber-banding.

**Causes:**
1. Too many enabled modules ticking every tick
2. Too many entities in a region
3. Chunk generation blocking the tick loop

**Fix:** Disable unused modules. Enable `system_tick_spreading` to stagger entity updates. Use `BERYLLIUM_STORAGE_READ_WORKERS` for background chunk loading.

## Protocol Version Mismatch

**Symptoms:** Client gets "outdated server" or "outdated client" error.

**Fix:** Beryllium supports protocols 393-779. All client packets are translated to internal protocol 774 (1.21.11). If a version outside this range is used, the connection is rejected with a clear error message.

## mTLS Handshake Failure

**Symptoms:** Proxy-to-game communication fails.

**Fix:** mTLS is simulated in-process. Ensure `BERYLLIUM_ONLINE_MODE` is set correctly and encryption keys match between proxy and game server tiers.
