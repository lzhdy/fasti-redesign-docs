# FasTI M18 运维接口与部署样例

日期：2026-12-03
基线：M17 `8090aa3`

## 结论

【实读】新增 `fasti-maintenancectl start / stop / status` 运维入口，统一管理 PID 文件、日志文件和关键监督参数。

- `start`：创建独立会话，启动 `fasti-maintenance-supervisor --detached`，等待状态文件进入 `running`；重复启动返回 already running。
- `status`：输出 `<memory-file>.supervisor.json`；状态文件不存在时输出 `unknown` 并非零退出。
- `stop`：向监督器发送 SIGTERM，最多等待 10 秒，超时升级为 SIGKILL。

【实读】监督器新增 PID 文件生命周期、SIGTERM/SIGINT 停止处理和 `--detached` 模式。`--detached` 只忽略 stdin EOF，不 fork，systemd 仍直接监督该进程。worker 新增 `--detached`，用于 systemd 直接托管时在 stdin 为 `/dev/null` 的情况下保持存活。

## 配置项

`fasti-maintenancectl start` 支持：

- `--health-timeout-ms`
- `--restart-initial-ms`
- `--restart-max-ms`
- `--max-restarts`
- `--restart-window-ms`
- `--pid-file`
- `--log-file`

默认派生物：

- `<memory-file>.supervisor.pid`
- `<memory-file>.supervisor.log`
- `<memory-file>.supervisor.json`

## systemd 部署

提供两份互斥样例：

1. `fasti-maintenance-internal.service`：内置监督器管理 worker，systemd 设置 `Restart=no`，避免双重监督。
2. `fasti-maintenance-external.service`：systemd 直接管理 worker，使用 `Restart=on-failure`、`RestartSec=1s` 和启动限流；不提供应用级健康检查、恢复统计或有界输入队列。

详细命令和边界见 `deploy/systemd/README.md`。

## 验证

维护进程测试共 18 项通过：

- 9 项单元测试；
- 1 项 `fasti-maintenancectl` 真实子进程集成测试；
- 5 项 supervisor 真实子进程集成测试；
- 3 项 worker 子进程集成测试，其中新增 detached worker 在 stdin 关闭后继续存活。

全量 verify 与 systemd 单元语法验证结果记录在 `benchmarks/m18-lifecycle-verify.txt`。

## 工程边界

- 同一 `<memory-file>` 只能选择一个监督者，单写者由部署约束保证。
- 文件端口不进入 L0/L1，只属于 L5/独立维护进程。
- 不引入网络、认证、多租户、多写者或断电级持久化承诺。
