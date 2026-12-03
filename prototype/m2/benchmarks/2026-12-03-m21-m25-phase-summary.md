# FasTI M21–M25 阶段总结：内生动机与目标驱动闭环

日期：2026-12-03
基线：M20 阶段收口后
阶段状态：完成（M21–M25 代码、229 项测试、30 分钟 soak、阶段文档与 Git 收口均完成）

## 1. 阶段结论

【实读】M21–M25 已把“驱动状态 → 持久目标 → 注意分配 → 决策规划 → 沙箱行动 → 在线学习 → 跨会话自主闭环”串成可运行、可回放、可基准化的工程链路。阶段核心证据如下：

- M21：五类有界内生驱动与持久目标账本，世界事件不自动创建或激活目标。
- M22：六维评价、有界焦点/队列、威胁滞回抢占、防饥饿与无进展保护。
- M23：安全门优先的八账本决策、受限短程规划、确定性仲裁与承诺切换审计。
- M24：确定性四区沙箱、情境学习账本、三级回退、跨会话学习水位与可重试提交顺序。
- M25：独立 `fasti-autonomy` 验收工位，只通过 Runtime 公开 API 驱动环境、目标、tick/pump、重启恢复和资源采样。

【实读】最终全量 `./scripts/verify.sh` 通过：229 项测试 = 124 unit + 86 integration（含 M25 6 项）+ 19 maintenance。M25 1000 tick 短 soak 完成 142 次重启、40 个目标全部完成、86 次沙箱行动与学习更新，0 丢失、0 重复完成、0 故障。

## 2. 里程碑与交付

| 里程碑 | 核心交付 | 提交 |
| --- | --- | --- |
| M21 | 内生驱动状态、目标生命周期、文件 journal/快照、Runtime 双存储与失败回滚 | `28d0d7d8acce85b0df1bc9e58a91242399e38cfe` |
| M22 | Appraisal、注意焦点/队列、威胁抢占、防饥饿、进展见证与反空循环 | `168b64158efc2f7a52bc4c2d0ee4ec13c4986489` |
| M23 | 安全门、八账本决策、受限规划、Pareto/词典序仲裁、种子探索与承诺审计 | `e2a3778eae21aa20e489a4668116a5c902ba8c57` |
| M24 | 四区沙箱、情境 EMA 学习、三级回退、三存储 Runtime、行动反馈与崩溃重试 | `aaf0a7edb45e97291d6700c4bccaaf30005f6f4e` |
| M25 | 自主验收工位、环境脚本、跨会话恢复、链式 trace hash、资源有界采样、故障注入、学习有效性与 L2/L3 基准 | 本次阶段收口提交 |

## 3. 验收矩阵

| 验收项 | 门槛 | 实测/结果 | 证据 |
| --- | --- | --- | --- |
| 目标连续性 | 重启后 0 已接受目标丢失、0 重复完成 | M25 短 soak：40 接受、40 完成、0 丢失、0 重复 | `m25-lifecycle-verify.txt` |
| 自主行动与学习 | 行动与学习均非零 | 短 soak：86 次沙箱行动、86 次学习更新 | `m25-lifecycle-verify.txt` |
| 确定性重放 | 相同脚本与重启节奏产生相同 trace hash 和统计 | 300 tick 双目录重放通过；trace hash 改为全审计事件链式哈希 | `crates/fasti-autonomy/tests/autonomy_tests.rs:51` |
| 故障注入 | 记忆写入失败可见、审计且闭环继续 | `memory_write_failures` 增长并写 `KIND_AUDIT_FAULT`，行动/学习继续 | `crates/fasti-autonomy/tests/autonomy_tests.rs:97` |
| 学习有效性 | 固定情境晚期预测误差低于早期 | 前 10 次与后 10 次快速误差均值比较通过 | `crates/fasti-autonomy/tests/autonomy_tests.rs:90` |
| 躯体能量维持 | 长时间运行不因能量耗尽停滞 | 外部恢复后 60 秒行动/学习 33 次，300 秒 174 次 | `crates/fasti-autonomy/tests/autonomy_tests.rs:134` |
| L2 性能 | p99 < 50 ms | 最终 verify：1,821 ns | `m25-lifecycle-verify.txt` |
| L3 性能 | p99 < 100 ms | 最终 verify：1,893,082 ns | `m25-lifecycle-verify.txt` |
| 资源有界 | 队列/输出/审计/目标/记忆/学习不超过配置上限 | 30 分钟峰值：队列 0、输出 0、审计 7,435、目标 40、记忆 1,428、学习 63；RSS 2,404 KB、状态文件 139,562 B | `m25-soak-30m.json` |
| 30 分钟 soak | 无用户提示持续运行，0 丢失、0 重复、0 故障 | 18,000 tick、5 次重启、1,077 次行动与学习、40 目标全完成、`passed=true` | `m25-soak-30m.json`、`m25-soak-30m-progress.txt` |
| 全量验证 | verify 通过 | 229 项测试全绿 | `m25-lifecycle-verify.txt` |

