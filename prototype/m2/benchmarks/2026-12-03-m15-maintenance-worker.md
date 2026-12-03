# FasTI M15 L5 独立维护进程与 IPC 编排

日期：2026-12-03
环境：云主机 Linux x86_64，Rust 1.100.1，Python 3
基线：M14 `9e5a8be`
实现提交：M15A `6ee7bc7`
Python 与崩溃测试提交：M15B `e196c08`

## 结论

【实读】M15 新增独立 `fasti-maintenance` 进程，把 M12–M14 的接受、续跑、压缩能力接到真实进程边界。进程启动时自动续跑 pending；Python 客户端可通过 stdin/stdout 发送 `accept / resume / compact / status / quit`。真实 `SIGKILL` 后重启能够自动恢复 pending，且记忆只增强一次。

【工程约束】M15 维持单写者模型，不引入多写者锁协议；文件端口仍只作为 L5/维护进程的持久化边界，不进入 L0/L1。当前 IPC 仅限本机 stdin/stdout，不提供网络服务、认证或多租户隔离。

## 进程协议

请求为制表符分隔的单行文本，响应同样为单行文本：

| 请求 | 响应 |
| --- | --- |
| `accept\t1,2,3` | `ok\taccepted=3\tpending=3` |
| `resume` | `ok\tapplied=3\tduplicates=0\tjournal_error=0` |
| `compact` | `ok\tcompacted=1` |
| `status` | `ok\tlast_task_id=3\tpending=0\tjournal_bytes=...` |
| `quit` | `ok\tbye` |

错误响应为 `err\t<code>`；非法命令返回 `err\tinvalid_command`，非法任务列表返回 `err\tinvalid_task`。关键实现见 `crates/fasti-maintenance/src/lib.rs:32-121`、`src/main.rs:5-42`。

## 启动恢复

`MaintenanceWorker::open` 在接收任何请求前调用 `resume_maintenance_batch`。若记忆已提交但完成日志未确认，进程启动会重试并依靠 M9/M10 检查点判重；若启动续跑仍失败，进程以非零码退出，交给外部监督器重试。

真实子进程测试覆盖： worker 接受任务后被 `SIGKILL`，重启后 status 显示检查点 2、pending 0，记忆强度从 5,000 只增强到 7,000。

## Python 编排

新增 `scripts/maintenance_client.py`，提供：

- `accept(task_ids)`
- `resume()`
- `compact()`
- `status()`
- `close()` / `kill()`
- 上下文管理器

Python self-test 覆盖完整命令链、`SIGKILL` 后重启自动续跑、最终检查点 4 与记忆强度 9,000。

## 基准

连续 3 轮、每轮 200 次，batch=8：

| 指标 | 结果 |
| --- | --- |
| Python → worker `status` p99 | 26.168–27.269 μs |
| Python → worker `accept + resume` p99 | 1.097–1.919 ms |
| `accept + resume` 吞吐 | 1,046–1,317 轮/秒 |

`accept + resume` 包含文件日志与记忆原子替换，长尾受宿主机文件系统抖动影响，单轮最大值为 13.3–31.3 ms。该基准只校准本机进程边界，不代表网络 IPC 或生产存储性能。

## 验证

全量 verify 通过：

- 56 项核心单元测试；
- 15 项契约测试；
- 6 项真实进程崩溃测试；
- 5 项过载测试；
- 3 项维护进程单元测试；
- 2 项维护进程子进程集成测试；
- Python 客户端 self-test；
- Python 维护进程基准 self-test；
- 既有微基准、突发、并发、调度、端口、记忆、维护、日志压缩与 Python IPC 基准。

## 遗留边界

- 单写者由部署约束保证，尚无私有多写者锁协议。
- 不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。
- stdin/stdout 协议仅用于本机可信进程，不含认证、加密、背压持久化或网络暴露。

## 原始数据

- `benchmarks/m15-maintenance-ipc-runs.txt`
- `benchmarks/m15-lifecycle-verify.txt`
