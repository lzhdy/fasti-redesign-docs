# CI wall-clock 门禁抖动跟进（2026-12-05）

前序：`prototype/m2/docs/CI-WALLCLOCK-HARDENING-2026-12-05.md`（M44.1 期间，3 次独立尝试取最小 p99）。
本轮：M44.3 期间暴露「三次尝试仍可能全部越界」，把尝试次数提到 5 并加冷却。

## 1. 问题与证据

M44.3 的证据回写提交 `6ac9f4d`（`git show --stat` 只有 1 个 markdown 文件）在远端 CI 变红：

- run `47485524844` attempt 1 失败，job `Linux PR deterministic gate` 的 `Run deterministic workspace tests` 步骤。
- 失败用例 `tick_benchmarks_remain_within_l2_l3_budgets`（`crates/fasti-autonomy/tests/autonomy_tests.rs`），断言 `regulation p99 < 100_000_000 ns`。
- 三次独立尝试实测（失败信息原文）：

| attempt | cognitive p50 | cognitive p99 | regulation p50 | regulation p99 | regulation max |
| --- | --- | --- | --- | --- | --- |
| 1 | 2 554 ns | 53 189 ns | 4 845 287 ns | **172 422 632 ns** | 216 363 108 ns |
| 2 | 2 544 ns | 52 568 ns | 4 990 756 ns | **203 582 221 ns** | 314 886 190 ns |
| 3 | 2 544 ns | 53 099 ns | 4 949 650 ns | **155 842 102 ns** | 275 172 453 ns |

判读：**p50 正常（约 4.8–5.0 ms）、cognitive p99 仅 52–53 µs，只有 regulation p99 达预算的 1.6–2.0×**。regulation tick 含 `consolidate_memory` 文件 I/O，尾部尖峰指向共享 runner 的同期 I/O 竞争，而不是代码回归。

与本轮改动无因果关系的证据：

- 失败提交只改 1 行 markdown；**同一份代码**在 run `47485348385`（含全部 722 项测试，含该用例）conclusion=success。
- 本地全量门禁 722 passed / 0 failed 全绿。
- 静态核实：`rebuild_other_model` 三处调用点都在记忆写入 / 提升回滚 / `restore_memory` 路径，不在 regulation tick 的每 tick 热路径。
- 同一失败模式在 M44.1 期间已出现过（run `47481053875` attempt 1）。

## 2. 候选方案与拍板

| 方案 | 做法 | 利 | 弊 | 本轮 |
| --- | --- | --- | --- | --- |
| ① 分层门禁 | 把 wall-clock 预算用例从 PR 确定性门禁移到 `Linux full verify gate` | PR 门禁恢复确定性 | `ci.yml` 只有 `linux-pr-gate` 一个 job；`release-gate.yml` 是 `workflow_dispatch` + `schedule 0 18 * * *`，**不在 push/PR 上跑** → 等于把 wall-clock 回归发现延迟到每日一次，属门禁覆盖面实质收缩，需单独拍板 | **不实施** |
| ② 更多尝试 + 冷却 | 尝试 3 → 5，未达标尝试后插入 2 s 冷却 | 不改断言、不改预算、不改覆盖面；直接针对「连续采样撞同一竞争窗口」 | 仍可能五次全失败（runner 持续慢）；失败路径耗时增加 | **实施** |
| ③ 维持现状 | 接受偶发 rerun | 零改动 | 每轮收口都可能依赖 rerun | 不采纳 |

**拍板：实施 ②，暂不实施 ①。** 理由：① 会收缩 PR 门禁覆盖面，属于门禁结构调整，需要独立工单评估「每日一次发现 wall-clock 回归是否可接受」；② 在不删断言、不降级、不改预算数值的前提下提高采样机会，且成本只落在失败路径。

## 3. 改法（`crates/fasti-autonomy/tests/autonomy_tests.rs`）

- `BENCH_MAX_ATTEMPTS: usize = 3 → 5`，仍取各指标**最小** p99 与预算比较，预算内即 `break`（快路径不变）。
- 新增 `BENCH_ATTEMPT_COOLDOWN: Duration = Duration::from_secs(2)`：每次未达标的尝试后 `std::thread::sleep`，最后一次尝试后不再等待。
- **未动**：两个预算常量（50 ms / 100 ms）、断言语义、`count == BENCH_ITERATIONS` 防截断断言、失败诊断（现在列出全部五次）、生产代码、`run_benchmarks`、`.github/workflows/*`。

## 4. 本地验证

- 快路径：`cargo test -p fasti-autonomy --test autonomy_tests tick_benchmarks -- --test-threads=1` → ok，**8.77 s**（与改动前 8.69 s 同量级，常态耗时不增加）。
- 重试路径：临时把两个预算常量压到 0（备份 `/tmp/autonomy_tests.rs.bak2`）→ 跑满 **5 次尝试、51.25 s**（≈ 5×8.7 s + 4×2 s 冷却），失败信息完整列出 5 行诊断，随后**已还原**预算常量（`git diff` 复核只剩预期 15 行改动）。

## 5. 门禁实跑（提交 `2abfa68` 之前，本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**722 passed / 0 failed / 0 ignored**（49 个 `test result: ok` 块）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` 未漂移。
- `git diff --check` 通过。日志：`/tmp/wcf_gates.log`、`/tmp/wcf_fmt.log`、`/tmp/wcf_check.log`、`/tmp/wcf_test_full.log`、`/tmp/wcf_smoke.log`。

## 6. 远端 CI 证据

- `2abfa68` → run `47486334513` conclusion=**success**（首次即过）。

## 7. 仍未解决（诚实边界）

本轮是**缓解不是根治**：若共享 runner 持续变慢，五次仍可能全部越界。根治需要在方案 ①（分层门禁）或「按独占机器重新标定预算」之间做决策，两者都会改变门禁覆盖面或预算数值，须另立工单。

另：`scripts/verify.sh` 里的 Release Gate 断言（`cargo run --release -p fasti-autonomy bench --iterations 20000` + python 校验 `cognitive p99 < 50 ms` / `regulation p99 < 100 ms`）是**单次采样、无重试**，同样会被 runner 抖动打红；它只在 `workflow_dispatch` + 每日 `schedule` 上跑，不阻塞每轮收口，本轮未改。

## 8. 回滚

单提交 revert `2abfa68`；仅测试常量与一次 `sleep`，无生产代码与 workflow 影响。
