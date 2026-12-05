#!/usr/bin/env bash
# M44.5 独立关系对照验收（工单 §3.6 / §4.4）。
#
# 刻意**不进** `scripts/ci-smoke.sh`、**不进** `.github/workflows/ci.yml`：ci-smoke 的
# trace hash 基线（10618009838705198424）不得被关系路径污染。本脚本承载关系条件对照，
# 产出独立的 `contrast_trace_hash`，由本脚本复验并打印，供 closure / 文档记录。
#
# 用法：
#   bash scripts/m44-relationship-contrast.sh                # 跑两次并要求哈希一致
#   bash scripts/m44-relationship-contrast.sh --expect <h>   # 额外要求哈希等于 <h>
set -euo pipefail

cd "$(dirname "$0")/.."

EXPECT=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --expect)
      EXPECT="${2:-}"
      shift 2
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

OUT_A="$(mktemp)"
OUT_B="$(mktemp)"
STATE_A="$(mktemp -d)"
STATE_B="$(mktemp -d)"
cleanup() {
  rm -f "$OUT_A" "$OUT_B"
  rm -rf "$STATE_A" "$STATE_B"
}
trap cleanup EXIT

cargo build --release -p fasti-bench --bin relationship-contrast

# 状态文件路径由本脚本命名并传入：bin 属于生产代码，按 M39.5 冻结边界不得出现状态文件
# 名字面量、也不得调用任何写文件 API（含 create_dir）。
mkdir -p "$STATE_A" "$STATE_B"

./target/release/relationship-contrast --state-file "$STATE_A/memory.fasti" > "$OUT_A"
./target/release/relationship-contrast --state-file "$STATE_B/memory.fasti" > "$OUT_B"

python3 - "$OUT_A" "$OUT_B" "$EXPECT" <<'PY'
import json
import sys

first = json.load(open(sys.argv[1], encoding="utf-8"))
second = json.load(open(sys.argv[2], encoding="utf-8"))
expect = sys.argv[3]

assert first["passed"] is True, first
assert second["passed"] is True, second
assert first["contrast_trace_hash"] == second["contrast_trace_hash"], (
    first["contrast_trace_hash"],
    second["contrast_trace_hash"],
)
if expect:
    assert str(first["contrast_trace_hash"]) == expect, (
        first["contrast_trace_hash"],
        expect,
    )

weights = [item["relation_weight_bp"] for item in first["conditions"]]
cautious = [item["cautious_relationship_bp"] for item in first["conditions"]]
benefits = [item["cautious_total_benefit"] for item in first["conditions"]]
assert weights == [1500, 500, 0, 500], weights
assert cautious == weights, (cautious, weights)
assert all(item["non_cautious_relationship_bp"] == 0 for item in first["conditions"]), first
assert any(left != right for left, right in zip(benefits, benefits[1:])), benefits
assert first["neutral"]["cautious_relationship_bp"] == 0, first["neutral"]
assert first["neutral"]["relation_key"] == 0, first["neutral"]
assert all(item["counter_count"] == 0 for item in first["restored"]), first["restored"]
assert first["recovery_reason_union"] & 1, first["recovery_reason_union"]
assert first["no_leak_self_model"] is True, first
assert first["no_leak_identity_registry"] is True, first
assert first["no_leak_growth_registry"] is True, first
assert first["no_leak_goals"] is True, first
assert first["no_leak_identity_hints"] is True, first
assert first["no_leak_growth_view_labels"] is True, first

print(
    "RELATIONSHIP CONTRAST: conditions=%d restored=%d audit_events=%d "
    "final_action_kind_differs=%s contrast_trace_hash=%d OK"
    % (
        len(first["conditions"]),
        len(first["restored"]),
        first["audit_events"],
        first["final_action_kind_differs"],
        first["contrast_trace_hash"],
    )
)
PY
