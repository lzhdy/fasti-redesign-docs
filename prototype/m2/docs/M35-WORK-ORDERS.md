# M35 工单：最小自我模型

- 冻结时间：2026-12-04
- 收口时间：2026-12-04
- 开工基线：`9f39b838df3a0ff6d57473ac95ad10c72171183f`
- 收口状态：已完成；代码提交 `c9401773e859a653871db236c2f7f4cb636af900`，测试提交 `9b110b5fb4be3559b8c29929a25a02e8c29a9f0a`，CI run `47191345205` success
- 主线位置：M34「记忆分层与证据引用」完成后，进入阶段 C 的最小自我快照收口
- 主要落点：`self_model.rs`、`port_contracts.rs`、`runtime.rs`、`decision.rs` 只读上下文、审计事件码、M35 集成测试、运维与阶段文档

## 1. 现状重读结论（已核实）

### 1.1 `SelfSocialPort` 仍是无操作占位

【实读】`port_contracts.rs:341-374` 当前只有：

- `SelfSocialQuery { subject: u16, query: u64 }`；
- `SelfSocialSnapshot { available: bool }`；
- `SelfSocialPort::update(...)` 空成功；
- `SelfSocialPort::query(...)` 返回 `available=false`；
- `InMemorySelfSocialPort` 不持有自我或他者状态。

端口契约表中 `SelfSocialPort` 状态为 `Placeholder`，备注明确“自我模型留 M35，他者/关系留 M36”：`port_contracts.rs:157-167`。

### 1.2 代码中没有独立自我模型承载

【实读】`lib.rs:1-23` 的模块清单没有 `self_model`；`lib.rs:77-99` 导出的记忆、端口和运行时类型里也没有自我快照、能力引用或连续性版本。组件注册表当前把“自我模型”标为 ❌，证据为 M26 占位假实现：`docs/component-registry.md:96`。

决策上下文已有 Active goal、LearningHint 和 `memory_evidence` 计数，但这些是决策输入事实，不是自我状态：`decision.rs:483-493`、`runtime.rs:1794-1869`。

### 1.3 可作为自我快照来源的事实账本已经存在

【实读】当前事实层均由既有账本持有，M35 只能引用这些账本，不能另造冲突副本：

- 目标账本：`GoalLedgerSnapshot` 含 `drives`、`goals`、`transitions`、`next_goal_id`、`next_transition_id`：`goal.rs:165-171`。
- 学习账本：`LearningSnapshot` 含 `next_outcome_id`、`last_outcome_id`、`updates_count` 和 `entries`；`LearningEntryState` 含情境 key、动作类型、目标类型、期望奖励、误差 EMA、尝试次数和时间：`learning.rs:141-190`。
- 记忆账本：M34 `MemoryRecord` 含 id、time_ns、kind、content、strength_bp、evidence_id、parent_event_id、relation_key：`memory.rs:59-69`。
- Runtime 已有 `restore_goals`、`restore_learning`、`restore_memory` 三条恢复路径：`runtime.rs:852-884`、`runtime.rs:404-432`、`runtime.rs:985-1013`。

### 1.4 动作结果与反思链路已有审计因果点

【实读】决策执行路径会产出决策事件、动作授权事件、世界动作事件；沙箱结果在 `commit_sandbox_outcome` 中记录动作结果、躯体变化和 Procedural 记忆引用：`runtime.rs:1871-2023`、`runtime.rs:2754-2811`。目标过渡、学习更新和进度见证也已有独立审计事件。

缺口是：这些事实没有汇聚成一个带版本、原因、证据和父事件的只读自我快照；外部叶子模块也还没有明确的只读查询边界。

## 2. 冻结路线：只做可追溯的自我快照引用，不写自传或人格结论

