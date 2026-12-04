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

## 6. M38.2 收口记录（2026-12-04）

### 6.1 实施结论

M38.2 已完成并推送，源码提交为 `d567c0fc74669355e00a988096622319ccfa30ff`，提交信息 `feat(autonomy): expose liveness and model fault report`；GitHub Actions CI run `47265522053` 结论为 success：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47265522053`。

本工单只增强 `fasti-autonomy` 的确定性观测与报告，不改 Runtime 写边界、不接 LLM、不新增磁盘 DTO/文件家族、不引入网络/线程/异步 worker，也不把活性字段解释为主观体验或自我意识。

### 6.2 字段与行为

- `AutonomyConfig` 新增 `liveness_window_ticks` 与 `max_allowed_progress_gap_ticks`，默认分别为 50 tick 和 500 tick；两者为 0 时返回 `AutonomyError::InvalidConfig`。
- `AutonomyReport`/手写 JSON 新增并透出：
  - `self_model_faults`；
  - `other_model_faults`；
  - `social_mirror_faults`；
  - `last_progress_tick`；
  - `max_progress_gap_ticks`；
  - `progress_windows` / `stalled_windows`；
  - `liveness_window_ticks` / `max_allowed_progress_gap_ticks`。
- 有效进展只统计成功 sandbox action、成功 learning update、合法 goal transition；世界输入、内部 Sleep 和单纯时钟推进不计为目标进展。
- sandbox 有效增量按 `sandbox_actions` 增量减去 `sandbox_action_failures` 增量计算，并使用 `saturating_sub` 防止计数回绕。
- 每 50 tick 关闭一个完整 liveness window；窗口内有有效进展计入 `progress_windows`，否则计入 `stalled_windows`。不足一个窗口的尾部不强行判定，避免短 smoke 误报。
- `last_progress_tick` 在尚无进展时保持 0；`max_progress_gap_ticks` 同时覆盖首次进展前和最近进展后的连续无进展 tick。
- 重启时 `Totals` 跨会话累计 RuntimeStats，liveness 的逻辑 tick、last progress、最大 gap 和当前窗口进展保持连续；新会话的 RuntimeStats 基线重置为 0，避免把上一会话计数重复吸收。
- `passed` 新增硬断言：必须发生过有效进展、最大无进展间隔不得超过配置阈值，且 self/other/social 三类模型 fault 报告值均为 0（正常 soak 基线）。

### 6.3 测试与证据

本地完整验证全部通过：

1. `cargo fmt --all -- --check`；
2. `cargo check --workspace`；
3. `cargo test --workspace --no-fail-fast -- --test-threads=1`：398 项测试通过、0 失败、0 忽略；
4. `cargo build --workspace --all-targets`；
5. `git diff --check`。

新增/增强测试：

- `totals_accumulate_model_faults_across_restart_sessions`：锁定三类模型 fault 在两个 Runtime 会话统计中的累加结果，防止重启丢数或重复计数；
- `liveness_report_tracks_progress_windows_and_model_fault_baseline`：锁定 300 tick 下 6 个完整窗口、0 个停滞窗口、last progress、最大 gap、三类 fault 基线和 JSON 输出；
- `liveness_config_rejects_zero_windows_and_gap_limits`：锁定两个活性配置的非零校验；
- `restart_recovers_goals_without_loss_or_duplicate_completion`：补充重启后的活性连续和三类 fault 基线断言。

1000 tick release autonomy smoke 通过，关键报告值为：`ticks=1000`、`restarts=142`、`last_progress_tick=952`、`max_progress_gap_ticks=48`、`progress_windows=20`、`stalled_windows=0`，三类模型 fault 均为 0，`passed=true`。

### 6.4 边界与后续

- M38.2 的 fault 数值是工程遥测，只能回到 `RuntimeStats` 和审计事件；不产生心理标签、人格结论、关系定论或自我意识宣称。
- M38.3 仍独立处理多速率 lane 同时到期的分派问题，本提交没有修改 Scheduler/Runtime lane 调度策略。
- M38.4 继续补 M35–M37 多会话显式集成脚本；M38.5/M38.6 再做 CI 分层、30 分钟 soak 和基准归档；M38.7 统一回写运维手册、卷 1/卷 3 文档矩阵与组件注册表。

## 7. M38.3 收口记录（2026-12-04）

### 7.1 实施结论

M38.3 已完成并推送，源码提交为 `2e3ad657b0b70ded73d0af4bc7e4d000c0fb9f23`，提交信息 `fix(core): service due scheduler lanes without starvation`；GitHub Actions CI run `47267486070` 结论为 success：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47267486070`。

