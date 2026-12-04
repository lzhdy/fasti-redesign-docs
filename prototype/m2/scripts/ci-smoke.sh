#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

SANDBOX_OUT="$(mktemp)"
AUTONOMY_OUT="$(mktemp)"
AUTONOMY_STATE="$(mktemp -d)"
cleanup() {
  rm -f "$SANDBOX_OUT" "$AUTONOMY_OUT"
  rm -rf "$AUTONOMY_STATE"
}
trap cleanup EXIT

# PR 短烟测：确认沙箱行动和学习更新真实发生，不放 Runtime 空转通过。
cargo run --release -p fasti-bench -- --mode sandbox --iterations 20000 | tee "$SANDBOX_OUT"
python3 - "$SANDBOX_OUT" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert "iterations=20000" in text, text

def value(name):
    marker = f"{name}="
    for line in reversed(text.splitlines()):
        if line.startswith(marker):
            return int(line.removeprefix(marker))
    return 0

sandbox_actions = value("sandbox_actions")
learning_updates = value("learning_updates")
assert sandbox_actions >= 2000, text
assert learning_updates >= 2000, text
print(f"SANDBOX SMOKE: sandbox_actions={sandbox_actions} learning_updates={learning_updates} OK")
PY

# PR 短 autonomy 烟测：1000 tick，覆盖重启、目标不丢不重、报告 passed。
cargo run --release -p fasti-autonomy -- \
  --ticks 1000 \
  --tick-ms 20 \
  --restart-ms 140 \
  --decision-ms 40 \
  --goal-cooldown-ms 500 \
  --progress-sec 3600 \
  --state-dir "$AUTONOMY_STATE" | tee "$AUTONOMY_OUT"
python3 - "$AUTONOMY_OUT" <<'PY'
import json, sys
report = json.load(open(sys.argv[1], encoding="utf-8"))
assert report["passed"] is True, report
assert report["restarts"] > 0, report
assert report["lost_goals"] == 0, report
assert report["duplicate_completions"] == 0, report
assert report["sandbox_actions"] > 0, report
assert report["learning_updates"] > 0, report
assert report["self_model_faults"] == 0, report
assert report["other_model_faults"] == 0, report
assert report["social_mirror_faults"] == 0, report
print("AUTONOMY SMOKE: restart/recovery/bounds/model-fault baseline OK")
PY
