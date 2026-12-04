# M37 工单：社会镜映与自我校准

- 冻结时间：2026-12-04
- 开工基线：`55e6b656824aab173ae9b2c59f1f10f6139060a0`
- 主线位置：M36「他者模型与关系历史」完成后，进入社会镜映候选证据、来源分级、冲突审计、偏差审计位和自我修订追溯
- 主要落点（计划）：`social_mirror.rs`、`self_model.rs`、`other_model.rs`、`memory.rs` 只读引用、`decision.rs` 只读上下文、`event.rs`、`runtime.rs`、M37 集成测试、运维与阶段文档
- 对应正本：`docs/architecture-design-spec.md:182`、`docs/architecture/类人心智架构-第9卷-他者心智与社会镜映-2026-12-02.md:139-213`

## 1. 现状重读结论（已核实）

### 1.1 M36 收口状态

【实读】M36 总交接件记录：M36 已完整收口；最终 HEAD 为 `55e6b656824aab173ae9b2c59f1f10f6139060a0`，最终 GitHub Actions run `47223204600` success；本地全量测试 362 passed / 0 failed / 0 ignored。

【实读】本轮 M37.1 基线复核：仓库在 `main` 上干净，HEAD 仍为 `55e6b656824aab173ae9b2c59f1f10f6139060a0`；重新执行 fmt / check / test / build 均通过，基线仍为 **362 passed / 0 failed / 0 ignored**。

### 1.2 自我模型只有事实账本派生引用，没有社会评价通道

【实读】`self_model.rs:65-89` 的 `SelfModelSnapshot` / `SelfModel` 只包含 Active/Suspended goal ID、当前动作引用、LearningLedger 能力情境引用、Episodic/Procedural 经验引用和修订版本链。活修订入口为决策动作、动作结果、目标过渡和进度见证：`self_model.rs:110-190`、`:192-230`。

【实读】自我修订校验拒绝零证据或零父事件：`self_model.rs:251-273`；经验引用只接受 Episodic/Procedural 记忆，不复制记忆正文或强度：`self_model.rs:343-389`。当前快照不进入 Decision 价值账本，也没有他者评价、来源分级、冲突状态或偏差审计位。

### 1.3 他者模型已有身份、行为证据、支持/反例和关系权重，但不承载自我校准

【实读】`other_model.rs:96-114` 暴露 `OtherRelationshipRef` 与 `OtherModelSnapshot`；行为证据按关系键归并身份：`other_model.rs:168-268`；反例只更新 counter 计数和反例证据引用，不删除支持证据：`other_model.rs:271-337`；重启从 Relational 记忆重建身份和证据引用：`other_model.rs:339-436`。

【实读】关系引用当前只供决策上下文读取：`runtime.rs:2101-2112`；M36 决策单元测试锁定关系权重只进入 Observe / RequestConfirmation，不进入 MitigateThreat / AdvanceGoal。他者模型不回写 SelfModel。

### 1.4 记忆、决策与端口边界

【实读】M34 记忆类型固定为 Episodic=0、Semantic=1、Procedural=2、Relational=3：`memory.rs:6-10`；`MemoryRecord` 八字段为 id、time_ns、kind、content、strength_bp、evidence_id、parent_event_id、relation_key：`memory.rs:60-69`。M37 不新增记忆类型、磁盘 DTO 或文件家族。

【实读】`DecisionContext` 当前只有 `other_relationship: Option<OtherRelationshipRef>`：`decision.rs:483-494`；关系权重在 Observe / RequestConfirmation 候选中写入 Relationship 账本：`decision.rs:773-777`。既有 Consistency 账本存在，但尚未被社会镜映使用。

【实读】`SelfSocialPort` 仍是外部无操作占位：`port_contracts.rs:341-374`；端口元数据状态为 Placeholder：`port_contracts.rs:157-167`。M37 先补 Runtime 内部社会镜映派生视图，不把外部社交适配器标记为已落地。

【实读】当前源码 grep 未发现既有 mirror/projection/stereotype/overmentalization 社会审计模块；`runtime.rs` 的 `apply_sandbox_mirror` 只是沙箱四区到驱动状态的镜像，`decision.rs` 的 conflict 只是价值候选仲裁，均不是社会镜映链路。

## 2. 冻结路线：把他人评价收窄成带来源、可仲裁、可追溯的候选修订

