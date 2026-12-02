#!/usr/bin/env python3
"""Benchmark Python -> Rust IPC round trips through stdin/stdout."""

from __future__ import annotations

import argparse
import json
import platform
import subprocess
import sys
import time
from pathlib import Path
from typing import Sequence


def percentile(sorted_samples: Sequence[int], numerator: int, denominator: int) -> int:
    if not sorted_samples:
        return 0
    index = min(
        len(sorted_samples) - 1,
        (len(sorted_samples) - 1) * numerator // denominator,
    )
    return sorted_samples[index]


def summarize(samples: Sequence[int], elapsed_ns: int) -> dict[str, float | int]:
    ordered = sorted(samples)
    count = len(ordered)
    return {
        "count": count,
        "p50_ns": percentile(ordered, 50, 100),
        "p95_ns": percentile(ordered, 95, 100),
        "p99_ns": percentile(ordered, 99, 100),
        "p999_ns": percentile(ordered, 999, 1000),
        "max_ns": ordered[-1] if ordered else 0,
        "ops_per_sec": (count * 1_000_000_000 / elapsed_ns) if elapsed_ns else 0.0,
    }


def round_trip(process: subprocess.Popen[str], request_id: int) -> int:
    start = time.perf_counter_ns()
    assert process.stdin is not None
    assert process.stdout is not None
    process.stdin.write(f"{request_id}\n")
    process.stdin.flush()
    response = process.stdout.readline().strip()
    elapsed = time.perf_counter_ns() - start
    if response != str(request_id):
        raise RuntimeError(f"IPC response mismatch: expected {request_id}, got {response!r}")
    return elapsed


def default_exe() -> Path:
    root = Path(__file__).resolve().parents[1]
    windows_exe = root / "target" / "release" / "fasti-bench.exe"
    if windows_exe.exists():
        return windows_exe
    return root / "target" / "release" / "fasti-bench"


def run_benchmark(exe: Path, iterations: int, warmup: int) -> dict[str, object]:
    process = subprocess.Popen(
        [str(exe), "--mode", "ipc-echo"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    try:
        for request_id in range(warmup):
            round_trip(process, request_id)

        samples: list[int] = []
        start = time.perf_counter_ns()
        for offset in range(iterations):
            samples.append(round_trip(process, warmup + offset))
        elapsed_ns = time.perf_counter_ns() - start
    finally:
        if process.stdin is not None:
            process.stdin.close()
        process.wait(timeout=10)

    stderr = process.stderr.read() if process.stderr is not None else ""
    if process.returncode != 0:
        raise RuntimeError(f"Rust IPC process failed with {process.returncode}: {stderr}")

    return {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "exe": str(exe),
        "warmup": warmup,
        "elapsed_ns": elapsed_ns,
        **summarize(samples, elapsed_ns),
    }


def self_test() -> None:
    stats = summarize(list(range(1, 101)), 1_000_000_000)
    assert stats["count"] == 100
    assert stats["p50_ns"] == 50
    assert stats["p99_ns"] == 99
    assert stats["p999_ns"] == 99
    assert stats["max_ns"] == 100
    assert stats["ops_per_sec"] == 100.0
    print("self-test: ok")


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=default_exe())
    parser.add_argument("--iterations", type=int, default=10_000)
    parser.add_argument("--warmup", type=int, default=1_000)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        self_test()
        return 0
    if args.iterations <= 0 or args.warmup < 0:
        raise SystemExit("--iterations must be > 0 and --warmup must be >= 0")
    if not args.exe.exists():
        raise SystemExit(f"Rust benchmark executable not found: {args.exe}")

    result = run_benchmark(args.exe, args.iterations, args.warmup)
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print("FasTI Python -> Rust IPC benchmark")
        print(
            "count={count} p50={p50_ns:.3f}us p95={p95_ns:.3f}us "
            "p99={p99_ns:.3f}us p99.9={p999_ns:.3f}us max={max_ns:.3f}us "
            "throughput={ops_per_sec:.0f}/s".format(
                count=result["count"],
                p50_ns=result["p50_ns"] / 1_000,
                p95_ns=result["p95_ns"] / 1_000,
                p99_ns=result["p99_ns"] / 1_000,
                p999_ns=result["p999_ns"] / 1_000,
                max_ns=result["max_ns"] / 1_000,
                ops_per_sec=result["ops_per_sec"],
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
