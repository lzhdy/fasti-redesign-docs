#!/usr/bin/env python3
"""Benchmark Python -> Rust maintenance worker IPC and accept/resume cycles."""

from __future__ import annotations

import argparse
import json
import platform
import sys
import tempfile
import time
from pathlib import Path
from typing import Sequence

from maintenance_client import MaintenanceClient, default_exe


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


def status_round_trip(client: MaintenanceClient) -> int:
    start = time.perf_counter_ns()
    client.status()
    return time.perf_counter_ns() - start


def accept_resume_cycle(client: MaintenanceClient, task_ids: Sequence[int]) -> int:
    start = time.perf_counter_ns()
    client.accept(task_ids)
    client.resume()
    return time.perf_counter_ns() - start


def run_benchmark(
    exe: Path, iterations: int, warmup: int, batch_size: int
) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="fasti-m15-bench-") as directory:
        path = Path(directory) / "memory.txt"
        path.write_text("1,0,1,10,5000\n", encoding="utf-8")
        with MaintenanceClient(path, exe) as client:
            for _ in range(warmup):
                status_round_trip(client)

            status_samples: list[int] = []
            start = time.perf_counter_ns()
            for _ in range(iterations):
                status_samples.append(status_round_trip(client))
            status_elapsed = time.perf_counter_ns() - start

            cycle_samples: list[int] = []
            next_task_id = 1
            start = time.perf_counter_ns()
            for _ in range(iterations):
                task_ids = list(range(next_task_id, next_task_id + batch_size))
                next_task_id += batch_size
                cycle_samples.append(accept_resume_cycle(client, task_ids))
            cycle_elapsed = time.perf_counter_ns() - start
            final_status = client.status()

    return {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "exe": str(exe),
        "iterations": iterations,
        "warmup": warmup,
        "batch_size": batch_size,
        "final_last_task_id": int(final_status["last_task_id"]),
        "final_pending": int(final_status["pending"]),
        "status": summarize(status_samples, status_elapsed),
        "accept_resume": summarize(cycle_samples, cycle_elapsed),
    }


def self_test() -> None:
    stats = summarize(list(range(1, 101)), 1_000_000_000)
    assert stats["count"] == 100
    assert stats["p50_ns"] == 50
    assert stats["p99_ns"] == 99
    assert stats["p999_ns"] == 99
    assert stats["max_ns"] == 100
    assert stats["ops_per_sec"] == 100.0
    print("maintenance-bench-self-test: ok")


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=default_exe())
    parser.add_argument("--iterations", type=int, default=200)
    parser.add_argument("--warmup", type=int, default=20)
    parser.add_argument("--batch-size", type=int, default=8)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args(argv)


def format_stats(name: str, stats: dict[str, float | int]) -> str:
    return (
        f"{name}: count={stats['count']} p50={stats['p50_ns'] / 1_000:.3f}us "
        f"p95={stats['p95_ns'] / 1_000:.3f}us p99={stats['p99_ns'] / 1_000:.3f}us "
        f"p99.9={stats['p999_ns'] / 1_000:.3f}us max={stats['max_ns'] / 1_000:.3f}us "
        f"throughput={stats['ops_per_sec']:.0f}/s"
    )


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        self_test()
        return 0
    if args.iterations <= 0 or args.warmup < 0 or args.batch_size <= 0:
        raise SystemExit(
            "--iterations must be > 0, --warmup >= 0, and --batch-size > 0"
        )
    if not args.exe.exists():
        raise SystemExit(f"maintenance worker not found: {args.exe}")

    result = run_benchmark(args.exe, args.iterations, args.warmup, args.batch_size)
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print("FasTI M15 Python -> Rust maintenance worker benchmark")
        print(
            f"iterations={args.iterations} warmup={args.warmup} "
            f"batch_size={args.batch_size} final_last_task_id={result['final_last_task_id']} "
            f"final_pending={result['final_pending']}"
        )
        print(format_stats("maintenance_worker_status", result["status"]))
        print(format_stats("maintenance_worker_accept_resume", result["accept_resume"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
