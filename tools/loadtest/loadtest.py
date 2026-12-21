"""Beryllium Minecraft server load-testing bots.

Usage:
    python -m tools.loadtest.loadtest --bots 100 --host 127.0.0.1 --port 25565

This spawns N concurrent bot connections that perform a minimal login sequence
and keep-alive ping/pong to measure server capacity under load.
"""

from __future__ import annotations

import argparse
import asyncio
import sys
import time
from dataclasses import dataclass
from typing import Optional

try:
    from rich.console import Console
    from rich.live import Live
    from rich.table import Table
except ImportError:  # pragma: no cover - rich is optional for basic operation
    Console = None  # type: ignore[assignment]
    Live = None  # type: ignore[assignment]
    Table = None  # type: ignore[assignment]


@dataclass
class LoadTestConfig:
    host: str = "127.0.0.1"
    port: int = 25565
    bots: int = 50
    duration: float = 30.0
    ramp_up: float = 5.0


@dataclass
class LoadTestResult:
    connected: int = 0
    disconnected: int = 0
    errors: int = 0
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


def varint_encode(value: int) -> bytes:
    """Encode an integer as a Minecraft VarInt."""
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value != 0:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            break
    return bytes(out)


def packet_frame(payload: bytes) -> bytes:
    """Wrap a payload in a length-prefixed VarInt frame."""
    length = varint_encode(len(payload))
    return length + payload


def handshake_packet(protocol_version: int = 763, host: str = "127.0.0.1", port: int = 25565, next_state: int = 1) -> bytes:
    """Build a Handshake packet (next_state=1 for Status, 2 for Login)."""
    body = bytearray()
    body += varint_encode(protocol_version)
    host_bytes = host.encode("utf-8")
    body += varint_encode(len(host_bytes))
    body += host_bytes
    body += port.to_bytes(2, "big")
    body += varint_encode(next_state)
    return packet_frame(bytes(body))


def status_request_packet() -> bytes:
    """Build a Status Request packet."""
    return packet_frame(varint_encode(0x00))


def ping_packet(payload: int = 0) -> bytes:
    """Build a Status Ping packet with an 8-byte payload."""
    body = varint_encode(0x01) + payload.to_bytes(8, "big", signed=True)
    return packet_frame(bytes(body))


class Bot:
    """A single load-test bot connection."""

    def __init__(self, config: LoadTestConfig, bot_id: int, result: LoadTestResult):
        self.config = config
        self.bot_id = bot_id
        self.result = result
        self.reader: Optional[asyncio.StreamReader] = None
        self.writer: Optional[asyncio.StreamWriter] = None
        self.connected = False

    async def connect(self) -> bool:
        try:
            self.reader, self.writer = await asyncio.wait_for(
                asyncio.open_connection(self.config.host, self.config.port),
                timeout=5.0,
            )
            self.connected = True
            self.result.connected += 1
            return True
        except Exception:
            self.result.errors += 1
            return False

    async def run_status_cycle(self) -> None:
        """Perform a Handshake -> Status Request -> Ping/Pong cycle."""
        if not self.connected or self.writer is None:
            return
        try:
            # Handshake (next_state=1 -> Status)
            self.writer.write(handshake_packet(next_state=1))
            await self.writer.drain()
            self.result.packets_sent += 1

            # Status Request
            self.writer.write(status_request_packet())
            await self.writer.drain()
            self.result.packets_sent += 1

            # Read Status Response
            await self._read_frame()
            self.result.packets_received += 1

            # Ping
            ping_id = self.bot_id
            self.writer.write(ping_packet(ping_id))
            await self.writer.drain()
            self.result.packets_sent += 1

            # Read Pong
            await self._read_frame()
            self.result.packets_received += 1
        except Exception:
            self.result.errors += 1
        finally:
            if self.writer:
                self.writer.close()
                try:
                    await self.writer.wait_closed()
                except Exception:
                    pass
            self.result.disconnected += 1

    async def _read_frame(self) -> Optional[bytes]:
        """Read a single length-prefixed frame from the stream."""
        if not self.reader:
            return None
        try:
            length_byte = await asyncio.wait_for(self.reader.readexactly(1), timeout=5.0)
            length = length_byte[0]
            if length & 0x80:
                # VarInt length - simplified: only handle single-byte lengths
                length &= 0x7F
            data = await asyncio.wait_for(self.reader.readexactly(length), timeout=5.0)
            self.result.bytes_received += len(data)
            return data
        except Exception:
            return None


async def run_load_test(config: LoadTestConfig) -> LoadTestResult:
    """Run the load test and return results."""
    result = LoadTestResult()
    result.start_time = time.monotonic()

    semaphore = asyncio.Semaphore(config.bots)

    async def bot_task(bot_id: int) -> None:
        async with semaphore:
            bot = Bot(config, bot_id, result)
            if await bot.connect():
                await bot.run_status_cycle()

    # Ramp up bots gradually
    interval = config.ramp_up / max(config.bots, 1)
    tasks = []
    for i in range(config.bots):
        tasks.append(asyncio.create_task(bot_task(i)))
        if interval > 0:
            await asyncio.sleep(interval)

    await asyncio.gather(*tasks, return_exceptions=True)

    result.end_time = time.monotonic()
    return result


def print_result(result: LoadTestResult, config: LoadTestConfig) -> None:
    """Print load test results to the console."""
    if Console is not None:
        console = Console()
        table = Table(title="Beryllium Load Test Results")
        table.add_column("Metric", style="cyan")
        table.add_column("Value", style="green")
        table.add_row("Bots", str(config.bots))
        table.add_row("Connected", str(result.connected))
        table.add_row("Disconnected", str(result.disconnected))
        table.add_row("Errors", str(result.errors))
        table.add_row("Duration", f"{result.duration:.2f}s")
        table.add_row("Connect rate", f"{result.connect_rate:.1f} bots/s")
        table.add_row("Packets sent", str(result.packets_sent))
        table.add_row("Packets received", str(result.packets_received))
        console.print(table)
    else:
        print("=== Beryllium Load Test Results ===")
        print(f"Bots:          {config.bots}")
        print(f"Connected:     {result.connected}")
        print(f"Disconnected:  {result.disconnected}")
        print(f"Errors:        {result.errors}")
        print(f"Duration:      {result.duration:.2f}s")
        print(f"Connect rate:  {result.connect_rate:.1f} bots/s")
        print(f"Packets sent:  {result.packets_sent}")
        print(f"Packets recv:  {result.packets_received}")


def main() -> int:
    parser = argparse.ArgumentParser(description="Beryllium load-testing bots")
    parser.add_argument("--host", default="127.0.0.1", help="Server host")
    parser.add_argument("--port", type=int, default=25565, help="Server port")
    parser.add_argument("--bots", type=int, default=50, help="Number of bot connections")
    parser.add_argument("--duration", type=float, default=30.0, help="Test duration (seconds)")
    parser.add_argument("--ramp-up", type=float, default=5.0, help="Ramp-up period (seconds)")
    args = parser.parse_args()

    config = LoadTestConfig(
        host=args.host,
        port=args.port,
        bots=args.bots,
        duration=args.duration,
        ramp_up=args.ramp_up,
    )

    print(f"Starting load test: {config.bots} bots -> {config.host}:{config.port}")
    result = asyncio.run(run_load_test(config))
    print_result(result, config)

    return 0 if result.errors == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
