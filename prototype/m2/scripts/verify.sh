#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo build --workspace --all-targets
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

# PR 阻断级短烟测统一复用 ci-smoke.sh，避免 PR 与 release 两套断言漂移。
./scripts/ci-smoke.sh

# M25 L2/L3 tick 微基准：L2 p99 < 50ms，L3 p99 < 100ms。
BENCH_OUT="$(mktemp)"
BENCH_STATE="$(mktemp -d)"
cleanup() {
  rm -f "$BENCH_OUT"
  rm -rf "$BENCH_STATE"
}
trap cleanup EXIT
cargo run --release -p fasti-autonomy bench --iterations 20000 --state-dir "$BENCH_STATE" | tee "$BENCH_OUT"
python3 - "$BENCH_OUT" <<'PY'
import json, sys
report = json.load(open(sys.argv[1], encoding="utf-8"))
assert report["cognitive_tick"]["p99_ns"] < 50_000_000, report
assert report["regulation_tick"]["p99_ns"] < 100_000_000, report
print("AUTONOMY BENCH: L2/L3 budgets OK")
PY

cargo build --release -p fasti-maintenance --bins
python3 scripts/maintenance_client.py --self-test
python3 scripts/bench-python-maintenance.py --self-test
python3 scripts/maintenance_resilience.py self-test
python3 scripts/bench-python-maintenance.py --iterations 200 --warmup 20 --batch-size 8
python3 scripts/bench-python-ipc.py --self-test
python3 scripts/bench-python-ipc.py --iterations 1000 --warmup 100
