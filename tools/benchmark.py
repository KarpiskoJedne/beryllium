"""Beryllium benchmark runner: TPS, RSS, p99 tick time vs player count.

Spawns a release `beryllium` server binary for each player count, drives load
with `tools/loadtest/loadtest.py`, samples server RSS from `/proc`, parses the
structured `beryllium::profile` tracing lines for rolling TPS / p99 tick time /
estimated region RAM / allocations per tick, and prints/saves a JSON summary.

Usage:
    cargo build --release --bin beryllium
    python tools/benchmark.py --players 100,500,1500 --duration 15 --ramp-up 5
    python tools/benchmark.py --players 1,10,100,500,1000,2500,5000 --duration 30 --ramp-up 60
    python tools/benchmark.py --players 50,200 --output benchmarks/results.json
"""

from __future__ import annotations

import argparse
import json
import os
import re
import signal
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional

ROOT = Path(__file__).resolve().parent.parent
LOADTEST = ROOT / "tools" / "loadtest" / "loadtest.py"

PROFILE_RE = re.compile(
    r"region profile\s+.*?"
    r"region_x=(-?\d+)\s+region_z=(-?\d+)\s+"
    r"tps=([0-9.]+)\s+.*?p95_ms=([0-9.]+)\s+.*?p99_ms=([0-9.]+)\s+.*?"
    r"avg_ms=([0-9.]+)\s+.*?max_ms=([0-9.]+)\s+.*?"
    r"ram_bytes=(\d+)\s+.*?alloc_bytes_tick=(\d+)\s+.*?"
    r"loaded_chunks=(\d+)\s+.*?active_entities=(\d+)"
)


@dataclass
class ProfileSample:
    wall_time: float
    region_x: int
    region_z: int
    tps: float
    p95_ms: float
    p99_ms: float
    avg_ms: float
    max_ms: float
    ram_bytes: int
    alloc_bytes_tick: int
    loaded_chunks: int
    active_entities: int


@dataclass
class ServerLogCollector:
    """Reads server output, keeps logs and parsed profile samples."""

    process: subprocess.Popen
    log_lines: list[str] = field(default_factory=list)
    samples: list[ProfileSample] = field(default_factory=list)
    _lock: threading.Lock = field(default_factory=threading.Lock)
    _thread: Optional[threading.Thread] = None
    _stop: bool = False

    def start(self) -> None:
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def _run(self) -> None:
        assert self.process.stderr is not None
        for raw_line in self.process.stderr:
            line = raw_line.rstrip("\n")
            timestamp = time.monotonic()
            with self._lock:
                self.log_lines.append(line)
            match = PROFILE_RE.search(line)
            if match:
                sample = ProfileSample(
                    wall_time=timestamp,
                    region_x=int(match.group(1)),
                    region_z=int(match.group(2)),
                    tps=float(match.group(3)),
                    p95_ms=float(match.group(4)),
                    p99_ms=float(match.group(5)),
                    avg_ms=float(match.group(6)),
                    max_ms=float(match.group(7)),
                    ram_bytes=int(match.group(8)),
                    alloc_bytes_tick=int(match.group(9)),
                    loaded_chunks=int(match.group(10)),
                    active_entities=int(match.group(11)),
                )
                with self._lock:
                    self.samples.append(sample)

    def snapshot_samples(self) -> list[ProfileSample]:
        with self._lock:
            return list(self.samples)

    def snapshot_lines(self) -> list[str]:
        with self._lock:
            return list(self.log_lines)


def read_rss_kb(pid: int) -> int:
    """Read VmRSS from /proc/<pid>/status in KiB; returns 0 if unavailable."""
    try:
        with open(f"/proc/{pid}/status", "r", encoding="utf-8") as handle:
            for line in handle:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])
    except (OSError, ValueError, IndexError):
        pass
    return 0


def port_open(host: str, port: int) -> bool:
    try:
        with socket.create_connection((host, port), timeout=0.25):
            return True
    except OSError:
        return False


def wait_for_server(host: str, port: int, proc: subprocess.Popen, timeout: float = 20.0) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            return False
        if port_open(host, port):
            return True
        time.sleep(0.1)
    return False


