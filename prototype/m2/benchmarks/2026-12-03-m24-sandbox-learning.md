# M24 确定性四区沙箱与情境学习基准报告

日期：2026-12-03

环境：云主机 Linux x86_64（Debian 6.6.95 内核），4 vCPU，8,128 MiB 内存，Rust 1.100.1 / Cargo 1.100.1

> 状态：M24 已收口。最终 `verify.sh` 全绿（exit 0）：`cargo fmt` check、222 项测试（123 unit + 80 integration + 19 maintenance）、全部既有基准、M24 20,000 次沙箱+学习烟测（`sandbox_actions=20000`、`learning_updates=20000`）及维护自检均通过。下文三轮 Release 数字为最终代码树连续 3 轮实测结果。

## 1. 范围

M24 在 M21 驱动/目标账本、M22 注意分配、M23 决策与短程规划之上落地行动结果闭环：

1. **确定性四区沙箱**：`DeterministicSandbox` 维护 Resource、Threat、Uncertainty、Maintenance 四个水位区，取值 0..=10,000 bp；只做确定性整数运算，无 I/O、无随机数、无浮点。
2. **有界情境学习**：`LearningLedger` 按动作 + 目标类型 + 四区水位桶打包情境 key，维护期望奖励与快/慢误差 EMA、尝试次数与有界置信度；逐级回退解析，不跨动作混桶；回退候选按尝试次数最多 → 最近更新 → key 最小确定性选取单条，不做统计聚合；条目与更新窗口均有界。
3. **Runtime 第三存储泛型**：`Runtime<S, G, L: LearningStorePort>`，配套内存与文件学习存储；跨会话恢复学习水位与条目。
4. **跨会话学习编号**：反馈 `outcome_id` 取自学习账本 `next_outcome_id`，持久单调递增；沙箱本地 `outcome_id` 仅作审计引用。
5. **二次安全门**：动作离开总线后、沙箱执行前再过一次同一 `ActionGate`，保留可逆性位。
6. **驱动/沙箱镜像**：四区为权威源镜像驱动；Energy = 10,000 − Resource；Threat 与世界威胁取 max；Commitment 保留；绝对水位镜像，不做 delta 累加。
7. **目标进度显式完成**：推进达到 target 时在同一副本账本内先记进度再显式完成，不只截断进度。
8. **故障重试与有界条目/窗口**：预览 → 追加 → 副本账本批量落盘 → 账本 apply → 回写沙箱；学习追加或目标提交失败时不回写真实沙箱与热目标账本；学习 apply 位于目标提交之后，若失败目标可能已提交（preview 正常路径不应触发），真实沙箱仍不回写；学习存储可能已保留幂等候选更新，重试逐项校验后吸收；文件学习存储追加日志 + 原子快照 + 1,024 行 best-effort 自动压缩。

## 2. 默认参数

| 参数 | 默认值 | 作用 |
| --- | ---: | --- |
| 沙箱区域数 | 4 | Resource / Threat / Uncertainty / Maintenance |
| 水位取值域 | 0..=10,000 bp | 饱和截断，不越界 |
| 学习条目容量 | 256 | 容量满按尝试次数最少 → 最旧 → key 最小确定性淘汰 |
| 近期更新窗口 | 64 | 内存中保留的最近 `LearningUpdate`，超出丢弃最旧 |
| 快速 EMA α | 500 bp（5%） | 期望奖励与快速误差 |
| 慢速 EMA α | 100 bp（1%） | 慢速误差 |
| 初始误差 | 5,000 bp | 快慢误差初始值 |
| 情境桶宽 | 2,500 bp | 每区 2bit，0..=3 四桶 |
| 中性动作价值 | 5,000 bp | 无条目时的默认映射 |
| 置信度公式 | `10,000 · n / (n + 4)` | 尝试次数有界渐近 10,000 |
| 文件压缩阈值 | 1,024 行 `U` | best-effort 压缩为条目镜像，失败保留高水位下次再试 |

动作效果（确定性整数，基点）：