大白话：旧逻辑每个 tick 虽然能看到所有到期 lane，但只处理优先级最高的第一个，同时调度器已经把其他 lane 的下次到期时间推走，低优先级 lane 会被静默跳过。新逻辑给每个 lane 保留一个固定大小的待办位；高优先级 lane 有活时始终先处理，若它没有可处理事件，就立刻把机会让给排队 lane，队列清空时同一个 tick 内按优先级清空全部待办位。

### 7.2 方案取舍

工单原倾向方案 B（保留 due backlog、每 tick 取一个）。实施前用默认周期复核后确认：严格固定优先级且每 tick 只处理一个 lane 时，只要 L0 持续到期，L1–L6 在数学上仍可能无限等待；若强行让低优先级 lane 越过待处理 L0，又会违反“L0 安全反射不可抢占”。

因此落地为带空转让渡的有界 backlog：

- Scheduler 用固定 `[bool; 7]` 保存 7 个 lane 的待办状态，不做动态队列、不堆多个重复周期；
- lane 已在 backlog 中时，不推进/重复累计它的新 deadline，多个错过周期合并为一个待办位；
- Runtime 严格按 `LaneId::ALL` 优先级弹出；
- 弹出的高优先级 lane 若实际处理到事件，本 tick 立即停止，L0 有活时不会被低优先级抢占；
- 若高优先级 lane 空转（当前队列无可处理事件），继续尝试下一个待办 lane；
- 单 tick 最多遍历 7 个固定 lane，且只有一个 lane 会实际处理非空事件，保持有界预算和确定性。

这保留了方案 B 的固定 backlog 与有界单 tick 工作量，同时避开纯固定优先级的饿死缺陷；没有采用每 tick 无条件服务全部 lane 的方案 A，避免在有事件时把单 tick 最大处理预算放大到全部 lane 预算之和。

### 7.3 代码行为

- `MultiRateScheduler` 新增内部 `pending: [bool; 7]`、`refresh()`、`due_lanes()` 和 `pop_due()`；`poll()` 保留为“刷新并返回当前 backlog 快照”的公开入口。
- `TickReport` 新增 `served_lanes: [Option<LaneId>; 7]`，区分“本 tick 看到哪些到期/待办 lane”和“实际尝试服务了哪些 lane”；`lane` 仍表示最高优先级且第一个尝试的 lane。
- Runtime 保持每个 scheduler tick 只做一次 attention/progress witness 记录，不新增线程、异步 worker、定时器或网络。
- overload 仍按 tick 开始时队列水位计算一次；空队列不会误记 overload。L0 原有 256 预算、降级 64 预算和既有测试口径保持不变。
- `fasti-bench` scheduler 微基准在 `poll()` 后调用 `pop_due()`，让基准覆盖真实入队/出队路径，而不是只测量永久挂起的 backlog 快照。

### 7.4 测试与基准

本地完整验证全部通过：

1. `cargo fmt --all -- --check`；
2. `cargo check --workspace`；
3. `cargo test --workspace --no-fail-fast -- --test-threads=1`：401 项测试通过、0 失败、0 忽略；
4. `cargo build --workspace --all-targets`；
5. `git diff --check`。

新增/更新测试：

