#!/usr/bin/env bash
# M45.5 备份与恢复演练。
#
# 口径：**只检测不修复**。本脚本只做「复制 → 人为破坏副本 → 用备份恢复副本 → 校验」，
# 全程不写源状态目录、不调用任何自动修复路径、不打开存储端口。
# 演练对象是 work-dir 里的临时副本；源目录只被读取。
#
# M49.1：备份对象 = 三个必选主状态文件 + **可选**的记忆维护日志
# `memory.fasti.tasks`（记忆路径 + `.tasks`，持有「已接受但未落盘」的维护任务）。
# 日志只在首次 accept 维护批次时创建（`MaintenanceJournal::open` 遇到路径不存在
# 直接返回空日志、不建文件），因此**缺失是常态**：缺失不算演练失败，但存在时
# 必须一起备份 / 暂存 / 恢复 / 校验——漏掉它等于丢掉已接受未落盘的任务。
# 白名单与 `scripts/migrate.py` 的 `STATE_FILES` 必须一致（由
# `crates/fasti-maintenance/tests/m49_1_backup_alignment_tests.rs` 静态锁定）。
#
# 用法：
#   bash scripts/backup-drill.sh --source-state-dir PATH --work-dir PATH [--ticks N]
#
# 退出码：0 演练通过；1 演练失败或前置条件不满足。
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
M2_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
BIN="${AUTONOMY_BIN:-${M2_DIR}/target/release/fasti-autonomy}"
STATE_FILES=(memory.fasti goals.fasti learning.fasti)
OPTIONAL_STATE_FILES=(memory.fasti.tasks)

SOURCE_DIR=""
WORK_DIR=""
TICKS=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --source-state-dir) SOURCE_DIR="${2:-}"; shift 2 ;;
    --work-dir) WORK_DIR="${2:-}"; shift 2 ;;
    --ticks) TICKS="${2:-0}"; shift 2 ;;
    -h|--help)
      sed -n '2,16p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *) echo "backup-drill: unknown argument: $1" >&2; exit 1 ;;
  esac
done

fail() { echo "BACKUP_DRILL: passed=false reason=$1" >&2; exit 1; }

[[ -n "${SOURCE_DIR}" ]] || fail "missing --source-state-dir"
[[ -n "${WORK_DIR}" ]] || fail "missing --work-dir"
[[ -d "${SOURCE_DIR}" ]] || fail "source state dir is not a directory: ${SOURCE_DIR}"

SOURCE_REAL="$(cd "${SOURCE_DIR}" && pwd)"
mkdir -p "${WORK_DIR}" || fail "cannot create work dir ${WORK_DIR}"
WORK_REAL="$(cd "${WORK_DIR}" && pwd)"

# 演练目录绝不能落在源目录内，也绝不能就是源目录。
[[ "${WORK_REAL}" != "${SOURCE_REAL}" ]] || fail "work dir must differ from source state dir"
[[ "${WORK_REAL}" != "${SOURCE_REAL}/"* ]] || fail "work dir must not be inside source state dir"
[[ "${SOURCE_REAL}" != "${WORK_REAL}/"* ]] || fail "source state dir must not be inside work dir"

if [[ ! -x "${BIN}" ]]; then
  (cd "${M2_DIR}" && cargo build --release -p fasti-autonomy >/dev/null 2>&1) \
    || fail "cannot build fasti-autonomy release binary"
fi
[[ -x "${BIN}" ]] || fail "autonomy binary not found: ${BIN}"

# 必选三主文件：缺失即演练失败（既有口径不变）。
for name in "${STATE_FILES[@]}"; do
  [[ -f "${SOURCE_REAL}/${name}" ]] || fail "source is missing ${name}; run status first"
done

# 可选维护日志：存在才纳入本次备份 / 暂存 / 恢复 / 校验。
BACKUP_FILES=("${STATE_FILES[@]}")
JOURNAL_STATE="absent"
for name in "${OPTIONAL_STATE_FILES[@]}"; do
  if [[ -f "${SOURCE_REAL}/${name}" ]]; then
    BACKUP_FILES+=("${name}")
    JOURNAL_STATE="present"
  fi
done

BACKUP_DIR="${WORK_REAL}/backup"
DRILL_DIR="${WORK_REAL}/drill"
rm -rf "${BACKUP_DIR}" "${DRILL_DIR}"
mkdir -p "${BACKUP_DIR}" "${DRILL_DIR}"

# 1) 备份：逐文件复制 + sha256 + 字节数 + 首行 header 前 80 字符。
MANIFEST="${BACKUP_DIR}/MANIFEST.txt"
: > "${MANIFEST}"
for name in "${BACKUP_FILES[@]}"; do
  cp -p "${SOURCE_REAL}/${name}" "${BACKUP_DIR}/${name}" || fail "cannot copy ${name}"
  digest="$(sha256sum "${BACKUP_DIR}/${name}" | awk '{print $1}')"
  bytes="$(stat -c%s "${BACKUP_DIR}/${name}")"
  header="$(head -n 1 "${BACKUP_DIR}/${name}" | cut -c1-80)"
  printf '%s %s %s %s\n' "${name}" "${digest}" "${bytes}" "${header}" >> "${MANIFEST}"
