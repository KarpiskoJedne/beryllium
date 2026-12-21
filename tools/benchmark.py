"""Beryllium benchmarking utilities.

Usage:
    python tools/benchmark.py --help
"""

from __future__ import annotations

import argparse
import sys


def main() -> int:
    parser = argparse.ArgumentParser(description="Beryllium benchmark runner")
    parser.add_argument("--tps", type=float, default=20.0, help="Target TPS")
    parser.add_argument("--players", type=int, default=100, help="Target player count")
    args = parser.parse_args()

    print(f"Benchmark config: target_tps={args.tps}, players={args.players}")
    print("Benchmark runner not yet implemented - use tools/loadtest/loadtest.py for load testing.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