| 动作 | 奖励 | 水位/进度效果 | 能量成本 |
| --- | ---: | --- | ---: |
| Observe | +600 | Uncertainty −2,500（饱和到 0） | 300 |
| AdvanceGoal | +800 | Resource −1,000，目标进度 +2,500；Resource < 1,000 时失败、奖励 −500、不耗资源 | 500 |
| MitigateThreat | +900 | Threat −3,000（饱和到 0） | 1,000 |
| Maintain | +700 | Maintenance −3,000（饱和到 0） | 800 |

Wait、Sleep、RequestConfirmation、AbandonGoal 在沙箱中返回 `UnsupportedAction`；重复或回退动作编号返回 `DuplicateAction`；AdvanceGoal 缺目标 ID 或目标类型返回 `InvalidGoal`。Runtime 在沙箱执行前额外要求 AdvanceGoal 的目标存在且为 `Active`，非 Active 目标直接拒绝且不写学习存储。

## 3. Runtime 集成

【实读】`Runtime` 泛型参数为 `S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort`；`with_all_stores` 一次性注入三存储，默认 `Runtime::new` 装配 `InMemoryLearningStore`。`with_sandbox` 配置时立即把四区绝对水位镜像到内存驱动，保证首次 `drives()`/决策前就看到初始水位；持久化在首次沙箱注入或行动时经副本账本提交。配置沙箱的世界事件会把威胁注入 Threat、新证据注入 Uncertainty，避免决策选中零效果动作。`restore_learning` 从学习存储恢复账本，失败只增加 `learning_store_failures` 并写因果审计故障，不覆盖热状态。

【实读】`handle_sandbox_action` 提交顺序：学习 `preview` → `append_learning_update` 幂等追加 → 副本账本内驱动镜像 + `record_progress`/按需 `complete` + `replace_goal_snapshot` → 学习 `apply` → 全部成功后才回写真实沙箱并计数。学习追加或目标提交失败时，真实沙箱与热目标/驱动账本均不提交，热学习编号不推进；`learning.apply` 位于目标提交之后，若其失败则目标可能已提交（preview 已校验，正常路径不应触发），真实沙箱仍不回写。学习存储可能已保留候选 N（热账本仍为 N−1），重试按编号逐项校验并幂等吸收，不会触发 `DuplicateAction`。结果失败（如资源不足）仍计一次 `sandbox_actions`，并累加 `sandbox_action_failures`。

【实读】`RuntimeStats` 新增 `sandbox_actions`、`sandbox_action_failures`、`learning_updates`、`learning_duplicates`、`learning_store_failures`；`RuntimeSnapshot` 新增 `sandbox_zones`、`learning_entries`、`learning_updates`、`learning_progress_bp`。审计事件：`KIND_SANDBOX_EVENT`、`KIND_ACTION_OUTCOME`、`KIND_LEARNING_UPDATED`、`KIND_DRIVE_CHANGED`、`KIND_AUDIT_FAULT`。

## 4. 验证结果

【实读】最终 `./scripts/verify.sh` 全绿（exit 0）：`cargo fmt` check、222 项测试（123 单元 + 80 集成 + 19 维护进程）、全部既有基准、M24 20,000 次沙箱+学习烟测与维护自检均通过。烟测输出 `iterations=20000`、`sandbox_actions=20000`、`learning_updates=20000`，该轮 p99 为 0.699 μs。`verify.ps1` 已同步更新，但当前 Linux 云主机未执行 Windows 脚本。完整原始输出见 `m24-lifecycle-verify.txt`。

M24 运行时集成测试覆盖：行动结果反馈学习与审计、反馈编号取自学习账本而非沙箱本地编号、预览成功才推进编号、重复动作不双驱动/双奖励、达标目标显式完成、学习存储失败后沙箱可重试、驱动批量落盘可恢复、跨会话学习水位恢复而沙箱编号从 1 开始、快照携带四区与学习字段、沙箱事件注入审计、默认提示不改动 M23 决策基线、未配置沙箱时行动仍写输出但不计沙箱/学习统计、非 Active 目标动作不占学习编号、世界威胁/新证据注入对应沙箱区、零水位动作不产生有效决策见证、`sandbox_mut` 后 `drives()` 立即镜像。

## 5. 沙箱 + 学习周期基准

烟测命令：

```bash
cargo run --release -p fasti-bench -- --mode sandbox --iterations 20000
```