【大白话】M37 不做“别人一句话就改变我是谁”，也不猜对方内心。先做三件确定性的事：

1. 把经 M36 他者身份引用过的编码材料收为社会镜映候选，记录来源关系、证据链、来源分级、权重和置信度；
2. 低权重、低证据或多方冲突的候选只能 Held / Reject / PartialAccepted，不能直接覆盖既有自我引用；
3. 所有自我侧候选修订都进独立修订视图，保留版本、父事件、来源、冲突和偏差审计位；事实层 Goal / Learning / Memory 不改写，旧修订可追溯，可回滚到上一版本。

### 2.1 新增模块与核心类型（计划）

新增 `crates/fasti-core/src/social_mirror.rs`，并在 `lib.rs` 导出只读快照所需类型。`SelfModel` 仍只负责 M35 事实引用；`SocialMirrorModel` 负责社会候选与修订视图，二者由 Runtime 组合根分别持有。

建议冻结枚举：

```rust
#[repr(u16)]
pub enum MirrorSourceGrade {
    DirectObserved = 0,
    RelationalHistory = 1,
    ContextOnly = 2,
    Unverified = 3,
}

#[repr(u16)]
pub enum MirrorTargetArea {
    GoalReference = 0,
    CapabilityReference = 1,
    ExperienceReference = 2,
    GeneralReference = 3,
}

#[repr(u16)]
pub enum MirrorDisposition {
    Proposed = 0,
    Accepted = 1,
    PartialAccepted = 2,
    Held = 3,
    Rejected = 4,
    Countered = 5,
    Superseded = 6,
}

#[repr(u16)]
pub enum MirrorBiasFlag {
    Projection = 0,
    Stereotype = 1,
    OverMentalization = 2,
    SingleCue = 3,
    MissingAlternative = 4,
}
```

建议冻结引用结构：

```rust
pub struct MirrorSourceRef {
    pub relation_key: u64,
    pub observer_id: u16,
    pub source_grade_code: u16,
    pub evidence_layer_code: u16,
    pub support_count: u32,
    pub counter_count: u32,
    pub source_weight_bp: u16,
    pub confidence_bp: u16,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
}

pub struct MirrorPropositionRef {
    pub proposition_id: u64,
    pub area_code: u16,
    pub target_ref_key: u64,
    pub content_token: u64,
    pub direction_bp: i16,
    pub proposed_delta_bp: u16,
    pub disposition_code: u16,
    pub conflict_code: u16,
    pub bias_flag_mask: u16,
    pub version: u64,
    pub prior_version: u64,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub updated_at_ns: u64,
    pub source: MirrorSourceRef,
}

pub struct SocialMirrorSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub active_count: u32,
    pub held_count: u32,
    pub rejected_count: u32,
    pub conflict_count: u32,
    pub propositions: Vec<MirrorPropositionRef>,
    pub recent_revisions: Vec<MirrorPropositionRef>,
}
```

字段纪律：

- `relation_key` 沿用 M34 / M36 公式：`(observer_id as u64) << 16 | role.code() as u64`。
- `content_token` 仍是既有 `u64` 工程 token，不承载自然语言文本、向量、embedding、姓名、群体标签或关系传记。
- `GeneralReference` 只允许作为低权重待确认槽位；没有独立事实引用时不得形成身份核心结论。
- 不复制 Goal / Learning / Memory / SelfModel 正文，不调整学习 EMA、记忆强度、目标进度或躯体/内分泌状态。

### 2.2 来源分级与接受门槛

M37 候选必须先在 `OtherModel` 中存在同一 `relation_key` 的有效身份引用；Observer、Environment、零 observer、零关系键、零证据 ID、零父事件 ID 一律拒绝并记 audit fault。

来源分级规则（确定性派生，不引入 LLM 打分）：

- `DirectObserved`：候选证据来自既有 Behavior 层证据链，且能回链到父事件。
- `RelationalHistory`：来自同一关系键的既有支持/反例历史，但本轮没有新的直接行为证据。
- `ContextOnly`：只有情境或关系上下文，缺少可回链行为证据。
- `Unverified`：身份缺失、证据缺失、反例不少于支持证据或置信度不足。

建议冻结默认阈值：

- `MIRROR_MIN_ACCEPT_WEIGHT_BP = 3_000`
- `MIRROR_MIN_ACCEPT_CONFIDENCE_BP = 3_000`
- `MIRROR_MAX_PROPOSITIONS = 16`
- `MIRROR_MAX_RECENT_REVISIONS = 32`
- `MIRROR_MAX_SOURCE_EVIDENCE_REFS = 16`