- `backlog_keeps_unserved_lanes_and_preserves_priority`：锁定未服务 lane 留在 backlog、L0 重新到期后仍按优先级先出；
- `pending_lane_coalesces_repeated_deadlines_into_one_bounded_slot`：锁定待办 lane 的重复周期不会堆积，backlog 固定为 7 个布尔位；
- `empty_tick_drains_due_backlog_without_silent_lane_skips`：空队列 tick 会尝试全部 7 个到期 lane，不再静默跳过；
- `l0_keeps_priority_and_backlog_reaches_lower_lanes_after_drain`：300 个事件下 L0 连续两 tick 先处理 256 和 44 个事件，队列排空后 L1–L6 在随后 tick 按优先级全部得到服务；
- 原 L0 预算与高水位降级测试继续通过，证明安全 lane 预算和过载口径未被放宽。

基准/烟测：

- scheduler 微基准（10,000 tick）通过，`scheduled_tick p99=3.585us`、`max=18.666us`；
- autonomy 20,000 tick 基准通过，cognitive `p99=4,262ns`（门槛 50ms），regulation `p99=606,434ns`（门槛 100ms）；
- 1000 tick release autonomy smoke 通过，`restarts=142`、`max_progress_gap_ticks=48`、`stalled_windows=0`、三类模型 fault 为 0、`passed=true`；确定性 trace hash 为 `10618009838705198424`，双 Runtime 一致性由既有 autonomy trace 测试继续锁定。

### 7.5 边界与后续

- 本工单只改调度顺序和有界 backlog，不改事件 DTO、存储 schema、ActionGate/WorldBoundary、Runtime 单一写者或 M35–M37 模型只读边界。
- 若上层持续制造永不排空的 L0 事件，L0 仍按安全优先级占用处理机会；本工单保证的是正常有界输入和队列可排空条件下，低优先级 lane 不被静默跳过，不会用低优先级任务抢占安全反射。
- M38.4 继续补 M35–M37 显式多会话集成脚本；M38.5/M38.6 再做 CI 分层和 30 分钟 soak；本工单不把 CI workflow 或长 soak 归档提前混入。

## 8. M38.4 收口记录（2026-12-04）

### 8.1 实施结论

