# FasTI M13 真实进程崩溃演练

日期：2026-12-03
环境：云主机 Linux x86_64，Rust 1.100.1
基线：M12 `371aee3`
实现提交：M13A `7ae3f4e`

## 结论

【实读】M13 使用真实子进程 `SIGKILL` 验证了 M12 维护任务日志的三个崩溃时点。连续 3 轮演练全部通过：接受日志写入后崩溃可续跑一次；记忆提交后、完成标记前崩溃会判重且不二次增强；完成标记写入后崩溃无 pending 任务。

【工程约束】M13 只增加集成测试，不修改生产 API，不引入崩溃钩子、线程或异步 worker。验证边界是进程崩溃，不是断电；仍不宣称父目录 fsync 或断电级持久化。

## 演练方法

新增 `prototype/m2/crates/fasti-core/tests/crash_recovery_tests.rs`：

1. 父进程通过 `Command::new(current_exe())` 启动同一测试二进制的 `crash_drill_child`。
2. 子进程通过环境变量接收阶段、记忆文件路径和 ready 文件路径。
3. 子进程到达目标阶段后写 ready 文件并休眠；父进程确认 ready 后调用 `Child::kill()`。
4. Linux 下测试断言退出信号为 `9`，即 `SIGKILL`，不是 graceful drop。
5. 父进程等待子进程退出，重新打开 `FileMemoryStore`，核对日志、检查点、pending 和记忆强度，再执行续跑。

关键位置：

- 子进程协调与强制终止：`crash_recovery_tests.rs:64-105`
- 接受后崩溃：`crash_recovery_tests.rs:112-133`
- 记忆提交后崩溃：`crash_recovery_tests.rs:135-156`
- 完成标记后崩溃：`crash_recovery_tests.rs:157-176`

## 崩溃矩阵实测

| 阶段 | 崩溃后日志 | 检查点 | pending | 续跑结果 | 最终强度 |
| --- | --- | ---: | --- | --- | ---: |
| `accept` | `A,1`、`A,2` | 0 | `[1,2]` | 2 个新任务应用一次 | 7,000 |
| `commit` | `A,1`、`A,2` | 2 | `[1,2]` | 2 个任务全部 duplicate | 7,000 |
| `complete` | `A,1`、`A,2`、`C,1`、`C,2` | 2 | 空 | 无任务可续跑 | 7,000 |

三轮原始输出均记录 `killed=true`，且 Linux 信号断言通过。

## 验证

- 连续 3 轮真实崩溃演练：每轮 4 项测试通过，共 12 项次通过。
- 全量 `scripts/verify.sh` 通过：
  - 51 项单元测试；
  - 15 项契约测试；
  - 4 项真实进程崩溃测试；
  - 5 项过载测试；
  - micro、burst、concurrent、scheduled、ports、memory、maintenance、maintenance-batch、maintenance-journal 与 Python IPC 验证。

## 取舍与遗留

【工程判断】使用测试二进制自 spawn，而不是给 `FileMemoryStore` 增加生产崩溃钩子。这样演练覆盖真实进程死亡，同时不扩大生产 API 和运行时分支。

【工程约束】ready 文件仅用于跨进程同步，不参与持久化语义。M13 未覆盖多写者并发、机器断电、文件系统掉数据或父目录 fsync；这些边界继续保持明确不承诺。

## 原始数据

- `benchmarks/m13-crash-drill-runs.txt`
- `benchmarks/m13-lifecycle-verify.txt`
