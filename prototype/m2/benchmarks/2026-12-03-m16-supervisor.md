# FasTI M16 维护进程监督器

日期：2026-12-03
基线：M15 `76e8912`

## 结论

【实读】M16 新增 `fasti-maintenance-supervisor` 二进制和 `supervisor` 库模块。监督器独占 worker 的 stdin/stdout，对外仍使用原有行协议；健康探测使用保留命令 `health`，专用响应 `ok\thealth` 由监督器过滤，不转发给客户端。

【实读】监督器支持正常退出不重启、异常退出自动重启、启动失败重试、`status` 健康超时后终止并重启、指数退避与抖动、稳定运行后退避重置、崩溃循环超限后以非零码退出。

【工程约束】M16 仍维持单写者模型，文件端口只位于 L5/独立维护进程；不引入网络、认证、多租户、多写者或断电级持久化承诺。

## 实现要点

- `SupervisorConfig` 配置健康间隔、健康超时、启动宽限、退避上下限、重启窗口、最大重启次数和稳定运行重置时间。
- 监督器启动 worker 后立即发送 `health`，之后按间隔探测；启动宽限内不因慢启动误杀。
- 客户端输入在 worker 重启期间进入有界队列，超过上限返回 `err\tsupervisor_backpressure`。
- 运行事件写入 stderr，格式为制表符分隔的 `fasti-supervisor\tevent=...`，包含代次、PID、退出码/信号、退避延迟和失败原因。
- 崩溃循环超限时监督器以非零码退出，交给外部管理策略处理。

关键实现见 `crates/fasti-maintenance/src/supervisor.rs`，入口见 `src/bin/fasti-maintenance-supervisor.rs`。

## 验证

维护进程测试共 12 项，全部通过：

- 5 项单元测试：3 项 worker 协议/续跑 + 2 项 supervisor 退避与窗口清理；
- 5 项 supervisor 真实子进程集成测试：
  - 正常 `quit` 不重启；
  - worker 被 `SIGKILL` 后自动重启并续跑 pending；
  - 启动失败后退避重试并最终恢复；
  - worker 停止响应健康检查后被终止重启；
  - 连续启动崩溃达到阈值后非零退出，且退避避免紧密重启；
- 2 项原 worker 子进程集成测试。

全量 `scripts/verify.sh` 通过：56 项核心单元 + 15 项契约 + 6 项真实崩溃 + 5 项过载 + 5 项维护进程单元 + 7 项维护进程子进程集成测试；Python 客户端与 IPC 基准 self-test 通过。

## 原始输出

- `benchmarks/m16-lifecycle-verify.txt`

## 遗留边界

- 监督器事件当前写 stderr，M17 将补充结构化查询、恢复统计和审计语义。
- 当前通过 CLI 参数配置，M18 将补充运维入口与 systemd 样例。
- 健康检查只判断 worker 是否能响应行协议，不替代存储层持久性保证。