【大白话】M35 不给系统塞一个“内心小人”，也不让大模型编故事。先把已经发生的动作、目标、学习尝试和重大经历引用汇总成一张只读快照：我当前在做什么、有哪些动作情境引用、最近哪些证据支撑了快照更新、版本号是多少。快照只记事实账本的引用和有界摘要，不复制事实全文，更不许反过来改写事实账本。

### 2.1 冻结新增模块与核心类型

新增 `crates/fasti-core/src/self_model.rs`，并在 `lib.rs` 导出只读查询所需类型。

建议冻结类型：

```rust
#[repr(u16)]
pub enum SelfRevisionReason {
    Restored = 0,
    DecisionAction = 1,
    ActionOutcome = 2,
    GoalTransition = 3,
    LearningOutcome = 4,
    ProgressWitness = 5,
}

pub struct SelfActionRef {
    pub action_kind_code: u16,
    pub goal_id: u64,
    pub action_event_id: u32,
    pub outcome_id: u64,
    pub time_ns: u64,
}

pub struct SelfCapabilityRef {
    pub action_kind_code: u16,
    pub goal_kind_code: u16,
    pub context_key: u32,
    pub attempts: u32,
    pub expected_reward_bp: i32,
    pub updated_at_ns: u64,
}

pub struct SelfExperienceRef {
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
    pub kind_code: u16,
}

pub struct SelfRevisionRecord {
    pub version: u64,
    pub reason_code: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
}

pub struct SelfModelSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub last_reason_code: u16,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
    pub active_goal_ids: Vec<u64>,
    pub current_action: Option<SelfActionRef>,
    pub capability_refs: Vec<SelfCapabilityRef>,
    pub experience_refs: Vec<SelfExperienceRef>,
}
```

字段纪律：

- 所有 ID 都是引用编号，不引入自然语言姓名、自传正文、情绪标签、人格评价或关系结论。
- `capability_refs` 只引用 LearningLedger 的情境条目；EMA、奖励、置信度、回退层级仍以 LearningLedger 为权威账本，自我模型不另造第二本技能账。
- `experience_refs` 只保存证据 ID、父事件 ID、时间和记忆类型编码；不复制 MemoryRecord 的 content 正文，也不调整记忆强度。
- `active_goal_ids` 只列当前非终端目标引用；不把目标承诺写成身份核心或人格特质。

### 2.2 版本、原因、证据与审计

`SelfModel` 由 Runtime 持有，内部更新方法只允许 Runtime 组合根调用：

1. 每次接受一条有效修订，`revision_version` 单调递增；`continuity_version` 以既有事实高水位为基线。
2. 每条活修订必须带：原因码、非零证据 ID、父事件 ID、逻辑时间。
3. 审计新增事件码：
   - `KIND_SELF_MODEL_UPDATED = 42`
   - `KIND_SELF_MODEL_QUERIED = 43`
4. 新增模块常量 `MODULE_SELF = 15`。
5. 更新事件载荷记录版本、原因码、证据 ID、父事件/目标 ID；查询事件只记录查询键、快照引用数量和版本，不把快照正文写入审计环。
6. 零证据、零父事件的活修订不得写入自我状态；非法输入按既有 fault 口径记录审计故障，不 panic、不阻断主闭环。

### 2.3 数据来源与更新路线

#### 决策动作提交

`DecisionDisposition::Execute` 选中第一个计划步骤时：

- 记录 `SelfActionRef`：动作类型码、goal_id、动作事件 ID、逻辑时间；
- 原因码为 `DecisionAction`；
- 证据指向动作授权/动作事件，父事件指向决策事件；
- 只更新“当前动作引用”，不改写价值账本。

#### 沙箱动作结果

`commit_sandbox_outcome` 成功提交目标账本和学习账本后：

- 补齐当前动作引用的 `outcome_id`；
- 若 LearningLedger 产生或更新条目，生成对应 `SelfCapabilityRef`；
- 若写入 Procedural 记忆，把该证据加入 `experience_refs`；
- 原因码为 `ActionOutcome` 或 `LearningOutcome`，证据优先使用 outcome_id / learning outcome_id，父事件使用世界动作事件 ID。

