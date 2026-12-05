#!/usr/bin/env bash
# M46 外部适配器演练：确定性故障适配器 + 动作三闸 + 失败隔离的进程内实跑。
#
# 口径（工单 §3.9 / §3.10）：
#   * 适配器故障注入的**契约断言**已进 CI 主门禁（`cargo test` 里的
#     `crates/fasti-core/tests/m46_adapter_tests.rs`）；
#   * 本脚本只是**独立演练入口**，不进 ci-smoke、不进 ci.yml、不改既有断言，
#     便于运维在没有测试上下文时手动复现；
#   * 全程使用脚本化适配器，不接真实硬件、不写任何状态目录、不虚构生理值。
#
# 用法：
#   bash scripts/adapter-drill.sh [--release]
#
# 退出码：0 全部场景符合预期；1 任一场景不符合预期或构建失败。
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
M2_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

PROFILE_ARGS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --release) PROFILE_ARGS+=(--release); shift ;;
    -h|--help) sed -n '2,18p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "adapter-drill: unknown argument: $1" >&2; exit 1 ;;
  esac
done

fail() { echo "ADAPTER_DRILL: passed=false reason=$1" >&2; exit 1; }

cd "${M2_DIR}" || fail "cannot enter ${M2_DIR}"

if ! command -v cargo >/dev/null 2>&1; then
  for candidate in "${CARGO_HOME:-}" "${HOME:-}/.cargo"; do
    if [[ -n "${candidate}" && -x "${candidate}/bin/cargo" ]]; then
      PATH="${candidate}/bin:${PATH}"
      export PATH
      break
    fi
  done
fi
command -v cargo >/dev/null 2>&1 || fail "cargo not found on PATH"

OUTPUT="$(cargo run -q -p fasti-bench --example adapter_drill "${PROFILE_ARGS[@]}" 2>&1)"
STATUS=$?

echo "${OUTPUT}"

if [[ ${STATUS} -ne 0 ]]; then
  fail "example exited with status ${STATUS}"
fi

if ! grep -q '^ADAPTER_DRILL: passed=true scenarios=' <<<"${OUTPUT}"; then
  fail "summary line missing or not passed"
fi

exit 0