def ensure_server_binary(binary: Path, build: bool) -> bool:
    if binary.exists():
        return True
    if not build:
        print(
            f"server binary not found at {binary}; run `cargo build --release --bin beryllium` "
            "or pass --build",
            file=sys.stderr,
        )
        return False
    print(f"building release server binary ({binary})...", file=sys.stderr)
    result = subprocess.run(
        ["cargo", "build", "--release", "--bin", "beryllium"],
        cwd=str(ROOT),
    )
    return result.returncode == 0 and binary.exists()


def run_step(
    players: int,
    index: int,
    args: argparse.Namespace,
    server_binary: Path,
) -> dict:
    port = args.port + index
    world_dir = Path(tempfile.mkdtemp(prefix="beryllium-bench-world-", dir=args.temp_dir))
    log_path = Path(args.log_dir) / f"server-{players}.log" if args.log_dir else None
    if log_path is not None:
        log_path.parent.mkdir(parents=True, exist_ok=True)

    env = os.environ.copy()
    env.update(
        {
            "RUST_LOG": args.rust_log,
            "BERYLLIUM_BIND_ADDRESS": args.bind,
            "BERYLLIUM_PORT": str(port),
            "BERYLLIUM_WORLD_DIR": str(world_dir),
            "BERYLLIUM_MAX_PLAYERS": str(max(players, args.max_players)),
            "BERYLLIUM_VIEW_DISTANCE": str(args.view_distance),
            "BERYLLIUM_ONLINE_MODE": "false",
            "BERYLLIUM_USE_IO_URING": "true" if args.io_uring else "false",
            "BERYLLIUM_STORAGE_COMPRESSION": args.compression,
        }
    )
    if args.server_prefix:
        command = args.server_prefix.split() + [str(server_binary)]
    else:
        command = [str(server_binary)]
    print(
        f"[benchmark] spawning server for {players} players on {args.bind}:{port} "
        f"(world={world_dir})",
        file=sys.stderr,
        flush=True,
    )
    server = subprocess.Popen(
        command,
        cwd=str(ROOT),
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    collector = ServerLogCollector(server)
    collector.start()

    rss_samples: list[tuple[float, int]] = []
    result: dict = {
        "players": players,
        "port": port,
        "mode": args.mode,
        "duration_seconds": args.duration,
        "ramp_up_seconds": args.ramp_up,
        "server_binary": str(server_binary),
    }

    try:
        if not wait_for_server(args.bind, port, server, timeout=args.startup_timeout):
            raise RuntimeError("server failed to start or bind the benchmark port")

        # Let the server settle and emit at least one baseline profile line.
        time.sleep(args.settle)

        load_start = time.monotonic()
        load_cmd = [
            sys.executable,
            str(LOADTEST),
            "--host",
            args.bind,
            "--port",
            str(port),
            "--bots",
            str(players),
            "--duration",
            str(args.duration),
            "--ramp-up",
            str(args.ramp_up),
            "--mode",
            args.mode,
            "--move-hz",
            str(args.move_hz),
            "--spread",
            str(args.spread),
            "--json",
        ]
        load = subprocess.Popen(
            load_cmd,
            cwd=str(ROOT),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        peak_rss_kb = 0
        while load.poll() is None:
            rss_kb = read_rss_kb(server.pid)
            if rss_kb > 0:
                rss_samples.append((time.monotonic(), rss_kb))
                peak_rss_kb = max(peak_rss_kb, rss_kb)
            if server.poll() is not None:
                break
            time.sleep(args.rss_interval)
        load_end = time.monotonic()
        load_stdout, load_stderr = load.communicate(timeout=args.load_timeout)

        # Allow a final profile line to flush after clients disconnect.
        time.sleep(0.3)
        rss_kb = read_rss_kb(server.pid)
        if rss_kb > 0:
            rss_samples.append((time.monotonic(), rss_kb))
            peak_rss_kb = max(peak_rss_kb, rss_kb)
        if not rss_samples:
            peak_rss_kb = read_rss_kb(server.pid)
        result["server_rss_peak_kb"] = peak_rss_kb
        result["server_rss_peak_mb"] = round(peak_rss_kb / 1024.0, 2)

        try:
            load_json = json.loads(load_stdout.strip().splitlines()[-1])
            result["loadtest"] = load_json
        except (ValueError, IndexError):
            result["loadtest"] = {
                "raw_stdout": load_stdout,
                "raw_stderr": load_stderr,
                "exit_code": load.returncode,
            }

        # Steady window: after ramp-up plus a short stabilization slice.
        steady_start = load_start + args.ramp_up + min(1.0, args.duration * 0.2)
        samples = collector.snapshot_samples()
        steady = [s for s in samples if steady_start <= s.wall_time <= load_end]
        if not steady:
            steady = samples[-max(1, len(samples)) :]
        if steady:
            result["profile_samples"] = len(steady)
            result["tps_avg"] = round(sum(s.tps for s in steady) / len(steady), 3)
            result["tps_min"] = round(min(s.tps for s in steady), 3)
            result["tps_last"] = round(steady[-1].tps, 3)
            result["p95_ms_max"] = round(max(s.p95_ms for s in steady), 3)
            result["p99_ms_avg"] = round(sum(s.p99_ms for s in steady) / len(steady), 3)
            result["p99_ms_max"] = round(max(s.p99_ms for s in steady), 3)
            result["region_ram_mb_max"] = round(max(s.ram_bytes for s in steady) / (1024 * 1024), 2)
            result["region_alloc_bytes_tick_max"] = max(s.alloc_bytes_tick for s in steady)
            result["loaded_chunks_max"] = max(s.loaded_chunks for s in steady)
            result["active_entities_max"] = max(s.active_entities for s in steady)
            result["region_count"] = len({(s.region_x, s.region_z) for s in steady})
        else:
            result["profile_samples"] = 0

        if log_path is not None:
            log_path.write_text("\n".join(collector.snapshot_lines()) + "\n", encoding="utf-8")
            result["server_log"] = str(log_path)

        load_errors = (
            result.get("loadtest", {}).get("errors", 0)
            if isinstance(result.get("loadtest"), dict)
            else 0
        )
        result["ok"] = bool(
            load.returncode == 0
            and result.get("profile_samples", 0) > 0
            and load_errors == 0
        )
        if load.returncode != 0:
            result["loadtest_exit_code"] = load.returncode
            if load_stderr:
                result["loadtest_stderr_tail"] = "\n".join(load_stderr.splitlines()[-10:])
    except Exception as error:  # noqa: BLE001 - report into benchmark result
        result["ok"] = False
        result["error"] = f"{type(error).__name__}: {error}"
        result["server_log_tail"] = "\n".join(collector.snapshot_lines()[-30:])
    finally:
        if server.poll() is None:
            server.send_signal(signal.SIGINT)
            try:
                server.wait(timeout=args.shutdown_timeout)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=5)
        if collector._thread is not None:
            collector._thread.join(timeout=2)
        if not args.keep_world:
            shutil.rmtree(world_dir, ignore_errors=True)
    return result


def print_results(results: list[dict]) -> None:
    print()
    print("=== Beryllium Benchmark Results ===")
    header = (
        f"{'players':>7} {'ok':>5} {'tps_avg':>8} {'tps_min':>8} {'p99_ms_max':>10} "
        f"{'p95_ms_max':>10} {'rss_mb':>8} {'region_ram_mb':>13} {'alloc/tick':>11} "
        f"{'loaded_chunks':>13}"
    )
    print(header)
    print("-" * len(header))
    for item in results:
        print(
            f"{item.get('players', 0):>7} "
            f"{str(item.get('ok', False)):>5} "
            f"{item.get('tps_avg', 0):>8.2f} "
            f"{item.get('tps_min', 0):>8.2f} "
            f"{item.get('p99_ms_max', 0):>10.2f} "
            f"{item.get('p95_ms_max', 0):>10.2f} "
            f"{item.get('server_rss_peak_mb', 0):>8.2f} "
            f"{item.get('region_ram_mb_max', 0):>13.2f} "
            f"{item.get('region_alloc_bytes_tick_max', 0):>11} "
            f"{item.get('loaded_chunks_max', 0):>13}"
        )
        if "error" in item:
            print(f"    error: {item['error']}")
        load = item.get("loadtest")
        if isinstance(load, dict) and "connected" in load:
            print(
                f"    loadtest: connected={load.get('connected')}/{load.get('bots')} "
                f"errors={load.get('errors')} keepalives={load.get('keepalives')} "
                f"moves={load.get('moves_sent')} "
                f"rx_pkts={load.get('packets_received')} "
                f"tx_mb={load.get('bytes_sent', 0) / 1e6:.2f} "
                f"rx_mb={load.get('bytes_received', 0) / 1e6:.2f}"
            )


def main() -> int:
    parser = argparse.ArgumentParser(description="Beryllium benchmark runner")
    parser.add_argument("--players", default="100,500", help="Comma-separated player counts")
    parser.add_argument("--duration", type=float, default=10.0, help="Steady seconds per step")
    parser.add_argument("--ramp-up", type=float, default=5.0, help="Bot ramp-up seconds")
    parser.add_argument("--mode", choices=("play", "status"), default="play", help="Bot mode")
    parser.add_argument("--move-hz", type=float, default=2.0, help="Bot movement rate")
    parser.add_argument("--spread", type=float, default=1024.0, help="Bot grid spread (blocks)")
    parser.add_argument("--bind", default="127.0.0.1", help="Server bind address")
    parser.add_argument("--port", type=int, default=25600, help="Base server port")
    parser.add_argument("--view-distance", type=int, default=10, help="Server view distance")
    parser.add_argument("--max-players", type=int, default=1500, help="Configured max players")
    parser.add_argument("--compression", default="lz4", help="Storage compression (none|lz4|zstd)")
    parser.add_argument(
        "--io-uring", action=argparse.BooleanOptionalAction, default=True, help="Enable io_uring"
    )
    parser.add_argument(
        "--server-bin", default=str(ROOT / "target" / "release" / "beryllium"), help="Server binary"
    )
    parser.add_argument(
        "--server-prefix",
        default="",
        help="Optional wrapper command prefix, e.g. 'taskset -c 0-2' or 'docker run ...'",
    )
    parser.add_argument("--build", action="store_true", help="Build release binary if missing")
    parser.add_argument("--rust-log", default="info", help="RUST_LOG level for server")
    parser.add_argument("--startup-timeout", type=float, default=20.0, help="Server startup timeout")
    parser.add_argument("--load-timeout", type=float, default=120.0, help="Loadtest wait timeout")
    parser.add_argument("--shutdown-timeout", type=float, default=15.0, help="Graceful stop timeout")
    parser.add_argument("--settle", type=float, default=0.5, help="Baseline settle seconds")
    parser.add_argument("--rss-interval", type=float, default=0.25, help="RSS sampling interval")
    parser.add_argument("--temp-dir", default=None, help="Parent dir for temporary worlds")
    parser.add_argument("--log-dir", default=None, help="Directory to save server logs")
    parser.add_argument("--keep-world", action="store_true", help="Do not delete benchmark worlds")
    parser.add_argument("--output", default=None, help="Write JSON results to this path")
    args = parser.parse_args()

    try:
        player_counts = [int(part.strip()) for part in args.players.split(",") if part.strip()]
    except ValueError:
        parser.error("--players must be comma-separated integers")
    if not player_counts or any(count <= 0 for count in player_counts):
        parser.error("player counts must be positive")
    if args.mode == "status" and args.duration > 0:
        # Status bots run one ping/pong cycle; duration still bounds wall time via ramp.
        pass

    server_binary = Path(args.server_bin)
    if not ensure_server_binary(server_binary, args.build):
        return 2

    results: list[dict] = []
    for index, players in enumerate(player_counts):
        result = run_step(players, index, args, server_binary)
        results.append(result)
        if args.output:
            output_path = Path(args.output)
            output_path.parent.mkdir(parents=True, exist_ok=True)
            output_path.write_text(
                json.dumps(
                    {
                        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                        "host": {
                            "platform": sys.platform,
                            "python": sys.version.split()[0],
                            "cpu_count": os.cpu_count(),
                        },
                        "results": results,
                    },
                    indent=2,
                )
                + "\n",
                encoding="utf-8",
            )

    print_results(results)
    return 0 if all(item.get("ok") for item in results) else 1


if __name__ == "__main__":
    sys.exit(main())