#### 目标过渡

GoalTransition 提交后：

- 刷新 Active/Suspended goal ID 列表；
- 记录原因码 `GoalTransition`、过渡证据和父事件；
- 不把目标优先级或进度写成自我评价。

#### 进度见证

`ProgressWitness` 路径可作为 `ProgressWitness` 原因刷新当前动作/目标引用和最近经验引用；M35 不把见证强度解释成自信水平、自尊或能力评分。

### 2.4 重启恢复：从既有事实账本重建，不新增自我磁盘文件

【决策利弊】

- 方案 A：新增独立自我快照文件。好处是修订日志可直接持久化；代价是新增磁盘 DTO、单写者和撕裂尾恢复口径，容易把自我叙事事实化。
- 方案 B：M35 先从既有 Goal/Learning/Memory 账本重建只读快照。好处是不新增磁盘家族，事实层和自我引用边界最清楚；代价是进程内当前动作、最近一次修订文本和内存修订日志不跨进程保留。

**M35 冻结采用方案 B。** 不新增 `FileSelfStore`，不新增自我磁盘格式。

恢复顺序：

1. `restore_goals`；
2. `restore_learning`；
3. `restore_memory`；
4. Runtime 调用内部 `rebuild_self_model()`。

重建规则：

- `continuity_version` 取既有事实高水位：目标过渡 ID、学习 outcome ID、记忆记录/证据 ID 的最大值；空账本为 0。
- `revision_version` 从恢复后的连续性高水位接续，不在空快照上伪造历史版本。
- `active_goal_ids` 从恢复后的 GoalLedger 非终端目标重建。
- `capability_refs` 从 LearningSnapshot.entries 重建。
- `experience_refs` 从恢复后的 Episodic/Procedural 记忆按时间 bounded 召回。
- `current_action` 重启后为 `None`：在途动作不是持久事实，不在重启后伪造“刚才正在做什么”。
- 内存修订日志本轮只保留有界窗口，不承诺跨进程持久化；完整版本链、离线汇编和回滚点留后续维护/叙事里程碑。

### 2.5 只读消费者边界

- Runtime 暴露 `self_model_snapshot()` 只读克隆查询；不向 Decision/Attention/Learning/Goal 暴露 `&mut SelfModel`。
- DecisionContext 可携带只读 `SelfModelSnapshot` 或其必要引用，用于动作/目标溯源；M35 **不把自我快照接入决策价值账本**，不增加新的 self/relationship benefit 权重。
- 静态隔离测试继续扩展：`decision.rs`、`attention.rs`、`learning.rs`、`goal.rs`、`motivation.rs` 不得引用 Runtime 自我更新方法，不得持有可变自我模型引用。
- `SelfSocialPort` 保留给 M36 他者模型；本轮只补自我侧只读查询位，他者侧继续返回不可用占位。

### 2.6 事实层保护

- 自我模型没有任何改写 MemoryRecord、Goal、LearningEntry 的公开方法。
- 快照引用的证据若在热记忆容量淘汰后不可召回，查询侧应按缺失处理，不得补造一条“我记得”的记录。
- 自我修订不能修改原始世界事件、动作结果、学习 EMA 或目标状态；事实层版本和证据链以原账本为准。
- 测试必须锁定：触发一次自我更新后，对应 MemoryRecord / Goal / LearningEntry 的原值不变。

## 3. 成本、失败降级与工程边界

### 3.1 有界与确定性

- `capability_refs` 上限为既有动作槽位数（8）；`experience_refs` 默认上限 16；修订日志默认上限 32。
- 所有列表查询带 limit，不返回无界 Vec。
- 相同脚本、相同初始账本的双 Runtime，重建后的版本、证据引用、目标引用和动作引用必须一致。
- 自我快照更新不得引入随机数、网络请求、线程、异步 worker 或外部时间源；逻辑时间继续使用 `LogicalClock`。