M38.4 已完成并推送，源码提交为 `ad19f007f824bce6298c4a44979cb33fb4f32424`，提交信息 `test(core): cover m35-m37 multi-session integration`；GitHub Actions CI run `47269212108` 结论为 success：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47269212108`。

大白话：这次没有改生产代码，而是新增一条“整条链路从头走两遍、再关机重开一遍”的集成测试，专门防止 M35–M37 的自我、他者、社会镜映组件各自单测都过、串起来却丢事实或重放不一致。

新增测试文件：`crates/fasti-core/tests/m38_integration_tests.rs`。

### 8.2 覆盖链路

- `m35_m37_chain_is_deterministic_and_social_context_remains_read_only`：
  - 经 `WorldBoundary` 连续注入 7 条 Other 信封，经 `pump()` 写入关系/行为事实并重建 OtherModel；
  - 记录一条 CapabilityReference 社会候选并验证可达 `Accepted`，再注入反向候选形成 Active conflict，随后通过审计证据回滚到原 Accepted 候选；
  - 空 ActionOption 决策路径断言 Goal、Learning、Memory、OtherModel、SocialMirror 不被社会上下文改写，且没有 ActionGate safety denial；
  - 激活 Resource 目标后执行一次安全 `Execute`，断言 `DecisionOutcome.denied` 为空、`decision_safety_denied=0`，同时 OtherModel/SocialMirror 快照不变，证明社会镜映没有进入收益或安全阈值；
  - 同一脚本双 Runtime 比较 Self/Other/SocialMirror 快照、关系记忆、RuntimeStats 和 audit fingerprint（kind、parent、payload 四字），锁定确定性重放。
- `restart_rebuilds_m35_m37_views_then_recreates_social_revision_from_facts`：
  - 使用 `FileMemoryStore`、`FileGoalStore`、`FileLearningStore` 显式关闭并重建 Runtime，依次 `restore_goals()`、`restore_learning()`、`restore_memory()`；
  - 重启后 OtherModel 从持久关系/行为事实重建，身份数为 1、observer 为 23、证据数为 7；SelfModel 重建 continuity、capability refs 和 active goal refs；
  - SocialMirror 进程内 revision layer 重启后按设计为空：`revision_version=0`、propositions 为空，但 `continuity_version>0`；
  - 先用不存在证据触发并审计 `MirrorFaultReason::MissingEvidence`，再使用重建后的 last evidence/parent event 重新提交社会候选，候选可达 `PartialAccepted`（工单接受 Accepted 或 PartialAccepted 任一活跃候选）；
  - 断言 self/other model fault 为 0，证明重启重建路径没有把可恢复事实误报成模型故障。

### 8.3 边界说明

- 本工单只新增测试，不改生产 Runtime、Scheduler、DTO、存储 schema、ActionGate、WorldBoundary 或 M35–M37 模块 API。
- SocialMirror 仍不是持久事实账本：重启后 proposition/recent revision 清空，只能基于持久事实和重建证据重新提交；测试按这个真实边界锁定，不把进程内修订层伪装成磁盘事实。
- 重启后重放候选为 `PartialAccepted` 而非首次运行的 `Accepted`，原因是重建后的来源证据触发确定性 bias audit 槽位；两者都属于活跃社会候选，满足 M38.4 验收要求，测试没有通过降低阈值强行制造 Accepted。
- M37/M37.5 的静态 allowlist 和既有 `active_mirror_context_does_not_write_decision_ledgers_during_pump` 继续负责完整只读依赖约束；本测试补充端到端举证，不复制或放宽安全门。
- 不接 LLM、不新增网络/线程/异步 worker、不新增磁盘文件家族、不输出读心、人格、关系历史定论、身份核心或自我意识结论。

### 8.4 验证证据

本地完整验证全部通过：

1. `cargo fmt --all -- --check`；
2. `cargo check --workspace --all-targets`；
3. `cargo test --workspace --no-fail-fast -- --test-threads=1`：403 项测试通过、0 失败、0 忽略；
4. `cargo build --workspace --all-targets`；
5. `git diff --check`。

本地日志已归档到交付目录：

- `m38.4-fmt.log`
- `m38.4-check.log`
- `m38.4-full-test.log`
- `m38.4-build.log`
- `m38.4-diff-check.log`

### 8.5 后续

M38.5 接着实施 CI 与 verify 分层门禁：把 fmt/check/单线程全量测试/all-targets build/短 smoke 放入 PR 阻断门禁，把完整 verify、30 分钟 soak、长基准和基准 JSON 归档放到 nightly 或手动 release 证据链；本工单不提前修改 GitHub Actions workflow。

## 9. M38.5 收口记录（2026-12-04）

### 9.1 实施结论

M38.5 已完成并推送，分为两个源码/工程提交：

1. `d0a603b7911867061a94023bfc49a2f94dd5626e`，提交信息 `ci: split pr gate and release verify`，落地 PR 快速门禁、手动/夜间 Release Gate、短 smoke 脚本和完整 verify 分层；
2. `c74247e50db99db79ede28c2d49d4da6011bc917`，提交信息 `fix(bench): align release verify with v3 contracts`，修复首次 Release Gate 实跑暴露的 goals benchmark 非零 evidence 夹具，以及 Python maintenance self-test 的 V2 旧文件头断言。

大白话：现在 PR 门禁负责“快速拦住明显错误”，Release Gate 负责“上线前把长基准、维护进程和 IPC 全套再跑一遍”。两层都有固定命令和 GitHub Actions 证据；短 smoke 被 release verify 复用，避免两套脚本各说各话。

### 9.2 门禁分层

PR 阻断门禁 `.github/workflows/ci.yml` 在 push/PR 到 `main` 时运行，单 job 顺序执行：

1. `cargo fmt --all -- --check`；
2. `cargo check --workspace`；
3. `cargo test --workspace --no-fail-fast -- --test-threads=1`；
4. `cargo build --workspace --all-targets`；
5. `./scripts/ci-smoke.sh`。

`actions/checkout` 固定为 `v5`，工具链固定 Rust `1.100.1` 并启用 cargo cache；GitHub 运行结果未再出现 Node.js 20 deprecation 注解。

新增 Release Gate `.github/workflows/release-gate.yml`：

- 支持手动 `workflow_dispatch`；
- 支持定时 schedule，cron 为 `0 18 * * *`（注释标明 Asia/Shanghai 02:00）；
- job 超时 90 分钟；
- 唯一验证命令为 `./scripts/verify.sh`；
- 当前只做可复跑验证，还不上传 artifact；30 分钟 soak 和基准 JSON 归档明确留给 M38.6。

`scripts/ci-smoke.sh` 固化 PR 级断言：sandbox 20,000 次迭代必须真实产生行动和学习更新；autonomy 1000 tick 必须 `passed=true`、`restarts>0`、`lost_goals=0`、`duplicate_completions=0`、sandbox/learning 行动大于 0，且 self/other/social 三类 fault 均为 0。`scripts/verify.sh` 在长验证中复用同一脚本，避免 PR 与 release 断言漂移。

### 9.3 首次 Release Gate 失败与修复

首次手动 Release Gate run `47271236746` 在旧 HEAD `d0a603b` 上失败。该失败被保留为工程证据，没有删除或重写历史；排查结论如下：

- `fasti-bench --mode goals` 的 `GoalDraft.evidence` 首次迭代使用 0，而 M28 后 InternalDrive 目标要求非零 evidence，返回 `InvalidEvidence`。修复为 `index as u64 + 1`，只改 goals benchmark 夹具；attention/decision benchmark 已由完整 verify 证明不受同一问题影响，未扩大修改范围。
- `scripts/maintenance_client.py --self-test` 仍断言 compact 后文件头为 `FASTI-MEMORY-V2,4`、旧五字段记录；当前 Rust 文件存储 compact 会原子重写为 `FASTI-MEMORY-V3,4` 和 V3 八字段。Python 自测更新为断言 `FASTI-MEMORY-V3,4` 与 `1,0,0,10,9000,0,0,0`，没有回退 MemoryRecord V3 契约。

这两个问题都属于测试/基准夹具落后于现行工程契约，不是 Runtime 写边界、记忆 schema 或 ActionGate 的生产逻辑变更。

### 9.4 验证与 CI 证据

本地完整 `scripts/verify.sh` 在修复后退出码 0，日志归档为 `m38.5-full-verify.log`。覆盖结果包括：

1. fmt/check/单线程全量 Rust 测试通过：403 项测试通过、0 失败、0 忽略；
2. all-targets build 通过；
3. 200k 微基准、burst/concurrent/scheduled、ports、memory、maintenance、journal compact、goals、attention、decision 等 release benchmark 通过；
4. sandbox 20,000 迭代通过，`sandbox_actions=20000`、`learning_updates=20000`；
5. autonomy 1000 tick smoke 通过，`restarts=142`、`last_progress_tick=952`、`max_progress_gap_ticks=48`、`progress_windows=20`、`stalled_windows=0`、三类模型 fault 为 0、trace hash `10618009838705198424`、`passed=true`；
6. autonomy L2/L3 benchmark 通过，本地该轮 cognitive `p99_ns=3736`（门槛 50,000,000ns），regulation `p99_ns=575263`（门槛 100,000,000ns）；
7. `maintenance_client.py`、`bench-python-maintenance.py`、`maintenance_resilience.py` 和 Python→Rust IPC bench/self-test 全部通过。

远端证据：

- PR CI run `47271970127`：success，HEAD `c74247e50db99db79ede28c2d49d4da6011bc917`，URL：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47271970127`；
- Release Gate run `47272136891`：success，HEAD 同上，URL：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47272136891`；
- 旧 HEAD 首次失败 Release Gate run `47271236746` 保留可审计：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47271236746`。

