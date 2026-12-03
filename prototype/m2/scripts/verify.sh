#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo test --workspace
cargo run --release -p fasti-bench -- --iterations 200000
cargo run --release -p fasti-bench -- --mode burst --iterations 1000 --burst-size 128 --bus-capacity 32
cargo run --release -p fasti-bench -- --mode concurrent --producers 4 --iterations 10000 --bus-capacity 256 --max-batch 64
cargo run --release -p fasti-bench -- --mode scheduled --iterations 10000 --burst-size 64 --bus-capacity 1024 --preload-percent 80
cargo run --release -p fasti-bench -- --mode ports --iterations 2000
cargo run --release -p fasti-bench -- --mode memory --iterations 2000
cargo run --release -p fasti-bench -- --mode maintenance --iterations 100
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 20 --batch-size 8
cargo run --release -p fasti-bench -- --mode maintenance-journal --iterations 20 --batch-size 8
cargo run --release -p fasti-bench -- --mode maintenance-journal-compact --iterations 20 --journal-tasks 50000
cargo run --release -p fasti-bench -- --mode goals --iterations 20000
cargo run --release -p fasti-bench -- --mode attention --iterations 20000
cargo run --release -p fasti-bench -- --mode decision --iterations 20000
cargo build --release -p fasti-maintenance --bins
python3 scripts/maintenance_client.py --self-test
python3 scripts/bench-python-maintenance.py --self-test
python3 scripts/maintenance_resilience.py self-test
python3 scripts/bench-python-maintenance.py --iterations 200 --warmup 20 --batch-size 8
python3 scripts/bench-python-ipc.py --self-test
python3 scripts/bench-python-ipc.py --iterations 1000 --warmup 100
