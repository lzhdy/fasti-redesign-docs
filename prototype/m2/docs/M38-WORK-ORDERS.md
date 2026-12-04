# M38 工单：最小个体集成场景与工程硬化

- 冻结时间：2026-12-04
- 开工基线：`01544cbe9c1a2117b93c6cb518c3bae5202f9bb3`
- 主线位置：M37.5 外部评审热修收口后、M40 L6 ModelPort 冻结前
- 主要范围：`fasti-autonomy`、`fasti-core` Runtime/Scheduler、M35–M37 集成测试、`scripts/verify.sh`、GitHub Actions、运维/注册表文档
- 范围纪律：只做确定性工程集成、活性/fault 可观测性、长稳和 CI 门禁；不接 LLM、不新增磁盘 DTO/文件家族、不改变 Runtime 单一写者、不放宽 ActionGate/WorldBoundary、不宣称自我意识或门槛 8 达成

## 1. 大白话目标

M38 要回答的不是“它像不像人”，而是“这套最小闭环连续跑起来时，能不能证明它活着、没卡死、故障看得见、重启后能重放、所有容器都有上界”。M35–M37 的零件已经分别有测试，本里程碑把它们放进同一条可重放工程流水线，并把短测、长 soak 和 CI 分工讲清楚。

## 2. 现状实读（M38.1）

### 2.1 已具备的基础

1. `RuntimeStats` 已存在 `self_model_faults`、`other_model_faults`、`social_mirror_faults` 三个累计字段，Runtime 内部也已有对应递增路径。
2. `AutonomyReport` 已输出 tick、重启、行动、学习、目标、存储故障、审计故障、队列/审计/记忆/学习容量、RSS、状态文件大小、trace hash 和最终 zones。
3. `fasti-autonomy` 已支持精确 tick 的确定性 smoke，也支持默认 1800 秒 wall-clock soak；`scripts/verify.sh` 已有 1000 tick autonomy smoke、sandbox smoke 和微基准。
4. 现有 autonomy 测试覆盖相同脚本 trace hash 一致、重启恢复、内部 Sleep 恢复、记忆故障不停机和 L2/L3 tick 预算。
5. M35、M36、M37 各自已有模块级 Runtime 测试、重启 rebuild 测试和只读边界测试。

### 2.2 已确认缺口

1. `AutonomyReport` 尚未透出 M35–M37 的三类 fault，也没有 last progress tick / 最大无进展间隔这类窗口活性字段。
2. 现有 autonomy soak 脚本主要注入通用世界事件和 maintenance sandbox 事件，没有在同一条多会话脚本中显式串联 Other 信封、OtherModel、SelfModel 与 SocialMirror 的 rebuild/只读链路。
3. GitHub Actions 当前只执行 `cargo fmt --all -- --check` 和默认并行 `cargo test --workspace -- --nocapture`，缺少 `cargo check`、all-targets build、单线程确定性全量测试、sandbox/autonomy smoke、nightly/手动长 soak 分层。
4. `scripts/verify.sh` 是完整长验证脚本，但没有把 PR 快速门禁和 release/nightly 长验证拆开。
5. `Runtime::tick()` 当前一次只服务 `due_lanes` 中的第一个 lane，而 `MultiRateScheduler::poll()` 会同时推进所有到期 lane 的下次到期时间；这意味着同一 tick 同时到期的低优先级 lane 可能被跳过一个周期。该问题必须单列调度工单，不能在集成测试或 CI 工单里顺手混改。
6. GitHub Actions 有 Node.js 20 deprecation 注解；它是 runner 平台提示，不是 Rust warning，M38 可随 CI 硬化评估 action 版本，不能把它误写成代码质量失败。

## 3. 拆分工单

### M38.2 AutonomyReport 活性与 M35–M37 fault 透出

- 从 `RuntimeStats` 吸收并在 `AutonomyReport`/JSON 中增加：
  1. `self_model_faults`；
  2. `other_model_faults`；
  3. `social_mirror_faults`。
- 增加确定性活性字段：
  1. `last_progress_tick`：最近一次有效进展所在 tick；
  2. `max_progress_gap_ticks`：最大连续无有效进展 tick 数；
  3. `progress_windows` / `stalled_windows`：按固定窗口统计有进展/停滞窗口数量。
- 有效进展暂限定为成功 sandbox action、成功 learning update、合法 goal transition；单纯世界输入、Sleep 或时钟推进不冒充目标进展。
- `passed` 增加可解释断言：三类模型 fault 的报告值必须能回到 RuntimeStats/审计，停滞窗口不得超过配置阈值。
- 补 Totals 重启累加测试，确保 restart 前后统计不丢、不重复。
- 非目标：不新增网络心跳、不读 wall-clock 作为语义事实、不把活跃性解释成意识或主观体验。

### M38.3 多速率 lane 到期分派校正（独立变更）

