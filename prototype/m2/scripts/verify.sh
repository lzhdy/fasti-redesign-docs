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

# M24 sandbox+learning 20,000 次烟测：行动数/学习更新数必须与迭代数同量级。
# 若 bench 仍是 Runtime 空转模式（计数停留在个位数/低十位），明确失败并报告主控，不得判通过。
SANDBOX_OUT="$(mktemp)"
trap 'rm -f "$SANDBOX_OUT"' EXIT
cargo run --release -p fasti-bench -- --mode sandbox --iterations 20000 | tee "$SANDBOX_OUT"
if ! grep -q '^iterations=20000$' "$SANDBOX_OUT"; then
  echo "SANDBOX SMOKE: 输出缺少 iterations=20000" >&2
  exit 1
fi
sandbox_actions="$(grep -o 'sandbox_actions=[0-9]*' "$SANDBOX_OUT" | tail -1 | cut -d= -f2)"
learning_updates="$(grep -o 'learning_updates=[0-9]*' "$SANDBOX_OUT" | tail -1 | cut -d= -f2)"
sandbox_actions="${sandbox_actions:-0}"
learning_updates="${learning_updates:-0}"
if [ "$sandbox_actions" -lt 2000 ] || [ "$learning_updates" -lt 2000 ]; then
  echo "SANDBOX SMOKE: sandbox_actions=${sandbox_actions} learning_updates=${learning_updates} 未与 iterations=20000 同量级（阈值 2000），疑似 Runtime 空转模式，停止并报告主控" >&2
  exit 1
fi
echo "SANDBOX SMOKE: iterations=20000 sandbox_actions=${sandbox_actions} learning_updates=${learning_updates} OK"

cargo build --release -p fasti-maintenance --bins
python3 scripts/maintenance_client.py --self-test
python3 scripts/bench-python-maintenance.py --self-test
python3 scripts/maintenance_resilience.py self-test
python3 scripts/bench-python-maintenance.py --iterations 200 --warmup 20 --batch-size 8
python3 scripts/bench-python-ipc.py --self-test
python3 scripts/bench-python-ipc.py --iterations 1000 --warmup 100