接受口径：

- 权重和置信度低于门槛、来源为 `ContextOnly` / `Unverified`，或冲突未仲裁时，只能 `Held` / `PartialAccepted` / `Rejected`，不能覆盖既有自我引用。
- 已接受修订也只是社会镜映视图中的候选校准；不直写第一人称事实层、身份核心参数、自传原始留痕或目标/学习/记忆账本。
- 同一来源在不同目标区域可以有不同候选；权重是情境化工程参数，不是永久人格分数、信任分、亲近度或声誉排名。

### 2.3 冲突仲裁

- 冲突键为 `area_code + target_ref_key + direction_bp` 的对立方向；同一目标区域出现对立候选时进入 `ConflictActive`，保留双方来源、证据链和反方引用。
- 低权重候选与高权重既有候选冲突时，低权重候选 `Held` 或 `Rejected`；不得按“声音大、职位高、关系近”覆盖。
- 仲裁结果只能是 `Accepted`、`PartialAccepted`、`Held`、`Rejected`、`Countered` 之一，并记录原因码、来源和回滚点。
- 资源仲裁器只处理注意力与任务冲突；社会评价冲突回到本视图的慢通道仲裁，不写入躯体、资源或安全门控。

### 2.4 偏差审计位

M37 只落确定性审计位，不输出心理诊断或人格结论：

- `SingleCue`：只有一条来源证据时置位。
- `MissingAlternative`：没有反例、替代解释或第二来源时置位。
- `Projection`：保留审计槽位；当前没有自我偏好账本输入，不得由单条行为证据自动触发。
- `Stereotype`：保留审计槽位；当前系统没有群体类别编码，不得把群体统计映射到个体标签。
- `OverMentalization`：候选落到 `GeneralReference` 或 Belief/Desire/Intention/Emotion 类推断槽位但缺少直接行为证据时置位。

偏差纠正优先表现为要求澄清、保留第二来源、延长判断窗口或保持 Held；不训练“更会猜”的推断器。

### 2.5 事实层、修订层与回滚追溯

- **事实层**：GoalLedger、LearningLedger、MemoryHistory、SomaticState、EndocrineState、OtherModel 既有证据账本。
- **修订层**：`SocialMirrorModel` 内的候选命题、接受状态、冲突状态、偏差标志和版本链。
- 每条修订记录 `version`、`prior_version`、原因码、证据 ID、父事件 ID、来源关系键、目标区域、目标引用键、方向和更新时间。
- 新接受同区域修订时，旧版本标为 `Superseded`，原始记录保留，不删除、不静默覆盖。
- Runtime 提供受控回滚入口：回滚到指定历史版本时生成新的 `Superseded` / rollback 修订事件，事实层保持不变。
- 重启后社会候选链不跨进程持久化；连续性版本取 Goal / Learning / Memory / Other 既有证据高水位，活跃候选从空视图重建，缺失证据不补造。本轮不新增 `FileSocialMirrorStore`、他者/自我磁盘 DTO 或新磁盘格式。

### 2.6 决策与注意消费者边界

- Runtime 暴露只读 `social_mirror_snapshot()` 和带审计的 `query_social_mirror(query_key)`。
- `DecisionContext` 可携带一条有界 `SelfMirrorRef`（最新活跃/ Held 摘要），仅供 Observe / RequestConfirmation 或 Information / Consistency 类候选读取。
- 社会镜映不得放宽 ActionGate、WorldBoundary、沙箱二次门、M30 躯体保护、M31 内分泌边界、M33 资源恢复或 M36 关系安全边界。
- 不进入 Goal / Capability / Maintenance / Relationship 收益账本；不触发自主帮助、承诺切换或高风险世界动作。
- 叶子模块（Decision / Attention / Goal / Learning / Motivation / Action / Neural）不得持有可变 `SocialMirrorModel` 或内部写方法。

### 2.7 审计事件与常量（计划）

- 继续使用 `MODULE_SELF = 15` 作为自我侧审计模块；不新增社交外部模块号。
- 新增事件码：
  - `KIND_SELF_MIRROR_UPDATED = 46`
  - `KIND_SELF_MIRROR_QUERIED = 47`