### 9.5 边界与后续

- M38.5 只拆分并跑通确定性验证门禁，不接 LLM、不新增网络服务、线程或异步 worker，不新增磁盘 DTO/文件家族，不改变 Runtime 唯一事实写者。
- MemoryRecord 保持 V3 八字段、MemoryWriteRequest 保持七字段；本次只更新落后的 Python 自测夹具。
- 活性、fault、trace hash 和 benchmark 都是工程遥测/可重放证据，不输出心理标签、人格结论、关系历史定论、自我意识宣称或伪造生物机制。
- M38.6 继续实施 1800 秒 soak、命令/环境/commit hash 记录和基准 JSON/artifact 归档；M38.7 再统一回写运维手册、文档矩阵和组件注册表。

## 10. M38.6 收口记录（2026-12-04）

### 10.1 实施结论

M38.6 已完成并推送，工程侧共三个提交，工程证据 HEAD 为 `4894bb9df8207839bee1eb3d0aeaa9def8a01617`，提交信息 `ci: use workspace-relative soak artifact path`：

1. `46efae71ff50b876710d1d0ad964b03a4ca93483`，提交信息 `ci: archive 1800 second soak evidence`，新增 `scripts/soak.sh` 和 Release Gate artifact upload；
2. `bf3db6eb042fe96aae6b0a3c386461f13a86447f`，提交信息 `ci: scope soak artifact path to runner job`，第一次修正 artifact 路径作用域；
3. `4894bb9df8207839bee1eb3d0aeaa9def8a01617`，提交信息 `ci: use workspace-relative soak artifact path`，改为静态工作区相对路径并通过手动 dispatch 校验。

