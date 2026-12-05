#!/usr/bin/env bash
# M45.6 磁盘与权限故障注入 + 压缩失败路径实测。
#
# 口径（工单 §3.7）：**独立脚本，不进 ci-smoke、不进 ci.yml、不改既有断言**。
# 本脚本只在 work-dir 内自建状态目录并注入故障；它不接受任何外部状态目录参数，
# 因此不会写生产状态目录。默认不清理（保留现场供审计），用 --clean 清理。
#
# 用法：
#   bash scripts/fault-injection.sh [--work-dir PATH] [--ticks N] [--clean]
#
# 退出码：0 全部场景符合预期；1 任一场景不符合预期或前置条件不满足。
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
M2_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
BIN="${AUTONOMY_BIN:-${M2_DIR}/target/release/fasti-autonomy}"
COMMON=(--tick-ms 20 --restart-ms 140 --decision-ms 40 --goal-cooldown-ms 500 --progress-sec 3600)

WORK_DIR=""
TICKS=16000
CLEAN=false

while [[ $# -gt 0 ]]; do
  case "$1" in
    --work-dir) WORK_DIR="${2:-}"; shift 2 ;;
    --ticks) TICKS="${2:-16000}"; shift 2 ;;
    --clean) CLEAN=true; shift ;;
    -h|--help) sed -n '2,16p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "fault-injection: unknown argument: $1" >&2; exit 1 ;;
  esac
done

fail() { echo "FAULT_INJECTION: passed=false reason=$1" >&2; exit 1; }

if [[ -z "${WORK_DIR}" ]]; then
  WORK_DIR="$(mktemp -d)"
fi
mkdir -p "${WORK_DIR}" || fail "cannot create work dir ${WORK_DIR}"
SESSION="${WORK_DIR}/session-$(date +%s)"
mkdir -p "${SESSION}" || fail "cannot create session dir ${SESSION}"

if [[ ! -x "${BIN}" ]]; then
  (cd "${M2_DIR}" && cargo build --release -p fasti-autonomy >/dev/null 2>&1) \
    || fail "cannot build fasti-autonomy release binary"
fi
[[ -x "${BIN}" ]] || fail "autonomy binary not found: ${BIN}"

PASSED_SCENARIOS=0
TOTAL_SCENARIOS=0

# 断言辅助：进程不得崩溃（无信号、无 panic）。
assert_no_crash() {
  local exit_code="$1" err_file="$2" label="$3"
  if [[ "${exit_code}" -ge 128 ]]; then
    fail "${label}: process died from a signal (exit ${exit_code})"
  fi
  if grep -q "panicked at" "${err_file}"; then
    fail "${label}: process panicked"
  fi
}

field() {
  python3 -c '
import json,sys
data = json.load(open(sys.argv[1]))
value = data.get(sys.argv[2])
print("null" if value is None else value)
' "$1" "$2"
}

run_autonomy() {
  local state_dir="$1" ticks="$2" out="$3" err="$4"
  "${BIN}" --ticks "${ticks}" "${COMMON[@]}" --state-dir "${state_dir}" > "${out}" 2> "${err}"
  echo $?
}

# ---------------------------------------------------------------- 场景 1
# 目录只读（append 仍可写、压缩的临时文件 + rename 不可用）→ 压缩失败路径必须被计数，
# journal 继续增长（不静默丢弃），进程不崩溃。
TOTAL_SCENARIOS=$((TOTAL_SCENARIOS + 1))
S1="${SESSION}/s1-readonly-dir"
mkdir -p "${S1}"
base_exit="$(run_autonomy "${S1}" 200 "${SESSION}/s1-base.json" "${SESSION}/s1-base.err")"
[[ "${base_exit}" -eq 0 ]] || fail "s1: baseline run exit ${base_exit}"
chmod 500 "${S1}"
s1_exit="$(run_autonomy "${S1}" "${TICKS}" "${SESSION}/s1-fault.json" "${SESSION}/s1-fault.err")"
assert_no_crash "${s1_exit}" "${SESSION}/s1-fault.err" "s1"
chmod 700 "${S1}"

s1_passed="$(field "${SESSION}/s1-fault.json" passed)"
s1_compaction="$(field "${SESSION}/s1-fault.json" max_compaction_failures)"
s1_journal="$(field "${SESSION}/s1-fault.json" max_learning_journal_lines)"
s1_store_faults="$(python3 -c '
import json,sys
d = json.load(open(sys.argv[1]))
print(d.get("learning_store_failures",0)+d.get("goal_store_failures",0)+d.get("memory_write_failures",0))
' "${SESSION}/s1-fault.json")"

[[ "${s1_passed}" == "False" ]] || fail "s1: expected passed=false under a read-only state dir, got ${s1_passed}"
[[ "${s1_compaction}" != "null" && "${s1_compaction}" -gt 0 ]] \
  || fail "s1: expected max_compaction_failures > 0, got ${s1_compaction}"
[[ "${s1_journal}" != "null" && "${s1_journal}" -gt 1024 ]] \
  || fail "s1: expected max_learning_journal_lines > 1024 (increase --ticks), got ${s1_journal}"
[[ "${s1_store_faults}" -gt 0 ]] || fail "s1: expected at least one store fault, got ${s1_store_faults}"

