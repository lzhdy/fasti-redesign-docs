# FasTI L5 维护子系统部署样例

本目录提供两种互斥的 systemd 托管方式。**同一时刻只能选择一种**，否则会出现双重监督、重复拉起 worker 或单写者约束被破坏。

## 方案 A：内置监督器（推荐）

`fasti-maintenance-internal.service` 由 `fasti-maintenance-supervisor` 管理 worker，提供健康检查、指数退避、崩溃循环熔断、有界输入队列、结构化事件和状态文件。

```bash
sudo cp deploy/systemd/fasti-maintenance-internal.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fasti-maintenance-internal
sudo systemctl status fasti-maintenance-internal
/opt/fasti/bin/fasti-maintenancectl status --memory-file /var/lib/fasti/memory.txt
```

systemd 只负责守住监督器进程本身，因此设置 `Restart=no`，避免 systemd 与内置监督器同时重启 worker。`--detached` 仅表示忽略 stdin EOF，不会 fork；systemd 仍直接监督该进程。监督器内部把重启延迟安全下限固定为 500 ms，避免紧密重启。

## 方案 B：systemd 外部监督

`fasti-maintenance-external.service` 直接运行 `fasti-maintenance`，由 systemd 的 `Restart=on-failure` 和启动频率限制兜底。

```bash
sudo cp deploy/systemd/fasti-maintenance-external.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fasti-maintenance-external
```

该方案不提供应用级健康检查、恢复耗时统计、有界输入队列或监督器状态文件；适合仅需要“进程退出后拉起”的简单部署。`fasti-maintenance --detached` 仅用于在 stdin 为 `/dev/null` 时保持 worker 存活。

## 手工运维入口

```bash
fasti-maintenancectl start   --memory-file /var/lib/fasti/memory.txt
fasti-maintenancectl status  --memory-file /var/lib/fasti/memory.txt
fasti-maintenancectl stop    --memory-file /var/lib/fasti/memory.txt
```

默认派生物：

- PID：`<memory-file>.supervisor.pid`
- 日志：`<memory-file>.supervisor.log`
- 状态：`<memory-file>.supervisor.json`

`start` 会创建独立会话并等待状态文件进入 `running`；`stop` 默认发送 SIGTERM，最多等待 10 秒后升级为 SIGKILL。手工 `start` 与 systemd 托管同样二选一，不要对同一 `<memory-file>` 同时运行。

## 边界

- 文件端口只属于 L5/独立维护进程，不进入 L0/L1。
- 单写者由部署约束保证，不提供多写者锁、fencing 或网络认证。
- 不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。