大白话：M38.6 把“真跑 30 分钟”和“同一逻辑脚本不睡觉得快速重放”做成一条固定命令。前者证明墙钟长稳和平台抖动可见，后者证明睡眠本身不进入语义状态；两份报告再由脚本逐项比对，并把命令、环境、commit、文件字节数和 SHA-256 一起归档到 GitHub Artifact。

### 10.2 soak 脚本与证据清单

`prototype/m2/scripts/soak.sh` 默认参数固定为：

- `duration-sec=1800`、`tick-ms=100`，即 18,000 个逻辑 tick；
- `restart-sec=300`、`decision-ms=1000`、`goal-cooldown-sec=45`、`progress-sec=60`；
- realtime run 使用 `--duration-sec 1800`，按真实 sleep 跑满 1800 秒；
- deterministic replay 使用 `--ticks 18000`，不睡眠快速执行同一逻辑脚本；
- 两类运行分别使用独立 state 目录，保留既有 `goals.fasti`、`learning.fasti`、`memory.fasti`，不新增磁盘 DTO 或文件家族。

脚本内嵌 Python 校验器硬断言：

1. 两份报告均 `passed=true` 且 tick 数等于 18,000；
2. `lost_goals=0`、`duplicate_completions=0`、`completed_goals>0`；
3. self/other/social 三类模型 fault、audit fault、三类存储 failure、safety denial 均为 0；
4. `max_progress_gap_ticks <= max_allowed_progress_gap_ticks`；
5. realtime 与 deterministic 的语义字段、最终 zones 和 `trace_hash` 完全一致；
6. `manifest.json` 记录 UTC 时间、git commit、tick 参数、两条完整复现命令、Rust/Cargo/uname/Python/平台信息，以及归档文件字节数和 SHA-256。

最终 artifact 包含 10 个证据文件：2 份 JSON 报告、2 份 stderr 日志、两个 state 目录各 3 份持久状态文件；`manifest.json` 在写入自身前枚举这 10 个文件。

### 10.3 活性口径与短测边界

脚本最初把 `stalled_windows == 0` 误设为硬断言。默认 18,000 tick 预跑显示 `stalled_windows=54`，但 `max_progress_gap_ticks=69`，显著小于允许阈值 500，且 Rust `finish()` 的通过条件是最大无进展间隔不得超过 `max_allowed_progress_gap_ticks`，并非要求停滞窗口数量为 0。

因此 M38.6 删除 `stalled_windows == 0` 断言，保留 `max_progress_gap_ticks <= max_allowed_progress_gap_ticks`，并把 stalled window 数量作为观测证据保留。2 秒、1ms tick 等人为压缩时间比例的短测曾出现失败，但它们改变了默认 cadence 和目标节奏，只用于验证失败路径，不作为 M38.6 验收证据。

### 10.4 Workflow 路径修正与审计历史

Release Gate 仍支持手动 `workflow_dispatch` 和 cron `0 18 * * *`（Asia/Shanghai 02:00），job timeout 为 90 分钟。M38.6 后步骤顺序固定为：checkout → Rust 1.100.1 → 环境记录 → 完整 `./scripts/verify.sh` → `./scripts/soak.sh` → 上传 soak evidence。