"${BIN}" status --state-dir "${S1}" --report "${SESSION}/s1-fault.json" \
  > "${SESSION}/s1-status.json" 2>"${SESSION}/s1-status.err"
s1_status_exit=$?
[[ "${s1_status_exit}" -eq 1 ]] || fail "s1: status exit ${s1_status_exit}, expected 1"
grep -q "compaction threshold" "${SESSION}/s1-status.json" \
  || fail "s1: status did not report the compaction threshold"

PASSED_SCENARIOS=$((PASSED_SCENARIOS + 1))
echo "FAULT_INJECTION_SCENARIO: name=readonly-dir-compaction passed=true exit=${s1_exit} compaction_failures=${s1_compaction} journal_lines=${s1_journal} store_faults=${s1_store_faults} status_exit=${s1_status_exit}"

# ---------------------------------------------------------------- 场景 2
# 单个状态文件只读（目录可写）→ 追加失败必须被计数，进程不崩溃。
TOTAL_SCENARIOS=$((TOTAL_SCENARIOS + 1))
S2="${SESSION}/s2-readonly-file"
mkdir -p "${S2}"
base_exit="$(run_autonomy "${S2}" 200 "${SESSION}/s2-base.json" "${SESSION}/s2-base.err")"
[[ "${base_exit}" -eq 0 ]] || fail "s2: baseline run exit ${base_exit}"
chmod 444 "${S2}/learning.fasti"
s2_exit="$(run_autonomy "${S2}" 600 "${SESSION}/s2-fault.json" "${SESSION}/s2-fault.err")"
assert_no_crash "${s2_exit}" "${SESSION}/s2-fault.err" "s2"
chmod 644 "${S2}/learning.fasti"

s2_passed="$(field "${SESSION}/s2-fault.json" passed)"
s2_learning_faults="$(field "${SESSION}/s2-fault.json" learning_store_failures)"
[[ "${s2_passed}" == "False" ]] || fail "s2: expected passed=false, got ${s2_passed}"
[[ "${s2_learning_faults}" != "null" && "${s2_learning_faults}" -gt 0 ]] \
  || fail "s2: expected learning_store_failures > 0, got ${s2_learning_faults}"

PASSED_SCENARIOS=$((PASSED_SCENARIOS + 1))
echo "FAULT_INJECTION_SCENARIO: name=readonly-file passed=true exit=${s2_exit} learning_store_failures=${s2_learning_faults}"

# ---------------------------------------------------------------- 场景 3
# 状态目录路径是普通文件 → 必须以明确错误退出，不崩溃。
TOTAL_SCENARIOS=$((TOTAL_SCENARIOS + 1))
S3="${SESSION}/s3-not-a-dir"
: > "${S3}"
s3_exit="$(run_autonomy "${S3}" 50 "${SESSION}/s3-fault.json" "${SESSION}/s3-fault.err")"
assert_no_crash "${s3_exit}" "${SESSION}/s3-fault.err" "s3"
[[ "${s3_exit}" -eq 1 ]] || fail "s3: expected exit 1, got ${s3_exit}"
[[ -s "${SESSION}/s3-fault.err" ]] || fail "s3: expected a diagnostic on stderr"

PASSED_SCENARIOS=$((PASSED_SCENARIOS + 1))
echo "FAULT_INJECTION_SCENARIO: name=state-dir-is-a-file passed=true exit=${s3_exit} diagnostic=\"$(head -n 1 "${SESSION}/s3-fault.err")\""

# ---------------------------------------------------------------- 场景 4
# 撕裂尾行只读检测：status 必须报「需要人工处置」；本场景**不跑 Runtime**，
# 以免触发 open() 的截断修复路径，保持「只检测不修复」边界。
TOTAL_SCENARIOS=$((TOTAL_SCENARIOS + 1))
S4="${SESSION}/s4-torn-tail"
mkdir -p "${S4}"
base_exit="$(run_autonomy "${S4}" 200 "${SESSION}/s4-base.json" "${SESSION}/s4-base.err")"
[[ "${base_exit}" -eq 0 ]] || fail "s4: baseline run exit ${base_exit}"
size="$(stat -c%s "${S4}/learning.fasti")"
[[ "${size}" -gt 1 ]] || fail "s4: learning.fasti too small"
truncate -s "$((size - 1))" "${S4}/learning.fasti"
"${BIN}" status --state-dir "${S4}" > "${SESSION}/s4-status.json" 2>"${SESSION}/s4-status.err"
s4_status_exit=$?
[[ "${s4_status_exit}" -eq 1 ]] || fail "s4: status exit ${s4_status_exit}, expected 1"
grep -q "incomplete final line" "${SESSION}/s4-status.json" \
  || fail "s4: status did not report an incomplete final line"

PASSED_SCENARIOS=$((PASSED_SCENARIOS + 1))
echo "FAULT_INJECTION_SCENARIO: name=torn-tail-status-only passed=true status_exit=${s4_status_exit}"

if [[ "${CLEAN}" == "true" ]]; then
  rm -rf "${SESSION}"
fi

echo "FAULT_INJECTION: passed=true scenarios=${PASSED_SCENARIOS}/${TOTAL_SCENARIOS} session=${SESSION}"
exit 0
