#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo test --workspace
cargo run --release -p fasti-bench -- --iterations 200000
cargo run --release -p fasti-bench -- --mode burst --iterations 1000 --burst-size 128 --bus-capacity 32
python3 scripts/bench-python-ipc.py --self-test
python3 scripts/bench-python-ipc.py --iterations 1000 --warmup 100