前两次 workflow 表达式错误保留为审计证据：

- run `47273855746`，HEAD `46efae7...`，event=push，workflow file issue；
- run `47274109441`，HEAD `bf3db6e...`，event=push，workflow file issue；
- 手动 dispatch 曾返回 422，关键错误为 `Unrecognized named-value: 'runner'. Located at position 1 within expression: runner.temp`。

最终修法是不在 env 表达式中使用 `runner.temp`，改为静态路径：job env 使用 `SOAK_ARTIFACT_DIR: target/soak-artifacts/release-gate`；由于 `soak.sh` 会先切换到 Rust 工程根，脚本内路径相对于 `prototype/m2`，upload action 从仓库根拼接为 `${{ env.WORKDIR }}/${{ env.SOAK_ARTIFACT_DIR }}`。上传步骤使用 `actions/upload-artifact@v7.0.2`，配置 `if: always()`、`if-no-files-found: error`、`retention-days: 30`、`overwrite: true`。

### 10.5 本地与远端验收结果

最终 HEAD 的 PR CI run `47274373556` 为 success：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47274373556`。

手动 Release Gate run `47274448405` 为 success：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47274448405`。该 run 于 2026-12-04T05:31:08Z 创建、2026-12-04T06:02:08Z 完成，完整 verify、1800 秒 realtime soak、无睡眠 deterministic replay 和 artifact 上传均通过。

GitHub Artifact 元数据：

- artifact ID：`15814169545`；
- name：`fasti-soak-4894bb9df8207839bee1eb3d0aeaa9def8a01617`；
- size：63,592 bytes；
- expired：false；
- expires_at：2027-01-03T06:02:03Z；
- 保留期：30 天。

本地与远端四次运行的共同语义结果如下：

| 指标 | 结果 |
| --- | --- |
| logical ticks | 18,000 |
| restarts | 5 |
| sandbox actions / learning updates | 866 / 866 |
| goal proposals / transitions | 40 / 160 |
| completed goals | 40 |
| lost goals / duplicate completions | 0 / 0 |
| last progress tick | 18,000 |
| max progress gap / allowed gap | 69 / 500 |
| progress / stalled windows | 306 / 54 |
| max state bytes | 124,147 |
| self/other/social faults | 0 / 0 / 0 |
| audit/store/safety failures | 0 |
| trace hash | `2679075127728463834` |
| report passed | true |

平台相关字段按运行环境如实记录：

| 运行 | wall duration | tick overruns | max tick | max RSS |
| --- | ---: | ---: | ---: | ---: |
| 本地 realtime | 1,800,001 ms | 0 | 91,936 us | 3,128 KB |
| 本地 deterministic | 65,641 ms | 0 | 97,522 us | 3,148 KB |
| GitHub realtime | 1,800,000 ms | 7 | 242,381 us | 5,780 KB |
| GitHub deterministic | 4,084 ms | 0 | 15,762 us | 5,736 KB |

远端 GitHub runner 的 realtime run 出现 7 次 tick overrun，最大 tick 为 242,381us；这是平台调度抖动观测值，不用 sleep、跳过审计或降低门控掩盖。该 run 仍满足 Rust 与脚本的全部语义/容量/fault 硬断言，且 trace hash、语义计数和持久状态文件与其他三次运行一致。本地 realtime run 的 `tick_overruns=0` 只代表该次本地运行，不外推为所有平台承诺。

四个 state 目录中的同名文件 SHA-256 完全一致：

- `goals.fasti`：`080caae6b5d01c4d174c41425ead8a10e70196fdf9a96c8b4f4beeeb5199ebce`；
- `learning.fasti`：`d510a6bdc2ea4cc2a7dfdf145fa435f898f2a99c136f977acf92f8010835189d`；
- `memory.fasti`：`2f0117e7c64e8be25bc08e73acbc82ff1247d8846469d3bf362840141be4458e`。

### 10.6 边界与后续