- 更新事件载荷记录修订版本、关系键、目标区域、候选数、冲突数和最后证据链；查询事件只记录查询键、活跃数、Held 数、冲突数，不把快照正文写入审计环。
- 非法输入走既有 `KIND_AUDIT_FAULT` 口径，并累加 `social_mirror_faults` 统计。

## 3. 有界容量、失败语义与明确不做

### 3.1 有界与确定性

- 所有候选、来源引用和最近修订列表带上限；相同脚本、相同初始账本的双 Runtime，重建后的连续性版本、来源引用、处置状态、冲突计数和偏差标志必须一致。
- 权重、置信度、方向和 delta 均截断到有界 bp / i16 范围；不使用浮点平均、自然语言评分或随机偏好。

### 3.2 失败语义

- 非法来源、零证据、零父事件、缺失他者身份：拒绝写入社会视图，记录 audit fault，不阻断世界事件、注意、决策、记忆和学习主链路。
- 证据缺失：对应引用不出现在快照中，不补造历史评价。
- 社会镜映内部故障是派生视图故障，不改变事实账本，也不阻断闭环。
- 存储失败沿用既有 MemoryStorePort / GoalStorePort / LearningStorePort 错误隔离语义；M37 不新增社交存储端口。

### 3.3 明确不做

- 不接 LLM、向量库、embedding、自然语言话语解析、姓名生成、群体标签、关系传记或全文检索；
- 不输出读心结论、必然信念/意图、情绪定性、人格标签、性格评价、信任度、亲近度、好感度、声誉分、自尊或身份核心结论；
- 不把他人评价直写自我事实层、自传留痕、身份核心参数或目标/学习/记忆账本；
- 不做多方评价平均、多数人裁决、权威权重自动覆盖或关系近者不可挑战；
- 不让社会候选绕过 ActionGate、WorldBoundary、沙箱二次门、躯体保护、资源恢复边界或既有反射链路；
- 不新增网络、线程、异步 worker、真实硬件、多写者锁、新磁盘家族、新磁盘格式或外部账号体系；
- 不破坏 M29 反射、M30 躯体保护、M31 内分泌参数闭环、M32 目标—动作—学习对齐、M33 资源恢复、M34 分层记忆、M35 最小自我快照和 M36 他者派生视图。

## 4. 拆分工单

### M37.1 社会镜映现状复核与工单冻结

- 核对路线图 M37、卷九第二篇、`self_model.rs`、`other_model.rs`、`memory.rs`、`decision.rs`、`port_contracts.rs`、`runtime.rs`、`event.rs` 和既有静态隔离测试；
- 冻结来源分级、接受门槛、冲突仲裁、偏差审计位、事实/修订分离、回滚追溯、有界容量和只读消费者边界；
- 验收：本文件入库，路线和常量冻结，未改生产代码。

### M37.2 社会镜映结构与 Runtime 受控入口

- 新增 `social_mirror.rs` 与导出类型；
- Runtime 持有内部 `SocialMirrorModel`，新增内部更新、重建和只读查询入口；
- 从既有 OtherModel 关系引用派生来源分级、权重和置信度；
- 决策上下文携带有界自我镜映只读引用，在信息/一致性类候选中保持保守读取；
- 新增自我镜映更新/查询审计事件码和 fault 统计；
- 保持 Runtime 为唯一社会镜映状态写者。

### M37.3 冲突仲裁、偏差审计、回滚与重放契约测试

至少覆盖：

1. 有效 Other 来源候选记录关系键、证据链、来源分级、权重、置信度和审计事件；
2. 低权重、低置信度或 Unverified 来源不能覆盖既有自我引用，只能 Held / Rejected；
3. 同区域对立候选进入冲突状态，保留双方来源和反方引用，不静默取平均或取最强声音；
4. SingleCue / MissingAlternative / OverMentalization 偏差审计位按确定性规则置位；Projection / Stereotype 槽位保留但不被单条行为证据触发；
5. 已接受修订生成版本链和父事件回链；旧版本 Superseded 后仍可追溯；受控回滚不改写事实层；
6. 重启后活跃候选从空视图重建，连续性版本来自既有事实账本高水位，缺失证据不补造；
7. 只读社会查询不改变 Goal / Learning / Memory / Self / Other 事实账本；
8. 双 Runtime 相同脚本重放，社会镜映快照版本、计数、处置状态和偏差标志一致；
9. Observer / Environment / 零 observer / 零关系键 / 零证据 / 零父事件被拒绝并记 fault；
10. 叶子模块静态不能引用社会镜映写入口；社会镜映模块不生成信任、亲近、人格、情绪、声誉或自我意识标签词；
11. 社会镜映权重不进入 MitigateThreat / AdvanceGoal / Maintain 等安全、目标或维护收益账本，也不放宽行动门控和躯体保护。

