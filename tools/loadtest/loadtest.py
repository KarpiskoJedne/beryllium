"""Beryllium Minecraft server load-testing bots.

Usage:
    python -m tools.loadtest.loadtest --bots 100 --mode play --host 127.0.0.1 --port 25565

Each bot connects over TCP and either:

* ``status`` — performs Handshake -> Status Request -> Ping/Pong, or
* ``play`` — performs the offline login sequence (Handshake -> Login Start ->
  Finish Configuration -> Play), then stays connected for the test duration,
  sends movement packets at ``--move-hz`` and answers server KeepAlive packets.

The default ``play`` mode exercises region entity tracking, interest-based
broadcast fan-out and per-connection flush batching so the suite can ramp to
1,500+ concurrent players. Only the Python standard library is required.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import math
import random
import struct
import sys
import time
from dataclasses import asdict, dataclass
from typing import Optional

# Minecraft 1.21 protocol packet ids (matching crates/protocol/src/packets.rs).
HANDSHAKE_ID = 0x00
STATUS_REQUEST_ID = 0x00
STATUS_PING_ID = 0x01
LOGIN_START_ID = 0x00
LOGIN_SUCCESS_ID = 0x02
CONFIG_FINISH_ID = 0x01
PLAY_JOIN_GAME_ID = 0x01
PLAY_KEEPALIVE_ID = 0x00
PLAY_PLAYER_POSITION_ID = 0x05

MAX_FRAME_LENGTH = 2 * 1024 * 1024


@dataclass
class LoadTestConfig:
    host: str = "127.0.0.1"
    port: int = 25565
    bots: int = 50
    duration: float = 30.0
    ramp_up: float = 5.0
    mode: str = "play"
    move_hz: float = 2.0
    spread: float = 1024.0
    seed: int = 1
    progress_interval: float = 5.0
    connect_timeout: float = 5.0
    protocol_version: int = 763


@dataclass
class LoadTestResult:
    mode: str = "play"
    bots: int = 0
    tcp_connected: int = 0
    connected: int = 0
    disconnected: int = 0
    errors: int = 0
    keepalives: int = 0
    moves_sent: int = 0
    packets_sent: int = 0
    packets_received: int = 0
    bytes_sent: int = 0
    bytes_received: int = 0
    start_time: float = 0.0
    end_time: float = 0.0

    @property
    def duration(self) -> float:
        return max(0.0, self.end_time - self.start_time)

    @property
    def connect_rate(self) -> float:
        return self.connected / self.duration if self.duration > 0 else 0.0

    @property
    def packets_per_second(self) -> float:
        total = self.packets_sent + self.packets_received
        return total / self.duration if self.duration > 0 else 0.0

    @property
    def bytes_per_second(self) -> float:
        total = self.bytes_sent + self.bytes_received
        return total / self.duration if self.duration > 0 else 0.0

    def to_dict(self) -> dict:
        data = asdict(self)
        data.update(
            duration=self.duration,
            connect_rate=self.connect_rate,
            packets_per_second=self.packets_per_second,
            bytes_per_second=self.bytes_per_second,
        )
        return data


def varint_encode(value: int) -> bytes:
    """Encode an integer as a Minecraft VarInt."""
    value &= 0xFFFFFFFF
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def packet_frame(payload: bytes) -> bytes:
    """Wrap a payload in a length-prefixed VarInt frame."""
    return varint_encode(len(payload)) + payload


def packet(packet_id: int, body: bytes = b"") -> bytes:
    """Build one framed packet from a packet id and body bytes."""
    return packet_frame(varint_encode(packet_id) + body)


def handshake_packet(
    protocol_version: int = 763,
    host: str = "127.0.0.1",
    port: int = 25565,
    next_state: int = 1,
) -> bytes:
    """Build a Handshake packet (next_state=1 Status, 2 Login)."""
    host_bytes = host.encode("utf-8")
    body = (
        varint_encode(protocol_version)
        + varint_encode(len(host_bytes))
        + host_bytes
        + port.to_bytes(2, "big")
        + varint_encode(next_state)
    )
    return packet(HANDSHAKE_ID, body)


def status_request_packet() -> bytes:
    return packet(STATUS_REQUEST_ID)


def ping_packet(payload: int = 0) -> bytes:
    return packet(STATUS_PING_ID, payload.to_bytes(8, "big", signed=True))


def login_start_packet(name: str) -> bytes:
    name_bytes = name.encode("utf-8")
    return packet(LOGIN_START_ID, varint_encode(len(name_bytes)) + name_bytes)


def finish_configuration_packet() -> bytes:
    return packet(CONFIG_FINISH_ID)


def keepalive_response_packet(payload: int) -> bytes:
    return packet(PLAY_KEEPALIVE_ID, payload.to_bytes(8, "big", signed=True))


def movement_packet(
    x: float,
    y: float,
    z: float,
    yaw: float = 0.0,
    pitch: float = 0.0,
    on_ground: bool = True,
) -> bytes:
    body = struct.pack(">dddffB", x, y, z, yaw, pitch, 1 if on_ground else 0)
    return packet(PLAY_PLAYER_POSITION_ID, body)


async def read_varint(reader: asyncio.StreamReader, timeout: float) -> tuple[int, int]:
    """Read a Minecraft VarInt; returns (value, bytes_consumed)."""
    value = 0
    consumed = 0
    for _ in range(5):
        raw = await asyncio.wait_for(reader.readexactly(1), timeout=timeout)
        byte = raw[0]
        value |= (byte & 0x7F) << (7 * consumed)
        consumed += 1
        if not (byte & 0x80):
            return value, consumed
    raise ValueError("VarInt too long")


async def read_frame(
    reader: asyncio.StreamReader, timeout: float
) -> tuple[int, bytes, int]:
    """Read one length-prefixed frame.

    Returns ``(packet_id, body, bytes_received)`` where ``bytes_received`` is
    the total wire bytes (length prefix + payload).
    """
    length, length_bytes = await read_varint(reader, timeout)
    if length <= 0 or length > MAX_FRAME_LENGTH:
        raise ValueError(f"invalid frame length {length}")
    payload = await asyncio.wait_for(reader.readexactly(length), timeout=timeout)
    packet_id, id_bytes = await _decode_varint_bytes(payload)
    body = payload[id_bytes:]
    return packet_id, body, length_bytes + length


async def _decode_varint_bytes(data: bytes) -> tuple[int, int]:
    value = 0
    for index in range(min(5, len(data))):
        byte = data[index]
        value |= (byte & 0x7F) << (7 * index)
        if not (byte & 0x80):
            return value, index + 1
    raise ValueError("invalid packet id VarInt")


class Bot:
    """A single load-test bot connection."""

    def __init__(
        self,
        config: LoadTestConfig,
        bot_id: int,
        result: LoadTestResult,
        stop_at: float,
    ):
        self.config = config
        self.bot_id = bot_id
        self.result = result
        self.stop_at = stop_at
        self.reader: Optional[asyncio.StreamReader] = None
        self.writer: Optional[asyncio.StreamWriter] = None
        self.alive = False
        self.closing = False
        self.base_x = 0.5
        self.base_y = 65.0
        self.base_z = 0.5
        self.rng = random.Random(config.seed * 1_000_003 + bot_id)
        self._place_bot()

    def _place_bot(self) -> None:
        """Spread bots over a deterministic grid to model realistic interest."""
        if self.config.mode == "status" or self.config.spread <= 0:
            return
        side = max(1, math.ceil(math.sqrt(self.config.bots)))
        spacing = self.config.spread / max(side, 1)
        col = self.bot_id % side
        row = self.bot_id // side
        self.base_x = 0.5 + col * spacing
        self.base_z = 0.5 + row * spacing

    def _record_send(self, frame: bytes) -> None:
        self.result.packets_sent += 1
        self.result.bytes_sent += len(frame)

    async def _send(self, frame: bytes) -> None:
        if self.writer is None:
            raise ConnectionError("socket not open")
        self.writer.write(frame)
        self._record_send(frame)
        await self.writer.drain()

    async def connect(self) -> bool:
        try:
            reader, writer = await asyncio.wait_for(
                asyncio.open_connection(self.config.host, self.config.port),
                timeout=self.config.connect_timeout,
            )
            sock = writer.get_extra_info("socket")
            if sock is not None:
                try:
                    import socket

                    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                except OSError:
                    pass
            self.reader = reader
            self.writer = writer
            self.result.tcp_connected += 1
            return True
        except Exception:
            self.result.errors += 1
            return False

    async def close(self) -> None:
        self.closing = True
        self.alive = False
        if self.writer is not None:
            self.writer.close()
            try:
                await asyncio.wait_for(self.writer.wait_closed(), timeout=1.0)
            except Exception:
                pass
        self.result.disconnected += 1

    async def run(self) -> None:
        if not await self.connect():
            return
        try:
            if self.config.mode == "status":
                await self._run_status()
            else:
                await self._run_play()
        except asyncio.CancelledError:
            raise
        except Exception:
            if not self.closing:
                self.result.errors += 1
        finally:
            if not self.closing:
                await self.close()

    async def _run_status(self) -> None:
        assert self.reader is not None
        await self._send(
            handshake_packet(
                self.config.protocol_version,
                self.config.host,
                self.config.port,
                next_state=1,
            )
        )
        await self._send(status_request_packet())
        packet_id, _body, wire = await read_frame(self.reader, self.config.connect_timeout)
        self.result.packets_received += 1
        self.result.bytes_received += wire
        if packet_id != 0x00:
            raise ValueError(f"unexpected status response id {packet_id:#x}")

        ping_value = self.bot_id + 1
        await self._send(ping_packet(ping_value))
        packet_id, body, wire = await read_frame(self.reader, self.config.connect_timeout)
        self.result.packets_received += 1
        self.result.bytes_received += wire
        if packet_id != 0x01 or len(body) < 8:
            raise ValueError("invalid pong response")
        self.result.connected += 1
        await self.close()

    async def _read_until_play(self) -> None:
        assert self.reader is not None
        deadline = time.monotonic() + self.config.connect_timeout
        while True:
            remaining = max(0.1, deadline - time.monotonic())
            packet_id, _body, wire = await read_frame(self.reader, remaining)
            self.result.packets_received += 1
            self.result.bytes_received += wire
            if packet_id == LOGIN_SUCCESS_ID:
                # Offline login accepted; finish Configuration to enter Play.
                await self._send(finish_configuration_packet())
            elif packet_id == PLAY_JOIN_GAME_ID:
                return
            if time.monotonic() > deadline:
                raise TimeoutError("login sequence timed out")

    async def _reader_loop(self) -> None:
        assert self.reader is not None
        try:
            while self.alive and not self.closing:
                packet_id, body, wire = await read_frame(
                    self.reader, timeout=max(1.0, self.config.duration + 30.0)
                )
                self.result.packets_received += 1
                self.result.bytes_received += wire
                if packet_id == PLAY_KEEPALIVE_ID and len(body) >= 8:
                    keepalive_id = int.from_bytes(body[:8], "big", signed=True)
                    await self._send(keepalive_response_packet(keepalive_id))
                    self.result.keepalives += 1
        except asyncio.CancelledError:
            raise
        except (asyncio.IncompleteReadError, ConnectionError, OSError):
            if self.alive and not self.closing:
                self.result.errors += 1
                self.alive = False
        except Exception:
            if self.alive and not self.closing:
                self.result.errors += 1
                self.alive = False

    async def _run_play(self) -> None:
        assert self.reader is not None
        await self._send(
            handshake_packet(
                self.config.protocol_version,
                self.config.host,
                self.config.port,
                next_state=2,
            )
        )
        await self._send(login_start_packet(f"bot{self.bot_id}"))
        await self._read_until_play()
        self.alive = True
        self.result.connected += 1

        reader_task = asyncio.create_task(self._reader_loop())
        move_interval = 1.0 / self.config.move_hz if self.config.move_hz > 0 else 0.0
        next_move = time.monotonic()
        try:
            while self.alive and time.monotonic() < self.stop_at:
                if move_interval > 0:
                    now = time.monotonic()
                    if now >= next_move:
                        jitter_x = self.rng.uniform(-0.25, 0.25)
                        jitter_z = self.rng.uniform(-0.25, 0.25)
                        frame = movement_packet(
                            self.base_x + jitter_x,
                            self.base_y + self.rng.uniform(-0.05, 0.05),
                            self.base_z + jitter_z,
                        )
                        await self._send(frame)
                        self.result.moves_sent += 1
                        next_move = now + move_interval
                await asyncio.sleep(min(0.05, max(0.005, self.stop_at - time.monotonic())))
        except (ConnectionError, OSError):
            if not self.closing:
                self.result.errors += 1
                self.alive = False
        finally:
            self.alive = False
            reader_task.cancel()
            try:
                await reader_task
            except (asyncio.CancelledError, Exception):
                pass


async def run_load_test(
    config: LoadTestConfig, result: Optional[LoadTestResult] = None
) -> LoadTestResult:
    """Run the load test and return aggregated results.

    If ``result`` is provided it is updated live so a caller can print progress
    while bots connect and run.
    """
    if result is None:
        result = LoadTestResult(mode=config.mode, bots=config.bots)
    else:
        result.mode = config.mode
        result.bots = config.bots
    result.start_time = time.monotonic()
    stop_at = result.start_time + config.ramp_up + config.duration

    tasks: list[asyncio.Task] = []
    interval = config.ramp_up / config.bots if config.bots > 1 and config.ramp_up > 0 else 0.0

    for bot_id in range(config.bots):
        bot = Bot(config, bot_id, result, stop_at)
        tasks.append(asyncio.create_task(bot.run()))
        if interval > 0:
            await asyncio.sleep(interval)

    await asyncio.gather(*tasks, return_exceptions=True)
    result.end_time = time.monotonic()
    return result


def print_progress(result: LoadTestResult, config: LoadTestConfig) -> None:
    elapsed = max(0.001, time.monotonic() - result.start_time)
    print(
        f"[loadtest] t={elapsed:5.1f}s connected={result.connected}/{config.bots} "
        f"errors={result.errors} keepalives={result.keepalives} "
        f"moves={result.moves_sent} rx_pkts={result.packets_received} "
        f"tx={result.bytes_sent / 1e6:.2f}MB rx={result.bytes_received / 1e6:.2f}MB",
        file=sys.stderr,
        flush=True,
    )


def format_summary(result: LoadTestResult) -> str:
    lines = [
        "=== Beryllium Load Test Results ===",
        f"Mode:              {result.mode}",
        f"Bots:              {result.bots}",
        f"TCP connected:     {result.tcp_connected}",
        f"Reached play:      {result.connected}",
        f"Disconnected:      {result.disconnected}",
        f"Errors:            {result.errors}",
        f"Duration:          {result.duration:.2f}s",
        f"Connect rate:      {result.connect_rate:.1f} bots/s",
        f"KeepAlives:        {result.keepalives}",
        f"Moves sent:        {result.moves_sent}",
        f"Packets sent:      {result.packets_sent}",
        f"Packets received:  {result.packets_received}",
        f"Packet rate:       {result.packets_per_second:.1f} pkt/s",
        f"Bytes sent:        {result.bytes_sent} ({result.bytes_sent / 1e6:.2f} MB)",
        f"Bytes received:    {result.bytes_received} ({result.bytes_received / 1e6:.2f} MB)",
        f"Throughput:        {result.bytes_per_second / 1e6:.2f} MB/s",
    ]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Beryllium load-testing bots")
    parser.add_argument("--host", default="127.0.0.1", help="Server host")
    parser.add_argument("--port", type=int, default=25565, help="Server port")
    parser.add_argument("--bots", type=int, default=50, help="Number of bot connections")
    parser.add_argument(
        "--duration",
        type=float,
        default=30.0,
        help="Seconds bots stay connected after ramp-up (play mode)",
    )
    parser.add_argument(
        "--ramp-up", type=float, default=5.0, help="Seconds over which bots connect"
    )
    parser.add_argument(
        "--mode",
        choices=("play", "status"),
        default="play",
        help="Bot protocol mode (default: play = offline login + movement/KeepAlive)",
    )
    parser.add_argument(
        "--move-hz", type=float, default=2.0, help="Movement packets per bot per second (play mode)"
    )
    parser.add_argument(
        "--spread",
        type=float,
        default=1024.0,
        help="World side length (blocks) over which bots are spread; 0 = all at spawn",
    )
    parser.add_argument("--seed", type=int, default=1, help="Deterministic placement/jitter seed")
    parser.add_argument(
        "--progress-interval",
        type=float,
        default=5.0,
        help="Seconds between progress lines on stderr",
    )
    parser.add_argument(
        "--json", action="store_true", help="Print one JSON result object to stdout instead of a table"
    )
    args = parser.parse_args()

    config = LoadTestConfig(
        host=args.host,
        port=args.port,
        bots=args.bots,
        duration=args.duration,
        ramp_up=args.ramp_up,
        mode=args.mode,
        move_hz=args.move_hz,
        spread=args.spread,
        seed=args.seed,
        progress_interval=args.progress_interval,
    )

    if config.bots <= 0:
        parser.error("--bots must be > 0")
    if config.ramp_up < 0 or config.duration < 0:
        parser.error("--ramp-up and --duration must be >= 0")

    print(
        f"Starting load test: {config.bots} bots mode={config.mode} -> "
        f"{config.host}:{config.port} (ramp={config.ramp_up}s, duration={config.duration}s)",
        file=sys.stderr if args.json else sys.stdout,
        flush=True,
    )

    result = LoadTestResult(mode=config.mode, bots=config.bots)

    async def runner() -> LoadTestResult:
        task = asyncio.create_task(run_load_test(config, result))
        next_progress = time.monotonic() + config.progress_interval
        while not task.done():
            await asyncio.sleep(0.25)
            if not task.done() and config.progress_interval > 0 and time.monotonic() >= next_progress:
                if not args.json:
                    print_progress(result, config)
                next_progress = time.monotonic() + config.progress_interval
        return await task

    result = asyncio.run(runner())

    if args.json:
        print(json.dumps(result.to_dict()))
    else:
        print(format_summary(result))
    return 0 if result.errors == 0 and result.connected >= config.bots else 1


if __name__ == "__main__":
    sys.exit(main())