### 3.2 失败语义

- 活修订零证据/零父事件：拒绝写入自我状态，记录 audit fault，统计一次 self model fault。
- 事实账本恢复失败：沿用既有 Goal/Learning/Memory 恢复错误语义；自我重建只使用已成功恢复的账本，缺失侧保持空引用，不猜测历史。
- 自我快照内部故障不阻断世界事件、决策、沙箱动作或学习账本提交；它是派生视图，不是主闭环写者。
- 恢复后找不到旧经验证据：该引用不出现在快照中，不标记为“遗忘但确认存在”。

### 3.3 明确不做

- 不接 LLM、向量库、embedding、自然语言自传、姓名生成、自我叙事摘要或全文检索；
- 不输出意识、主观体验、自由意志、人格、情绪、性格、自尊、身份核心结论；
- 不做他者信念、意图猜测、信任、亲近、关系权重或声誉模型；这些留 M36；
- 不让自我快照在 M35 进入 Decision 价值账本；社会镜映和自我校准权重留 M37；
- 不复制 LearningLedger，不造第二本冲突技能账；
- 不新增自我磁盘文件、二进制数据库、多写者锁、网络服务、认证或多租户能力；
- 不破坏 M29 反射、M30 躯体保护、M31 内分泌闭环、M32 目标—动作—学习对齐、M33 资源恢复和 M34 分层记忆。

## 4. 拆分工单

### M35.1 自我模型现状重读与工单设计

- 核对 `port_contracts.rs`、`runtime.rs`、`decision.rs`、`goal.rs`、`learning.rs`、`memory.rs` 和既有静态写者隔离测试；
- 冻结自我快照类型、版本/原因/证据/父事件口径、恢复重建规则、有界容量和只读消费者边界；
- 验收：本文件入库，路线和常量冻结，未改生产代码。

### M35.2 自我模型结构与 Runtime 接线

- 新增 `self_model.rs` 与导出类型；
- Runtime 持有 `SelfModel`，新增内部更新和重建入口；
- 决策动作、沙箱结果、目标过渡、进度见证按冻结路线刷新快照；
- 新增自我更新/查询审计事件码和模块常量；
- 保持 Runtime 为唯一自我状态写者。

### M35.3 持久恢复、只读边界与重放契约测试

至少覆盖：

1. 有效活修订递增版本，原因、证据、父事件进入审计快照；
2. 零证据或零父事件活修订被拒绝，不产生野自我状态；
3. 目标过渡后 Active goal 引用列表刷新；
4. 成功学习后能力引用指向 LearningLedger 情境条目，duplicate 不新增冲突能力账；
5. 动作结果后当前动作引用补齐 outcome_id；
6. 重启恢复 Goal/Learning/Memory 后，连续性版本、关键证据、能力引用和经验引用可重建，当前动作为空；
7. 自我更新不改变原始记忆、目标或学习条目；
8. Decision/Attention/Goal/Learning 等叶子模块静态引用禁区不能直写自我模型；
9. 双 Runtime 相同脚本重放，自我快照版本和引用一致；
10. 经验证据缺失时查询侧按空引用处理，不补造记忆。

### M35.4 文档回写、验证与 Git 收口

- 回写 M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单；
- 跑完整验证：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 推送远端并确认 GitHub Actions success；
- 沉淀 M35 handoff，明确最终 HEAD、CI、测试数、证据路径和 M36 开工指针。

## 5. 验收断言对照