done

# 2) 破坏演练：在副本上制造撕裂尾行（去掉末字节换行），status 必须报「需要人工处置」。
for name in "${BACKUP_FILES[@]}"; do
  cp -p "${BACKUP_DIR}/${name}" "${DRILL_DIR}/${name}" || fail "cannot stage ${name}"
done
size="$(stat -c%s "${DRILL_DIR}/learning.fasti")"
[[ "${size}" -gt 1 ]] || fail "learning.fasti too small to drill"
truncate -s "$((size - 1))" "${DRILL_DIR}/learning.fasti"

"${BIN}" status --state-dir "${DRILL_DIR}" > "${WORK_REAL}/status-torn.json" 2>"${WORK_REAL}/status-torn.err"
TORN_EXIT=$?
[[ "${TORN_EXIT}" -eq 1 ]] || fail "torn-tail status exit ${TORN_EXIT}, expected 1"
grep -q "incomplete final line" "${WORK_REAL}/status-torn.json" \
  || fail "torn-tail status did not report an incomplete final line"

# 3) 恢复：从备份复制回副本，status 必须回到「可继续」，且 sha256 逐文件一致。
for name in "${BACKUP_FILES[@]}"; do
  cp -p "${BACKUP_DIR}/${name}" "${DRILL_DIR}/${name}" || fail "cannot restore ${name}"
done
"${BIN}" status --state-dir "${DRILL_DIR}" > "${WORK_REAL}/status-restored.json" 2>"${WORK_REAL}/status-restored.err"
RESTORED_EXIT=$?
[[ "${RESTORED_EXIT}" -eq 0 ]] || fail "restored status exit ${RESTORED_EXIT}, expected 0"

SHA_MATCH=true
while read -r name digest _bytes _header; do
  [[ -n "${name}" ]] || continue
  actual="$(sha256sum "${DRILL_DIR}/${name}" | awk '{print $1}')"
  if [[ "${actual}" != "${digest}" ]]; then
    SHA_MATCH=false
    echo "backup-drill: sha256 mismatch for ${name}: ${actual} != ${digest}" >&2
  fi
done < "${MANIFEST}"
[[ "${SHA_MATCH}" == "true" ]] || fail "restored files do not match the backup manifest"

# 4) 可选：恢复后连续跑两次真实运行。第二次必须仍能加载状态——这是 M45.5
#    「条目时间单调」修复的回归守卫：真实进程重启后逻辑时钟归零，若写路径不钳制
#    updated_at_ns，第二次加载会因 created_at_ns > updated_at_ns 判 Corrupted。
#    运行会改写文件，故只校验「可加载 + 产出报告」，passed 值如实回显不做判据。
POST_RUN="skipped"
if [[ "${TICKS}" -gt 0 ]]; then
  for attempt in 1 2; do
    "${BIN}" --ticks "${TICKS}" --tick-ms 20 --restart-ms 140 --decision-ms 40 \
      --goal-cooldown-ms 500 --progress-sec 3600 --state-dir "${DRILL_DIR}" \
      > "${WORK_REAL}/post-restore-run-${attempt}.json" \
      2>"${WORK_REAL}/post-restore-run-${attempt}.err"
    RUN_EXIT=$?
    [[ "${RUN_EXIT}" -lt 128 ]] || fail "post-restore run ${attempt} died from a signal (exit ${RUN_EXIT})"
    if grep -qE "restore (memory|goals|learning)|open (memory|goal|learning) store" \
      "${WORK_REAL}/post-restore-run-${attempt}.err"; then
      fail "post-restore run ${attempt} could not load the restored state: $(head -n 1 "${WORK_REAL}/post-restore-run-${attempt}.err")"
    fi
    grep -q '"passed":' "${WORK_REAL}/post-restore-run-${attempt}.json" \
      || fail "post-restore run ${attempt} produced no report"
  done
  POST_RUN="ticks=${TICKS} runs=2 loadable=true passed=$(grep -o '"passed":[a-z]*' "${WORK_REAL}/post-restore-run-2.json" | head -n 1 | cut -d: -f2)"
fi

echo "BACKUP_DRILL: passed=true backup=${BACKUP_DIR} restored=${DRILL_DIR} files=${#BACKUP_FILES[@]} required=${#STATE_FILES[@]} optional=${#OPTIONAL_STATE_FILES[@]} journal=${JOURNAL_STATE} sha256_match=${SHA_MATCH} torn_status_exit=${TORN_EXIT} restored_status_exit=${RESTORED_EXIT} post_restore_run=${POST_RUN}"
exit 0