- M38.6 只固化长稳运行、确定性重放和证据归档，不新增网络服务、线程或异步 worker，不改变逻辑时钟和 Runtime 单一事实写者。
- soak 继续使用既有 Goal/Learning/Memory 文件；MemoryRecord 保持 V3 八字段，MemoryWriteRequest 保持七字段，SocialMirror 仍是进程内 revision layer。
- tick overrun、RSS、stalled window 和 trace hash 都是工程遥测；不输出人格、情绪、读心、信任排名、身份核心、关系历史定论、自我意识宣称或伪造生物机制。
- 30 分钟 soak 通过不等于断电、多租户、真实硬件或长期共处承诺；门槛 8 仍保持外部长期观察，不能由 CI 成功或 soak 通过替代。
- M38.7 接着回写运维手册、卷 1 工程组件名、卷 3 缺口矩阵、`component-registry.md` 和最终文档矩阵。

## 11. M38.7 文档矩阵与组件注册表收口

### 11.1 回写范围

M38.7 只做文档对齐，不改 Rust 运行时代码、磁盘 DTO、脚本门控或 workflow：

- `prototype/m2/docs/MAINTENANCE-OPERATIONS.md`：第 14 节更新为 M25–M38 自主闭环运维，补齐 `ci-smoke.sh`、`verify.sh`、`soak.sh` 分层入口、AutonomyReport 新字段、manifest/artifact、stalled window 与 max gap 口径、模型 fault、trace hash 和 tick overrun 排查。
- `docs/component-registry.md`：基线更新为 M38/v0.44；计数维持 3 ✅、6 🟡、0 ❌、1 🔌，新增 M38 跨切面工程硬化小节并明确 CI/soak 不抬升脑角色完整度。
- `docs/architecture-design-spec.md`：版本更新为 v0.44，补 M38 机制说明、门槛 8 边界和 changelog。
- 根 `README.md` 与 `prototype/m2/README.md`：补 M38 当前门禁、Release Gate、trace hash、artifact、403 项测试和工程遥测边界。
- `prototype/m2/docs/M26-ROADMAP-2026-12-03.md`：补 v0.44/M38 入库注记。

### 11.2 跨卷命名与双标签纪律

卷 1 的能力角色命名继续作为工程组件基线：M38 没有新增解剖式或脑区式组件，只在既有 Runtime、AuditObserver、WorldBoundary、BrainRoles 子角色和测试/门禁脚本上增加可观测与可审计证据。卷 3 中情绪、性格、价值观、关系等虚件仍不能由工程参数直接命名或推断；M38 的 liveness、fault、stalled window、tick overrun、RSS、trace hash、manifest 和 SHA-256 一律标为【工程约束】下的遥测/证据字段。

SelfModel、OtherModel、SocialMirror 的口径保持不变：前两者是 Runtime 内部只读引用/派生视图，SocialMirror 是进程内 revision layer；三者都不是人格、读心器、信任/亲近排名、自尊、身份核心、关系历史定论或自我意识。L6 仍不接真实 LLM，不持有事实写句柄；外部 `SelfSocialPort` 继续占位。

### 11.3 收口结论

M38.7 后，文档矩阵与 M38.1–M38.6 的代码、测试、CI 和 artifact 使用同一口径：工程证据可引用、可审计、可重放，但不把测试成功写成心理或生物事实，也不把组件注册表中的代理层误升级为完整实物。组件计数不变，语言控制仍 ❌，门槛 8 仍未达成。

### 11.4 Git 与 CI 证据

- M38.7 文档矩阵提交：`90a890a89292ad40134261041303dd0e93be1d22`（`docs: align M38 hardening evidence matrix`）。
- 对应该提交的 PR CI run：`47282589465`，status=completed，conclusion=success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47282589465>。
- CI job 在 Rust 1.100.1 上通过 fmt、workspace check、确定性 workspace tests、all-targets build 和短 sandbox/autonomy smoke。
- M38.7 只修改 Markdown 文档，不改 Rust 代码、脚本、workflow 或持久 DTO；M38.6 Release Gate run `47274448405` 与 artifact `15814169545` 继续作为 30 分钟 soak 的工程证据。
