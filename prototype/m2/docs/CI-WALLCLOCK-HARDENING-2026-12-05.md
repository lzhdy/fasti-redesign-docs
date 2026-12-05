# 小工单：CI wall-clock p99 抖动硬化（2026-12-05）

- 冻结时间：2026-12-05
- 开工 HEAD：`76864e42cef9d9a021225660526158114b142437`（M44.1 抖动记录与拍板提交）
- 位置：独立小工单，**排在 M44.2 之前**；不并入 M44 关系口径
- 范围：只改 `crates/fasti-autonomy/tests/autonomy_tests.rs` 的 `tick_benchmarks_remain_within_l2_l3_budgets`；**不改生产代码、不改 `run_benchmarks`、不改 CI workflow、不改预算数值**
- 纪律：不得为了让 CI 变绿而删断言或把断言降级为「只报告不失败」；本工单只降低对 runner 抖动的敏感度，不降低对真实性能回归的检出能力

## 1. 大白话目标

M44.1 那一轮，一个只改了 1 行 markdown 的提交在远端 CI 变红了：红在
`tick_benchmarks_remain_within_l2_l3_budgets` 的 `regulation_tick.p99_ns < 100_000_000`。
这不是代码变慢，是共享 runner 上单次采样偶发被抢占。

这个测试是**唯一**的 wall-clock 预算门禁，它一红，每一轮的「远端 CI success」都得靠重跑兜底。
本工单把它改成「最多三次独立尝试、取最小 p99、预算内即提前结束」，并加一条硬约束：
**每次尝试都必须跑满 1 000 次迭代**，防止重试掩盖「迭代被截断」。

## 2. 现状实读（已核实）

1. 失败证据：CI run `47481053875` attempt 1，`Linux PR deterministic gate` 的
   `Run deterministic workspace tests` 步骤，失败用例 `tick_benchmarks_remain_within_l2_l3_budgets`，
   断言 `report.regulation_tick.p99_ns < 100_000_000`（`tests/autonomy_tests.rs:213`，改前）。
2. 该提交 `git show --stat` 仅 1 行 markdown（`prototype/m2/docs/M44-WORK-ORDERS.md`）；同轮本地全量门禁
   705 passed（含 `autonomy_tests` 9 项）全绿。
3. 采样实现：`run_benchmarks`（`crates/fasti-autonomy/src/lib.rs:944-1018`）对每次迭代用
   `Instant::now()` 量 wall-clock，`summarize`（`:918-941`）排序后取
   `index = ((count-1) * 99 / 100)` 作为 p99；认知侧每 tick 走 `tick` + `pump` + `drain_outputs`，
   调节侧每 tick 走 `decay_drives` + `consolidate_memory`（**带文件存储 I/O**）。
4. 预算余量极不对称（本机 debug 实测，三次尝试）：
   - cognitive：p50 ≈ 2.9 µs、p99 ≈ 62–78 µs、max ≈ 0.16–1.57 ms → 预算 50 ms，余量约 **640 倍**；
   - regulation：p50 ≈ 8.1–8.5 ms、p99 ≈ 16.5–17.7 ms、max ≈ 28–56 ms → 预算 100 ms，余量仅约 **6 倍**。
   调节侧含文件 I/O，p99 与 max 对 runner 抢占敏感，这解释了为什么失败总是落在 regulation 断言上。
5. 该断言在 M39 收口记录中已列为遗留（「CI wall-clock 抖动只记录未硬化」），M39 §9 下一步建议第 6 条
   即「测试硬化小工单：GitHub runner wall-clock p99 偶发越界」。
6. 改前单次尝试耗时：本机 debug 8.61 s；三次尝试 25.22 s。

## 3. 拍板

1. **预算数值不动**（cognitive 50 ms、regulation 100 ms）。利：不放松门禁。弊：regulation 余量仍只有约 6 倍。
2. **最多三次尝试、每次独立 `state_dir`、取各指标最小 p99**；任一尝试达标即提前结束（快路径）。
   利：常态耗时不变（实测 8.69 s），只在抖动时多花约 17 s；真实回归会抬高每次尝试的 p99，仍被拦住。
   弊：极端持续抖动下仍可能三试全红（概率下降而非归零）。
3. **每次尝试必须跑满 `BENCH_ITERATIONS`**（`count` 断言，认知与调节各一条）。利：重试不会掩盖迭代截断。弊：无。
4. **失败信息带全部尝试的 p50/p99/max**。利：一次失败即可判断是抖动还是回归。弊：无。
5. **不改生产代码、不改 `run_benchmarks`、不改 workflow**。利：可单提交 revert，零行为面。弊：不解决根因（runner 抢占）。
6. **不把断言降级为只报告不失败**。利：门禁强度不变。弊：仍有小概率红。

