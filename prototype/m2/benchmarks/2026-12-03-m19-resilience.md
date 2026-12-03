# FasTI M19 长稳、故障注入与性能基准

日期：2026-12-03
基线：M18 `da54de8`

## 结论

【实读】M19 新增 `scripts/maintenance_resilience.py`，把真实 SIGKILL、启动失败、健康超时、崩溃循环/重启风暴、日志增长、10 分钟 soak、恢复延迟和 3 轮 IPC 基准固化为可重复执行脚本。

【实读】为满足“不得紧密重启”，监督器新增 `MIN_RESTART_DELAY=500 ms` 安全下限；即使配置更低的初始或最大退避，实际重启间隔也不会低于 500 ms。默认初始退避同步改为 500 ms。

## 故障注入

| 场景 | 结果 |
| --- | --- |
| 真实 SIGKILL × 3 | 每轮 accepted=2、pending=0、last_task_id=2、strength=7000；恢复 551–631 ms |
| 启动失败 | 1 次 spawn failure 后恢复 running |
| 健康超时 | 1 次 health failure 后 generation=2 恢复 |
| 崩溃循环/重启风暴 | 3 次 worker_started 后 failed，退出码 2，重启间隔 501–502 ms |

原始数据：`benchmarks/m19-sigkill-runs.json`、`benchmarks/m19-fault-drills.json`。

## 性能基准

### 恢复延迟

3 轮、每轮 30 次独立 SIGKILL 恢复，总体 p99 为 649.226 ms，低于 2,000 ms 门槛。原始数据：`benchmarks/m19-recovery-runs.json`。

### Python → worker IPC

连续 3 轮、每轮 200 次：

- `status` p99：33.813–34.137 μs，低于 50 μs；
- `accept + resume`（batch=8）p99：1.503–2.719 ms，低于 5 ms。

原始数据：`benchmarks/m19-ipc-runs.json`。

### 日志增长

24,000 个维护任务后，采样最大 journal 16,027 字节，最终 journal 7,195 字节，记忆文件 37 字节。原始数据：`benchmarks/m19-log-growth.json`。

## 10 分钟 soak

【实读】10 分钟 soak 完成 10,013 个维护周期、接受 80,104 个任务，期间执行 17 次真实 worker SIGKILL。结束时 pending=0、last_task_id=80,104，lost_tasks=0，监督器非预期退出为 0；记忆强度收敛到 10,000 bp。原始输出：`benchmarks/m19-soak.json`、`benchmarks/m19-soak.stderr`。

【实读】采样峰值 supervisor RSS 为 640 KB、worker RSS 为 512 KB；journal 采样峰值 16,411 字节，结束时 3,739 字节；记忆文件 37 字节，状态文件 2,032 字节，监督器日志 5,031 字节。

【证据说明】soak 期间任务 ID 已到达强度上限，重复增强不能仅凭最终强度区分；该项由 M9 幂等检查点、M19 真实 SIGKILL 三轮固定强度证据与本次 last_task_id/pending 收敛共同支撑。

## 全量验证

【实读】`bash scripts/verify.sh` 通过：56 项核心单元、15 项契约、6 项真实崩溃、5 项过载、10 项维护进程单元、1 项运维进程、5 项 supervisor 真实进程和 3 项 worker 真实进程测试全部通过；Python 客户端、维护进程基准与 resilience 自测通过，release 构建和微基准/长稳前检查完成。原始输出：`benchmarks/m19-lifecycle-verify.txt`。

## 工程边界

- 文件端口不进入 L0/L1，只属于 L5/独立维护进程。
- 维持单写者和本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。
- 500 ms 是安全下限，不是硬实时保证；实际恢复仍受操作系统调度和文件系统影响。