verify 脚本断言：输出包含 `iterations=20000`，且 `sandbox_actions` 与 `learning_updates` 均不低于迭代数的 1/10（2,000），即与迭代数同量级；低于阈值判定为 Runtime 空转模式，明确失败并报告主控，不判通过。

【实读】连续 3 轮 Release 结果（最终 bench 为直接 `execute → preview/apply` 微基准，每轮均执行 20,000 次真实动作与学习更新）：

| 轮次 | iterations | sandbox_actions | learning_updates | p50 | p95 | p99 | p99.9 | max | 吞吐 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 20,000 | 20,000 | 20,000 | 0.429 μs | 0.530 μs | 0.656 μs | 4.029 μs | 17.036 μs | 1,989,183/s |
| 2 | 20,000 | 20,000 | 20,000 | 0.430 μs | 0.529 μs | 0.664 μs | 4.102 μs | 40.841 μs | 1,971,641/s |
| 3 | 20,000 | 20,000 | 20,000 | 0.434 μs | 0.629 μs | 0.740 μs | 4.546 μs | 20.555 μs | 1,908,922/s |

p99 范围为 0.656–0.740 μs。完整原始输出见 `2026-12-03-m24-sandbox-bench-runs.txt`。

### 5.1 历史诊断（bench 修复前，非验收基准）

【实读】2026-12-03 代码工位并发修改期间，旧 Sandbox 模式曾走 `Runtime::decide_now → pump` 闭环，500 次迭代探针中只有 4 次行动/学习更新，属于目标完成后的空转模式。该探针已由直接沙箱执行 + 学习账本应用的微基准替代，其延迟数字不代表当前 M24 热路径，**不得作为验收基准引用**。

## 6. 已知限制与边界

1. 沙箱是纯内存确定性假实现，不持久化；沙箱本地 `outcome_id` 重启后从 1 开始，跨会话连续性只由学习账本编号水位承担。
2. 学习账本是固定点基点 EMA 启发式，不是校准概率；情境分桶粒度为 2,500 bp，相邻桶边界附近不做插值。
3. 文件学习存储只验证端口边界与 torn-tail/原子替换恢复，不提供生产级持久化；不宣称父目录 fsync、首次创建目录项或断电级持久化。
4. 学习/目标/记忆文件端口均不进入 L0/L1 热路径；当前为单写者部署模型。
5. 本工位不接大模型、自然语言、网络服务、真实机器人、多智能体或多写者；询问与解释仍使用稳定问题码，不包含自然语言文本。
6. 基准数字以云主机 Linux 沙箱为准，不代表个人电脑 Windows 或安全关键实时平台的延迟表现。
7. Sandbox Resource 只被 AdvanceGoal 等动作消耗，没有自动恢复或 Rest 动作；长时间运行必须由外部 `inject_sandbox_event(Resource, ...)` 回补，否则终会耗尽并持续获得负奖励。这不是 bug，但表示当前沙箱不是资源自持闭环；bench 已按需回补，Runtime 集成测试未覆盖长期资源流入。
8. 跨文件事务顺序是 learning append → goal snapshot → learning apply → sandbox。若在 learning append 后、goal commit 前崩溃，重开会恢复学习更新 N，但该动作的目标进度可能丢失且不会重放，以避免重复计奖。这是 at-most-once 选择，不保证“所有已学习动作都已完成目标”；目标进度可能落后于学习水位。
9. 若候选更新 N 已写入学习存储但目标提交失败，后续动作必须携带完全相同的候选 N 才能通过逐项校验；目标被 abandon/切换或原动作已不可重试时，N 可能持续阻塞不同动作。非 Active 目标预检只能挡住确定性无效动作，不能覆盖所有状态变化。当前处置原则是必须重试同一动作，无法重试时需显式恢复或人工处置；prepared/abort 记录留待后续里程碑。
10. 文件学习存储的 1,024 行压缩为 best-effort；持续压缩失败时 journal 可能继续增长，当前 `RuntimeStats` 没有独立压缩失败计数。正常路径条目与近期窗口有界，但持续故障下不能宣称日志文件严格有界，需运维监控磁盘与存储错误。
