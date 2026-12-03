# FasTI M16–M20 阶段总结：L5 维护子系统工程化闭环

日期：2026-12-03
基线：M15 `76e8912`
阶段状态：完成

## 1. 阶段结论

【实读】M16–M20 已把 M12–M15 的维护日志、崩溃续跑、日志压缩、独立 worker 与本机 IPC 组装为可部署、可监督、可观测、可重复验证的 L5 维护子系统。

阶段目标全部满足：

- worker 异常退出由监督器自动恢复，正常退出不误重启。
- 进程崩溃后已接受任务最终收敛，不丢失、不重复增强。
- 启动失败、健康超时和崩溃循环均有明确处理；重启间隔安全下限为 500 ms。
- 运维者可查询状态、最近失败原因、重启次数、恢复耗时和退避历史。
- 真实 SIGKILL、启动失败、健康超时、崩溃循环和 10 分钟 soak 均通过。
- IPC 与恢复性能满足阶段门槛，未相对 M15 明显回退。
- 总纲、README、基准报告、原始输出、运维手册和 Git 交付完整。

## 2. 里程碑与交付

| 里程碑 | 交付 | 提交 |
| --- | --- | --- |
| M16 | 监督器核心、健康探测、异常重启、指数退避、崩溃循环熔断 | `4531bec8077ddcc7a388740c2daf9b48ce3ae24b` |
| M17 | 结构化事件、有界审计环、恢复统计、状态文件与只读状态查询 | `8090aa3e76ece36ca7c88e0ec40576cba075a7cd` |
| M18 | `fasti-maintenancectl`、PID/日志生命周期、SIGTERM 停止、detached 模式、systemd 双方案 | `da54de834c0692e6a8649c5c66662644cec6eee0` |
| M19 | 故障注入、3 轮恢复与 IPC、日志增长、10 分钟 soak、500 ms 重启安全下限 | `78f88f19fbf953823c513c72f43691c72879ebf0` |
| M20 | 阶段结论、运维手册、验收清单、总纲/README/changelog 回写与最终 Git 收口 | 本次阶段收口提交 |

## 3. 验收矩阵

| 验收项 | 门槛 | 实测/结果 | 证据 |
| --- | --- | --- | --- |
| 真实 SIGKILL | 3 轮，100% 收敛、pending=0、不重复增强 | 3 轮均 accepted=2、pending=0、last_task_id=2、strength=7000 | `m19-sigkill-runs.json` |
| 自动恢复 | 异常退出重启，正常 quit 不重启 | 通过 | `m16-lifecycle-verify.txt` |
| 健康检查 | 默认 5 秒超时 | 通过，健康超时后 generation=2 恢复 | `m19-fault-drills.json` |
| 崩溃循环 | 60 秒最多 5 次，超限 failed 并非零退出 | 3 次启动后 failed，退出码 2，重启间隔 501–502 ms | `m19-fault-drills.json` |
| 重启安全下限 | 不得紧密重启 | 实际延迟不低于 500 ms，并有单元测试 | `supervisor.rs`、`m19-fault-drills.json` |
| 恢复性能 | p99 ≤ 2 秒 | 90 次总体 p99 649.226 ms，最大 657.326 ms | `m19-recovery-runs.json` |
| IPC status | p99 ≤ 50 μs | 3 轮 33.813–34.137 μs | `m19-ipc-runs.json` |
| IPC accept + resume | batch=8，p99 ≤ 5 ms | 3 轮 1.503–2.719 ms | `m19-ipc-runs.json` |
| 日志增长 | 有界、可恢复 | 24,000 任务采样峰值 16,027 字节，最终 7,195 字节 | `m19-log-growth.json` |
| 10 分钟 soak | 0 丢失、0 重复增强、监督器 0 非预期退出 | 80,104 任务、17 次真实 SIGKILL、pending=0、lost_tasks=0、非预期退出=0 | `m19-soak.json`、`m19-soak.stderr` |
| 全量验证 | verify 通过 | 56 核心单元 + 15 契约 + 6 崩溃 + 5 过载 + 10 维护单元 + 1 运维 + 5 supervisor + 3 worker 测试通过；systemd 单元语法与 release ctl smoke 通过 | `m20-lifecycle-verify.txt` |

## 4. 工程结构与部署约束

- 部署方式二选一：内置监督器（推荐）或 systemd 外部监督；同一 `<memory-file>` 不得同时使用两种方案。
- 内置监督器方案使用 `Restart=no`，避免 systemd 与内置监督器双重重启。
- 状态文件、审计环和 stderr 事件属于 L5 运维面，不是持久化真相源。
- 单写者由部署约束保证；本阶段不引入多写者锁、fencing 或并发压缩协议。
- IPC 仅限本机可信 stdin/stdout，不提供网络服务、认证、加密或多租户隔离。
- 文件端口不进入 L0/L1；不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。

## 5. 已知限制

- 云主机 PID 1 不是 systemd，因此只完成单元语法验证和 release `start/status/stop` smoke，没有完成 live systemd 托管验证。
- 500 ms 是重启安全下限，不是硬实时保证；实际恢复仍受操作系统调度和文件系统影响。
- soak 期间任务 ID 已达到强度上限，重复增强由 M9 幂等检查点、M19 SIGKILL 固定强度证据和最终收敛共同证明。
- 单轮 verify 中的维护文件操作受宿主机抖动影响，可能出现高于专用 3 轮基准的 p99；阶段验收以连续 3 轮专用基准为准。
- 多写者、断电级持久化和网络化运维明确留到后续独立阶段。

## 6. 运维入口

- 运维手册：`prototype/m2/docs/MAINTENANCE-OPERATIONS.md`
- systemd 部署：`prototype/m2/deploy/systemd/README.md`
- 故障演练脚本：`prototype/m2/scripts/maintenance_resilience.py`
- 阶段总纲：`docs/architecture-design-spec.md` 第 5.10 节
