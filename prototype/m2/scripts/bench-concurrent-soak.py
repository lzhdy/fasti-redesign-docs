#!/usr/bin/env python3
"""Run the Rust concurrent soak and record wall time plus peak child RSS."""

import argparse
import json
from pathlib import Path
import resource
import subprocess
import sys
import time


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--seconds", type=int, default=600)
    parser.add_argument("--producers", type=int, default=4)
    parser.add_argument("--bus-capacity", type=int, default=1024)
    parser.add_argument("--max-batch", type=int, default=64)
    parser.add_argument("--output", type=Path)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = Path(__file__).resolve().parent.parent
    binary = root / "target" / "release" / "fasti-bench"
    if not binary.exists():
        print(f"missing benchmark binary: {binary}", file=sys.stderr)
        return 2

    command = [
        str(binary),
        "--mode",
        "concurrent-soak",
        "--soak-seconds",
        str(args.seconds),
        "--producers",
        str(args.producers),
        "--bus-capacity",
        str(args.bus_capacity),
        "--max-batch",
        str(args.max_batch),
    ]
    output = args.output
    if output is not None:
        output.parent.mkdir(parents=True, exist_ok=True)
        handle = output.open("w", encoding="utf-8")
    else:
        handle = None

    started = time.monotonic()
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    assert process.stdout is not None
    for line in process.stdout:
        print(line, end="")
        if handle is not None:
            handle.write(line)
            handle.flush()
    return_code = process.wait()
    wall_seconds = time.monotonic() - started
    peak_rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    peak_rss_bytes = peak_rss if sys.platform == "darwin" else peak_rss * 1024
    summary = {
        "return_code": return_code,
        "wall_seconds": round(wall_seconds, 3),
        "peak_rss_bytes": peak_rss_bytes,
        "command": command,
    }
    summary_line = "soak_wrapper: " + json.dumps(summary, ensure_ascii=False)
    print(summary_line)
    if handle is not None:
        handle.write(summary_line + "\n")
        handle.close()
    return return_code


if __name__ == "__main__":
    raise SystemExit(main())
