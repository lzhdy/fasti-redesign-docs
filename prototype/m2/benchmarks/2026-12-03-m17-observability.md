# FasTI M17 可观测性与运行审计

日期：2026-12-03
基线：M16 `4531bec`

## 结论

【实读】M17 将监督器运行事件收敛为结构化 `SupervisorEvent`，新增时间戳、事件名、worker 代次和键值字段；事件继续写 stderr，便于现有日志管道消费。

【实读】新增有界 `AuditLog` 环形缓冲，记录最近 256 条事件并统计丢弃数；审计容量为 0 时丢弃事件但不破坏监督器主循环。

【实读】新增恢复统计：重启次数、健康失败次数、启动失败次数、最近/累计/最大恢复耗时。监督器把当前状态原子写入 `<memory-file>.supervisor.json`，并新增 `fasti-maintenance-status --memory-file <path>` 只读查询入口。

【工程约束】状态与审计文件属于 L5 运维面，不进入 L0/L1；状态写入失败只记录错误，不改变维护任务语义；不引入网络或外部监控依赖。

## 状态字段

- `state`：`running / backoff / stopped / failed`
- `generation`：当前 worker 代次
- `worker_alive`：worker 是否存活
- `restarts`：已执行重启次数
- `health_failures`：健康超时次数
- `spawn_failures`：启动失败次数
- `last_recovery_ms` / `total_recovery_ms` / `max_recovery_ms`
- `last_health_age_ms`
- `audit_dropped`
- `last_failure`
- `recent_events`：最近 16 条结构化事件行，包含 `restart_scheduled` 退避历史

## 验证

维护进程测试共 16 项，全部通过：

- 9 项单元测试：3 项 worker 协议/续跑 + 6 项 supervisor 退避、审计、事件和状态文件测试；
- 5 项 supervisor 真实子进程集成测试；
- 2 项原 worker 子进程集成测试。

真实子进程测试新增断言：SIGKILL 恢复后状态文件显示 `generation=2`、`restarts=1`、`worker_alive=true`，`recent_events` 中包含 `restart_scheduled` 退避历史，并可通过 `fasti-maintenance-status` 查询；崩溃循环超限后状态为 `failed`，保留重启次数和最近失败原因。

全量 `scripts/verify.sh` 通过：56 项核心单元 + 15 项契约 + 6 项真实崩溃 + 5 项过载 + 9 项维护进程单元 + 7 项维护进程子进程集成测试；Python 客户端与 IPC 基准 self-test 通过。

## 原始输出

- `benchmarks/m17-lifecycle-verify.txt`

## 遗留边界

- 审计环只保留最近事件，不承诺无限历史。
- 状态文件用于本机运维查询，不是持久化真相源。
- M18 将进一步补充 start/stop/status 运维入口和 systemd 部署样例。