1. **自我模型更新有版本、原因、证据和审计**：每次接受的活修订都有单调版本、原因码、非零证据 ID、父事件 ID 和审计事件。
2. **重启后连续性版本和关键证据可恢复**：从既有 Goal/Learning/Memory 账本重建高水位版本、能力引用和经验引用；本轮不承诺在途动作和内存修订日志跨进程保留。
3. **决策模块只读自我模型，不能直写自我状态**：Decision 只接收只读快照/引用；静态测试保证叶子模块拿不到可变写入口。
4. **事实层记录不被自我叙事偷偷改写**：自我模型只引用事实账本，不复制或改写原始事件、目标、学习 EMA 和记忆强度。

## 6. M35.1 冻结证据

- 本阶段只新增本工单，未改生产代码。
- 基线 HEAD：`9f39b838df3a0ff6d57473ac95ad10c72171183f`。
- 本地验证命令均通过：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 测试基线：335 passed / 0 failed / 0 ignored；本阶段未新增测试。
- 冻结提交：`e60baa0016a7676445653978e50b2fdd0fb2a01e`（`M35: freeze minimal self model work order`）。
- 冻结提交 CI：GitHub Actions run `47179632393` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47179632393>。
- 证据日志位于交付目录：`m35-design-fmt.log`、`m35-design-check.log`、`m35-design-full-test.log`、`m35-design-build.log`、`m35-design-ci-run.json`、`m35-design-ci-success.log`、`m35-design-head.txt`。

## 7. 收口记录

### 7.1 代码与测试

- 生产代码提交：`c9401773e859a653871db236c2f7f4cb636af900`（`M35: wire minimal self model snapshot`），CI run `47190241278` success。
- 测试提交：`9b110b5fb4be3559b8c29929a25a02e8c29a9f0a`（`M35: add self model recovery and replay tests`），CI run `47191345205` success。
- 本地最终验证（Rust 1.100.1）：
  - `cargo fmt --all -- --check`：通过；
  - `cargo check --workspace`：通过；
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`：345 passed / 0 failed / 0 ignored；
  - `cargo build --workspace --all-targets`：通过。
- 测试拆分：180 fasti-core unit、140 fasti-core integration、6 fasti-autonomy、19 fasti-maintenance、0 doc-tests。

### 7.2 工程决策与利弊

- **DecisionContext 不携带自我快照**：工单允许“携带快照或必要引用”，本轮选择由 Runtime 单独暴露 `self_model_snapshot()` 和 `query_self_model(query_key)`。大白话利弊：决策上下文保持轻量，避免把自我引用复制进每个候选估值；代价是 Decision 需要后续在明确消费场景下再经 Runtime 查询，当前不把自我快照接进价值账本。
- **不新增自我磁盘 DTO**：重启后从 Goal/Learning/Memory 既有账本高水位重建。大白话利弊：避免另造一套可能冲突的自我事实文件；代价是内存修订日志和在途动作不跨进程保留，重启后 `current_action=None`。
- **非 duplicate 学习结果仍归 ActionOutcome 修订路径**：`SelfRevisionReason::LearningOutcome=4` 已保留枚举位，当前沙箱结果接线统一使用动作结果原因码。大白话利弊：修订入口少而稳，证据链直接回链动作 outcome；后续若需要区分“动作结果”和“学习账本更新”两类自我修订，可在 M37 自我校准阶段再细化原因码。

### 7.3 遗留边界

- 自传离线汇编、身份核心保护、跨进程修订版本链、自我校准权重和持久长期承诺仍未实现。
- 他者信念、意图猜测、反例/衰减、关系权重、信任/亲近和声誉模型留 M36。
- 自我快照不进入 Decision 价值账本，不产生 self/relationship benefit 权重；不接 LLM、向量库、embedding、自然语言自传或姓名生成。
- 文档提交：`092a3be4996b06a451b5e58233801b302d86b401`（`M35: document minimal self model closure`）；收口记录提交：`297fcc577d59e75b3e27b59cf3b6c454e241e7d8`（`M35: record work order closure`），该提交 CI run `47192677325` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47192677325>。
- 最终 HEAD、最终 CI run 与后续 M36 开工指针见交付目录 M35 handoff。