## 4. 验收口径

1. `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
2. `cargo test --workspace --no-fail-fast -- --test-threads=1` 全绿，测试总数不减（本轮为 705 passed / 0 failed / 0 ignored）。
3. 预算数值与迭代数未被放宽（50 ms / 100 ms / 1 000）。
4. 重试路径可验证：把预算临时压到 0 时，必须跑满三次尝试并打印三次 p50/p99/max 诊断（已实测，随后还原）。
5. 快路径耗时不显著上升（实测 8.69 s vs 改前 8.61 s）。
6. `bash scripts/ci-smoke.sh` `passed=true`、trace hash `10618009838705198424` 不漂移；`git diff --check` 通过。
7. 远端 CI conclusion=success；本机无 `cargo-clippy`，任何文档不得写「本地 clippy 通过」。

## 5. 明确不做

- 不改预算数值、不删断言、不把断言改为 warning。
- 不改 `run_benchmarks`、`summarize`、任何生产代码路径。
- 不改 `.github/workflows/*`（不改 runner、不加 retry 步骤、不加 CPU 亲和）。
- 不做「语义门禁与 wall-clock 门禁分离」的改造（另立工单，见 §8）。
- 不把本工单包装成性能优化或吞吐提升；它只改变门禁对抖动的容忍方式。

## 6. 风险与回滚

| 风险 | 缓解 | 回滚 |
| --- | --- | --- |
| min-of-3 掩盖真实回归 | 真实回归抬高每次 p99，三试全红仍失败；且 `count` 断言防截断 | 单提交 revert（仅测试文件） |
| 三次尝试拉长 CI | 快路径提前结束，常态不变；最坏 +17 s | 同上 |
| 独立 `state_dir` 引入清理问题 | 沿用既有 `TempDir`（`Drop` 删除），标签带 attempt 序号 | 同上 |
| 抖动仍偶发 | 概率下降而非归零；失败信息含三次诊断便于判断 | 同上 |

## 7. 基线与门禁证据

- 开工 HEAD `76864e42cef9d9a021225660526158114b142437`，`origin/main` 同 SHA，工作区干净；远端 CI `47481853746` success。
- 本轮门禁实跑：`cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning；
  `cargo test --workspace --no-fail-fast -- --test-threads=1` **705 passed / 0 failed / 0 ignored**
  （48 个 `test result: ok` 块，与 M39.7/M44.1 一致；`autonomy_tests` 9 项全绿，含加固后的
  `tick_benchmarks_remain_within_l2_l3_budgets`）；`bash scripts/ci-smoke.sh` `passed=true`、
  trace hash `10618009838705198424` 未漂移；`git diff --check` 通过。
  日志：`/tmp/cih_gates.log`、`/tmp/cih_fmt.log`、`/tmp/cih_check.log`、`/tmp/cih_test_full.log`、`/tmp/cih_smoke.log`。
- 重试路径验证（临时把两个预算常量压到 0，随后从 `/tmp/autonomy_tests.rs.bak` 还原并 `git diff --stat` 复核）：
  三次尝试全部执行（25.22 s），失败信息打印三次 p50/p99/max，测试按预期 FAILED；还原后快路径 8.69 s 通过。
- 远端 CI：本工单提交 `99aad7d` → CI run `47482736850`（`CI`，`.github/workflows/ci.yml`）conclusion=success，
  `headSha` 与本地完整 SHA 一致，**首次尝试即通过**（未触发重跑）。本工单只改测试文件与文档，未触发 Release Gate。

## 8. 未成立项与后续

1. wall-clock 门禁本质上仍有噪声：本工单把单次抖动导致失败的概率降低，**没有消除**。
2. regulation 侧 p99 预算余量仅约 6 倍且含文件 I/O；是否按实测重新推导预算、或把 wall-clock 预算从
   PR 门禁移到定时/发布门禁（语义门禁留在 PR），需另立工单评估——本工单不动预算、不动 workflow。
3. 未做 runner 隔离、CPU 亲和、采样预热或多次采样取中位等更强手段。
4. 未覆盖其它 wall-clock 断言（本工单只针对 `tick_benchmarks_remain_within_l2_l3_budgets`）。
5. 不宣称本工单提升了性能或可靠性；它只改变门禁对抖动的容忍方式。