## 4. 性能与规模证据

| 里程碑 | 样本/场景 | 结果 | 证据 |
| --- | --- | --- | --- |
| M21 | 20 万次目标生命周期 × 3 轮 | p99 2.758–2.927 μs | `m21-goal-bench-runs.txt` |
| M22 | 20 万次注意周期 × 3 轮 | p99 0.184–0.185 μs | `m22-attention-bench-runs.txt` |
| M23 | 20 万次决策周期 × 3 轮 | p99 11.630–12.632 μs | `m23-decision-bench-runs.txt` |
| M24 | 20,000 次真实沙箱行动与学习 × 3 轮 | p99 0.656–0.740 μs | `2026-12-03-m24-sandbox-bench-runs.txt` |
| M25 | 20,000 次 L2/L3 tick | L2 p99 1,821 ns；L3 p99 1,893,082 ns | `m25-lifecycle-verify.txt` |

【实读】M25 的 L3 p99.9 与最大值仍受文件系统和调度抖动影响，因此阶段结论是 p99 预算通过，不宣称硬实时保证。原始数值见 `2026-12-03-m25-autonomy.md` 第 5.5 节。

## 5. M25 暴露并修复的问题

### 5.1 紧凑目标快照后继续追加过渡导致重开损坏

【实读】`replace_goal_snapshot` 写紧凑格式头与 `G/H` 行后，`append_goal_transition` 仍追加 `T` 行；原解析器只在非紧凑头下接受 `T`，导致“快照重写 → 新过渡 → 重开”返回 `Corrupted`。修复位于 `prototype/m2/crates/fasti-core/src/goal_store.rs:376`，回归测试位于同文件 `:603`。

### 5.2 同 tick 双决策让已完成目标收到第二个动作

【实读】初版驱动在周期决策后再处理世界事件，可能在同一 tick 排队两个动作；第一个动作完成目标后，第二个动作触发 `InvalidGoal`。修复后顺序为「世界事件 tick/pump → 周期决策 → pump」，见 `prototype/m2/crates/fasti-autonomy/src/lib.rs:407`。

### 5.3 躯体能量耗尽导致自主循环停滞

【实读】首次 30 分钟 soak 在 60 秒后行动数停在 21，并持续到约 240 秒被主动停止：沙箱 Resource 已回补，但决策可用度取躯体能量，而 M24 只有能量消耗、没有外部恢复入口。该次运行不能作为验收证据，保留为 `m25-soak-30m-attempt1-stalled.txt`。

【实读】修复新增 `SomaticState::restore_energy`（`prototype/m2/crates/fasti-core/src/somatic.rs:75`）与慢路径 `Runtime::restore_energy`（`prototype/m2/crates/fasti-core/src/runtime.rs:1029`），写 `KIND_SOMATIC_CHANGED` 审计；环境脚本每 5 秒同时回补沙箱 Resource 和躯体能量（`prototype/m2/crates/fasti-autonomy/src/lib.rs:438`）。

### 5.4 trace hash 只覆盖最后一个事件

【实读】初版 `collect_audit` 对每个事件重新赋值 hash，导致早期轨迹分歧可能被最后一个相同事件掩盖。修复把前序 hash、重启代数、事件字段与因果父节点继续哈希，形成全审计事件链式摘要，见 `prototype/m2/crates/fasti-autonomy/src/lib.rs:548`。

## 6. 工程边界

1. 沙箱四区仍是纯内存状态，重启后从固定初始水位开始；M25 验证目标、学习水位和逻辑时间恢复，不宣称沙箱断电级持久化。
2. 文件存储维持单写者，不提供多写者锁、fencing、网络服务、认证、加密或多租户隔离。
3. `fasti-autonomy` 是验收/运维工位，不是 L0/L1 常驻服务；文件读写与能量恢复走慢路径。
4. 30 分钟 soak 只代表当前云主机 Linux 环境，不是跨平台硬实时保证。
5. 本阶段不接大模型、自然语言、网络服务、真实机器人、多智能体、多写者、多租户或端到端深度强化学习。

## 7. 证据索引

- 阶段总纲：`docs/architecture-design-spec.md` v0.28
- M21 报告：`prototype/m2/benchmarks/2026-12-03-m21-goals.md`
- M22 报告：`prototype/m2/benchmarks/2026-12-03-m22-attention.md`
- M23 报告：`prototype/m2/benchmarks/2026-12-03-m23-decision.md`
- M24 报告：`prototype/m2/benchmarks/2026-12-03-m24-sandbox-learning.md`
- M25 报告：`prototype/m2/benchmarks/2026-12-03-m25-autonomy.md`
- 最终 verify：`prototype/m2/benchmarks/m25-lifecycle-verify.txt`
- 30 分钟 soak：`prototype/m2/benchmarks/m25-soak-30m.json`、`prototype/m2/benchmarks/m25-soak-30m-progress.txt`
- 运维手册：`prototype/m2/docs/MAINTENANCE-OPERATIONS.md` 第 14 节