### M37.4 文档回写、验证与 Git 收口

- 回写 M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单；
- 跑完整验证：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 推送远端并确认 GitHub Actions success；
- 沉淀 M37 handoff，明确最终 HEAD、CI、测试数、证据路径和 M38 开工指针。

## 5. 验收断言对照

1. **评价来源可分级、可追溯**：每条候选带关系键、来源分级、证据 ID、父事件、权重、置信度和时间；来源缺失或非法时拒绝并审计。
2. **低权重/冲突证据不能直接覆盖自我模型**：未达门槛或冲突未仲裁的候选只能 Held / PartialAccepted / Rejected；事实层和既有自我引用不被直写。
3. **投射、刻板印象、过度心智化有审计位**：偏差标志按确定性证据条件置位；保留槽位不被自动触发，不形成群体标签或心理诊断。
4. **自我修订可回滚或追溯，事实层不变**：版本、来源、父事件、处置状态和旧版本可审计；回滚只回退修订视图，不改 Goal / Learning / Memory 事实账本。

## 6. M37.1 冻结证据

- 本阶段只新增本工单，未改生产代码。
- 基线 HEAD：`55e6b656824aab173ae9b2c59f1f10f6139060a0`。
- 本地验证命令均通过：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 测试基线：362 passed / 0 failed / 0 ignored；本阶段未新增测试。
- 冻结提交：`8004707c966cf5a5485cd12d293009db135ed0fa`（`M37: freeze social mirror work order`）。
- 冻结提交 CI：GitHub Actions run `47230888152` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47230888152>。
- 证据补记提交：`52ca0b69d48c3fbe76f864b7adf56c459cd48aba`（`M37: record freeze CI evidence`），CI run `47231055382` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47231055382>。
- 最终证据提交：`13be53ba65216a7d87c97569f35e36f9338f7c17`（`M37: record final freeze CI evidence`），CI run `47231203268` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47231203268>。
- 证据日志位于交付目录：
  - `m37.1-fmt.log`
  - `m37.1-check.log`
  - `m37.1-full-test.log`
  - `m37.1-build.log`
  - `m37.1-head-pre.txt`
  - `m37.1-head.txt`
  - `m37.1-ci-list.json`
  - `m37.1-ci-run.json`
  - `m37.1-ci-success.log`
  - `m37.1-ci-list-final.json`
  - `m37.1-ci-success-final.log`
  - `m37.1-head-final.txt`

## 7. 已冻结决策与利弊

### 7.1 新增独立 `social_mirror.rs`，而不是把候选直接塞进 `self_model.rs`

- 利：M35 事实引用与 M37 社会候选修订边界清楚，降低自我快照被评价事实污染的风险；回滚和冲突状态可以独立收口。
- 弊：Runtime 组合根多一个内部视图；若后续证明自我事实引用和社会修订必须同构重建，需要再做一次引用对齐。

### 7.2 M37 不新增社会镜映持久化文件

- 利：避免另造一套与 Goal / Learning / Memory 冲突的自我修订账；不增加新磁盘格式、单写者和撕裂尾恢复口径。
- 弊：社会候选链、Held 状态和回滚版本不跨进程保留；重启只能从既有事实证据重建空候选视图。跨进程社会修订链留后续持久化里程碑评估。

### 7.3 决策侧只做保守只读引用，不把社会候选转成行动收益

- 利：守住“评价不能降低安全门、躯体保护或资源边界”的工程边界；M37 先把证据链、冲突和追溯做扎实。
- 弊：社会镜映对注意和决策的影响面较窄；只有证据链、来源分级和冲突审计稳定后，后续阶段才能扩大合规消费者。

## 8. 仍未落地的开放点

- `Discourse` 话语证据层和语言协议证据仍未落地；M37 候选只接受既有编码 token 和可回链证据，不解析自然语言评价。
- 外部 `SelfSocialPort` 仍是占位；M37 不把 Runtime 内部视图当作外部社交适配器。
- Projection / Stereotype 目前只有保留槽位；缺少自我偏好账本、群体类别编码和替代解释账本，不能做主动偏差检测。
- 社会镜映候选是否需要跨进程持久化、以何种事实/修订分层写入既有记忆账本，留 M38 集成场景或后续持久化里程碑复核。