- 先补最小失败测试：构造同一 tick 多个 lane 同时到期，断言所有 due lane 都在当前或明确排队的后续处理中得到服务，且逻辑时钟/审计可重放。
- 再修正 Runtime 与 Scheduler 的协作方式，保留 lane 优先级和预算，不允许低优先级 lane 抢占 L0 反射。
- 评估两种方案：
  - 方案 A：Runtime 当 tick 按优先级依次服务所有 due lane；优点是语义直接，缺点是单 tick 工作量增加；
  - 方案 B：Scheduler 保留 due backlog，Runtime 每 tick 按优先级取一个但不推进未服务 lane 的 next due；优点是单 tick 预算稳定，缺点是状态机更复杂。
- 自主拍板倾向：优先方案 B，更符合现有有界 tick 预算；但必须以 benchmark 和重放测试证明不会饿死低优先级 lane。
- 非目标：不引入线程/异步 worker，不改变确定性逻辑时钟。

### M38.4 M35–M37 确定性多会话集成脚本

- 新增一条覆盖完整链路的集成测试：WorldBoundary Other 信封 → Memory 关系/行为事实 → OtherModel rebuild → SocialMirror 候选/冲突/回滚 → SelfModel 只读引用 → DecisionContext 只读携带 → ActionGate 安全裁决 → Audit 重放。
- 脚本中插入显式 restart/restore，验证 Self/Other/SocialMirror revision layer 清空后可从事实连续性重建，且相同双 Runtime trace/snapshot 一致。
- 至少覆盖一个 Accepted 或 PartialAccepted 社会候选、一个 fault reason code、一次只读 DecisionContext 不写事实账本断言。
- 不要求把社会镜映接入收益或安全阈值；M37.5 静态 allowlist 继续有效。
- 非目标：不产生读心、人格、信任排名、自尊、身份核心或关系历史定论。

### M38.5 CI 与 verify 分层门禁

- PR 快速门禁：
  1. `cargo fmt --all -- --check`；
  2. `cargo check --workspace`；
  3. `cargo test --workspace --no-fail-fast -- --test-threads=1`；
  4. `cargo build --workspace --all-targets`；
  5. 短时 sandbox smoke 与 autonomy smoke。
- nightly 或手动 release 门禁：
  1. 完整 `scripts/verify.sh`；
  2. 30 分钟 soak；
  3. 200k 微基准和 maintenance 子进程演练；
  4. 基准 JSON 归档。
- CI 文档必须说明哪些 job 阻断 PR、哪些只做夜间/发布证据，避免把 30 分钟 soak 塞进每个提交导致反馈过慢。
- 同步处理可安全升级的 GitHub Action 版本或消除平台 deprecation 注解；若上游 action 暂无稳定替代，保留为已知平台事项。

### M38.6 30 分钟 soak 与基准产物归档

- 基于 M38.2–M38.4 后的新报告重新跑 1800 秒 soak，归档 JSON、stderr、命令、环境、commit hash 和复现命令。
- 验收关注：trace hash 双跑一致、目标无丢失/重复完成、容器不超上限、RSS/状态文件有上界、最大无进展窗口达标、M35–M37 fault 计数可解释。
- 若出现 tail latency 或平台调度抖动，只如实记录，不用 sleep、跳过审计或降低门控掩盖。
- 非目标：不断电承诺、不网络服务化、不做真实硬件/多租户承诺。

### M38.7 文档矩阵与组件注册表回写

- 更新运维手册中的 AutonomyReport 字段、smoke/soak 命令和故障排查说明。
- 对齐卷 1 工程组件名、卷 3 缺口矩阵和 `component-registry.md` 计数口径。
- 所有新增字段必须区分【脑事实】和【工程约束】：活性/fault 是工程观测，不是心理或生物机制。
- 回写 M26 路线图、M38 工单收口记录、最终 handoff 和 Git/CI 证据。

## 4. 全局验收口径

1. 全量 fmt/check/test/build 继续通过，测试数量只增不减。
2. 相同确定性脚本双 Runtime 的 snapshot、audit sequence 和 trace hash 一致。
3. AutonomyReport 能显示 M35–M37 fault、最后有效进展 tick、最大无进展窗口和容量/RSS 上界。
4. 多 lane 到期场景无静默跳过、无低优先级饿死、无 L0 安全反射被抢占。
5. 短 smoke 可在 PR CI 内稳定运行；长 soak 有手动/nightly 可复现证据和归档产物。
6. Git diff 不出现 LLM 接入、网络服务、线程/异步 worker 扩张、新磁盘 DTO/文件家族、ActionGate/WorldBoundary 放宽。
7. 门槛 1–7 只能给工程代理证据；门槛 8 仍保持外部长期观察，不用模型语气、测试数量或里程碑名称替代。

## 5. 明确不做

- 不实施 M40 ModelPort、ProposalEnvelope 或真实大模型接入；
- 不实施 M42a 持久 provenance schema、schema 迁移或双 Runtime 持久来源重放；
- 不修改 MemoryRecord V3 八字段和 MemoryWriteRequest 七字段；
- 不新增情绪、性格、三观、valence、读心、信任排名、身份核心等心理标签；
- 不把社会镜映候选接入决策收益或安全门；
- 不宣称人格形成、真实情绪、自我意识、长期社会接受或门槛 8 达成。