## 9. M37.2 实施证据：结构与 Runtime 入口

- 新增 `crates/fasti-core/src/social_mirror.rs`，落地来源分级、目标区域、处置状态、冲突状态、偏差 bit mask、只读快照和 Runtime 内部 `SocialMirrorModel`。
- Runtime 新增 `social_mirror_snapshot()`、`query_social_mirror()`、`record_social_mirror()` 和 `restore_memory()` 后的空视图重建；非法 observer、area、target、content、direction、evidence 或 parent 统一走 `record_social_mirror_fault()`。
- `event.rs` 新增 `KIND_SELF_MIRROR_UPDATED=46`、`KIND_SELF_MIRROR_QUERIED=47`，继续复用 `MODULE_SELF=15`；`decision.rs` 增加只读 `self_mirror` 字段。
- 保守收口：后续实现将 DecisionContext 收窄为只携带 Accepted / PartialAccepted 活跃候选，Held / Rejected / Countered 不进入决策上下文；DecisionEngine 不读取该字段调整价值或门控。
- M37.2 后全量 371 passed / 0 failed / 0 ignored；提交 `dec7efa68deb9cc248662b0dbafd57658d8ed798`（`M37: add social mirror runtime entry`），GitHub Actions run `47240500153` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47240500153>。

## 10. M37.3 实施证据：冲突、原因码、回滚与重放

- 新增 `MirrorReasonCode`，覆盖 DirectCandidate、ContextOnlySource、GeneralReference、LowWeight、LowConfidence、BiasAudit、ActiveConflict、CounteredSource、Rollback；命题保留 `base_disposition_code` 与本次 `reason_code`。
- `MirrorSourceRef` 增加有界 `source_evidence_ids`，最多 16 条并保证关系最后证据不丢失；含 Vec 的引用类型改为 Clone，不再 derive Copy。
- 同 key 同方向修订将旧当前命题置 Superseded 并入 recent；对立方向将旧命题标 Countered 且 conflict=Active，新普通候选 Held、Countered source 候选仍 Rejected；双方来源和证据链均保留。
- Runtime 新增 `rollback_social_mirror(target_proposition_id, evidence_id, parent_event_id)`：找不到目标、目标已是当前、零 ID 等请求记 fault；有效回滚生成新 proposition/revision，恢复目标基础处置，reason=Rollback、conflict=Resolved，不原地删改历史。
- 模块单元测试扩展到 5 个，M37 集成测试扩展到 13 个；`contract_tests.rs` 扩展叶子写者隔离和心理标签词静态扫描。
- M37.3 本地完整验证通过：fmt、check、381 项全量测试和 all-targets build 均通过，check/build 无 warning；代码提交 `fefcf07dc6d6b8b5f08313ff0daed546578ef617`（`M37: add mirror conflict rollback contracts`），GitHub Actions run `47242042123` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47242042123>。

## 11. M37.4 收口证据

- 文档回写范围：M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单。
- 最终测试口径以 M37.3 代码基线为准，并在文档提交后复验：381 passed / 0 failed / 0 ignored，其中 192 fasti-core unit、174 fasti-core integration、6 autonomy、9 maintenance；doc tests 0；`cargo check` 与 `cargo build --workspace --all-targets` 无 warning。
- 最终代码边界：无新磁盘 DTO/文件家族、无网络、无线程、无异步 worker、无外部账号、无自然语言解析；社会候选链进程内有效、重启清空，事实 continuity 从 Self/Other 高水位恢复。
- 文档收口提交：`05fe2c3fe5e484bd2ff7b88fbc212ab7994b3ec7`（`M37: write back social mirror closure docs`），GitHub Actions run `47243687434` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47243687434>。
- M37 总交接件：`/home/user/Doubao/chats/38453980062622722/M37-HANDOFF-2026-12-04.md`，沉淀完整提交链、CI、测试、日志、工程边界、M38 集成场景指针和开放点。
- M38 开工边界：只把自我、他者和社会镜映只读引用串入确定性多会话集成场景；不得让社会候选改写事实账本、调整决策收益或放宽任何安全门，也不得提前宣称长期身份观察项完成。
