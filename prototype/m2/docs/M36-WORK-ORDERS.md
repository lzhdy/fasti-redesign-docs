# M36 工单：他者模型与关系历史

- 冻结时间：2026-12-04
- 开工基线：`1841a320f7bf61b58b1ba43a4842229066c96f35`
- 主线位置：M35「最小自我模型」完成后，进入阶段 C 的他者侧确定性假设与关系历史引用
- 主要落点（计划）：`other_model.rs`、`port_contracts.rs`、`event.rs`、`lib.rs`、`runtime.rs`、`decision.rs` 只读上下文、M36 集成测试、运维与阶段文档
- 对应正本：`docs/architecture-design-spec.md:136`、`docs/architecture/类人心智架构-第9卷-他者心智与社会镜映-2026-12-02.md:77-138`

## 1. 现状重读结论（已核实）

### 1.1 M35 收口状态

【实读】交付目录 M35 handoff 记录：M35 已完整收口；最终 HEAD 为 `1841a320f7bf61b58b1ba43a4842229066c96f35`，最终 GitHub Actions run `47192907711` success；本地全量测试 345 passed / 0 failed / 0 ignored。

【实读】本轮 M36.1 基线复核：仓库在 `main` 上干净，HEAD 仍为 `1841a320f7bf61b58b1ba43a4842229066c96f35`；重新执行 fmt / check / test / build 均通过，测试基线仍为 **345 passed / 0 failed / 0 ignored**。

### 1.2 他者侧仍是端口占位

【实读】`port_contracts.rs:341-374` 当前 `SelfSocialPort` 只有：

- `SelfSocialQuery { subject: u16, query: u64 }`；
- `SelfSocialSnapshot { available: bool }`；
- `update(...)` 空成功；
- `query(...)` 返回 `available=false`；
- `InMemorySelfSocialPort` 不持有他者身份、证据、假设或关系权重。

【实读】端口契约表 `port_contracts.rs:157-167` 仍把 `SelfSocialPort` 标为 `Placeholder`，备注明确“自我模型留 M35，他者/关系留 M36”。组件注册表中“他者模型”为 ❌：`docs/component-registry.md:97`。

### 1.3 已有可复用的边界与关系事实账本

【实读】世界边界已有 Other 信封：`WorldInputRequest::other(observer_id, threat, content, correlation_id)`，`WorldObserverRole::Other = 2`；`validate_input` 拒绝零 observer_id、非有限 threat 和越界 threat：`world_boundary.rs:12-33`、`:55-63`、`:258-267`。

【实读】信封编码/解码保留 observer_id、role、correlation_id：`encode_world_payload` 把 role 放低 16 位、observer_id 放高 16 位；`decode_world_envelope` 校验协议版本、role 和 observer_id：`world_boundary.rs:302-330`。

【实读】M34 已有 `MemoryKind::Relational = 3` 和 `relation_key`：`memory.rs:6-11`、`:29-38`。Runtime 只在 `observer_role == Other` 且关系键非零时写 Relational 记忆：`runtime.rs:2507-2517`；关系召回入口为 `recall_relation_memory(relation_key, since_ns, limit)`：`runtime.rs:976-991`。

【实读】既有 M34 测试使用的关系键公式为：

```text
relation_key = (observer_id as u64) << 16 | role.code() as u64
```

见 `tests/m34_memory_tests.rs:112-117`。M36 必须沿用同一公式，不能另造第二套身份键。

### 1.4 决策已有关系账本槽位，但当前不消费他者证据

【实读】`ValueLedgers` 已有 `relationship_bp` 与 `LedgerKind::Relationship = 4`，仲裁顺序也包含 Relationship：`decision.rs:29-39`、`:71-81`、`:180-227`。

【实读】当前候选生成时 Relationship 槽位基本为零；`DecisionContext` 只有 `now_ns`、`state`、`active_goal`、`committed_goal_id`、`next_review_ns`、`memory_evidence`、`abandon_recommended`、`learning`，没有他者身份、证据或关系引用：`decision.rs:483-493`、`runtime.rs:1895-1969`。

### 1.5 自我模型与他者模型的边界

【实读】M35 的 `SelfModel` 是内部 `pub(crate)`，外部只能拿只读 `SelfModelSnapshot`；Runtime 是唯一自我写入口：`self_model.rs:77-108`、`runtime.rs:406-425`、`:1772-1819`。

M36 只补他者侧引用视图，不把他者假设回写自我模型；他人评价进入自我校准、来源分级、冲突仲裁和回滚留 M37。

## 2. 冻结路线：把“猜别人”收窄成可审计假设和有界关系引用

【大白话】M36 不做读心器，不给别人贴人格标签，也不算信任分或亲近度。先做三件确定性的事：

1. 把 WorldBoundary 校验过的 Other 信封按稳定关系键归到一个他者身份引用；
2. 把行为证据、反例、时间和有界置信度记成可回链的假设账本；
3. 只把有界关系权重作为决策候选的只读输入，让 Observe / RequestConfirmation 这类澄清候选可以参考关系证据，但不能绕过行动门控、躯体保护或世界边界。

### 2.1 新增模块与核心类型（计划）

新增 `crates/fasti-core/src/other_model.rs`，并在 `lib.rs` 导出只读快照所需类型。

建议冻结枚举：

```rust
#[repr(u16)]
pub enum OtherEvidenceLayer {
    Behavior = 0,
    Discourse = 1,
    History = 2,
    Context = 3,
}

#[repr(u16)]
pub enum OtherHypothesisKind {
    Observation = 0,
    Belief = 1,
    Desire = 2,
    Intention = 3,
    Emotion = 4,
}

#[repr(u16)]
pub enum OtherHypothesisStatus {
    Active = 0,
    Countered = 1,
    Stale = 2,
    Superseded = 3,
}
```

建议冻结引用结构：

```rust
pub struct OtherIdentityRef {
    pub relation_key: u64,
    pub observer_id: u16,
    pub role_code: u16,
    pub first_seen_ns: u64,
    pub last_seen_ns: u64,
    pub evidence_count: u32,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
}

pub struct OtherEvidenceRef {
    pub relation_key: u64,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
    pub layer_code: u16,
    pub content_token: u64,
    pub threat_bp: u16,
}

pub struct OtherHypothesisRef {
    pub relation_key: u64,
    pub hypothesis_code: u16,
    pub status_code: u16,
    pub support_count: u32,
    pub counter_count: u32,
    pub confidence_bp: u16,
    pub support_evidence_id: u64,
    pub counter_evidence_id: u64,
    pub version: u64,
    pub updated_at_ns: u64,
}

pub struct OtherRelationshipRef {
    pub relation_key: u64,
    pub relation_weight_bp: u16,
    pub confidence_bp: u16,
    pub evidence_count: u32,
    pub counter_count: u32,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
}

pub struct OtherModelSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub identities: Vec<OtherIdentityRef>,
    pub hypotheses: Vec<OtherHypothesisRef>,
    pub recent_evidence: Vec<OtherEvidenceRef>,
}
```

字段纪律：

- 所有身份标识都来自既有信封或关系键，不生成自然语言姓名、昵称、传记正文或群体标签。
- `hypothesis_code` 只是编码槽位；Belief/Desire/Intention/Emotion 必须被标注为假设，不得写成“对方必然如此”的事实。
- `content_token` 仍为既有 `u64` 工程 token，不承载自然语言文本、向量或 embedding。
- 他者模型不复制 Relational 记忆正文，不调整记忆强度，也不改写 MemoryRecord、Goal 或 LearningEntry。

### 2.2 关系键与身份归并

- 只接受 `WorldObserverRole::Other`；`Environment` 和 `Observer` 不进入他者关系账本。
- 关系键沿用 M34 公式：`(observer_id as u64) << 16 | role.code() as u64`。
- 同一 `relation_key` 只对应一条身份引用；重复证据更新同一条身份，不新增重复身份。
- `relation_key == 0`、`observer_id == 0` 或 role 非法时，不写入他者账本；按既有 fault 审计口径记录，不 panic、不阻断主闭环。
- 身份引用不保存外部账号、会话地址或可连接标识；当前版本只保存内部 `u16` 信封标识和派生 `u64` 键。

### 2.3 证据、假设与关系权重更新

#### 行为证据

Runtime 在处理已通过 WorldBoundary 校验的 Other 世界事件后：

1. 派生 relation_key、时间、content_token、threat_bp 和事件证据 ID；
2. 归并到对应身份；
3. 追加一条 `Behavior` 层证据引用；
4. 更新身份的 `first_seen_ns` / `last_seen_ns`、证据计数和最后证据链；
5. 接受有效修订后递增他者模型版本并推送审计事件。

#### 假设更新

- `Observation` 假设可以由重复行为证据更新：支持计数、置信度和最后证据引用按确定性规则更新。
- Belief/Desire/Intention/Emotion 四类假设槽位保留给后续显式编码事件或动作结果；M36 不从单条世界内容自然语言推断对方内心状态。
- 一条反例证据必须进入 `counter_count` / `counter_evidence_id`，可把对应假设置为 `Countered` 或降低置信度；反例不得删除原始证据，也不得静默覆盖旧版本。
- 低证据、高后果场景不自动调高关系权重；需要澄清时只允许走既有 ClarificationRequest / Observe 候选。

#### 关系权重

`relation_weight_bp` 是有界工程参数，不是信任值、亲近度、好感度、声誉分或人格评价：

- 范围 0..=10_000；
- 只从支持证据、反例证据、证据计数和时间衰减派生；
- 可进入 `LedgerKind::Relationship`，但只服务于 Observe / RequestConfirmation 等澄清或信息类候选；
- 不得自动放宽 MitigateThreat、ActionGate、WorldBoundary、沙箱二次门或 M30 躯体保护；
- 不得把关系权重写成“对方友善/敌意/可靠/不可靠”等全局标签。

### 2.4 衰减、遗忘与反例入口

【决策利弊】

- 方案 A：为他者假设新增独立持久化文件和版本链。好处是可以跨进程保留每次假设修订；代价是新增磁盘 DTO、单写者和撕裂尾恢复口径，也容易把推断事实化。
- 方案 B：M36 先从既有 Relational 记忆重建身份与证据引用，他者权重/置信度作为派生视图按时间确定性衰减。好处是不新增磁盘家族，事实层与推断层边界清楚；代价是进程内临时假设、未落地反例和内存修订窗口不跨进程保留。

**M36 冻结采用方案 B。** 不新增 `FileOtherStore`，不新增他者磁盘格式。

冻结规则：

- 长期未互动的身份按确定性时间步降低置信度和关系权重；状态可置为 `Stale`，但不删除已持久化的 Relational 证据。
- 热记忆容量淘汰后，重建时找不到的证据不出现在快照中；不得补造“曾经存在”的记录。
- 反例入口必须可审计：支持证据 ID、反例证据 ID、父事件 ID、时间和状态变化都要能回链。
- 完整离线汇编、申诉回滚、版本链和自我侧校准留 M37 及后续维护里程碑。

### 2.5 重启恢复与编号续接

恢复顺序沿用既有路径：

1. `restore_goals`；
2. `restore_learning`；
3. `restore_memory`；
4. Runtime 调用内部 `rebuild_other_model()`。

重建规则：

- 从已恢复的 Relational 记忆按 `relation_key` 归并身份；
- 身份稳定编号直接使用派生 `relation_key`，不另发可能重复的自增身份号；
- 假设版本和连续性高水位取可用证据 ID、父事件 ID、记忆记录 ID 的最大值；空账本为 0；
- 重建后不保留进程内临时“当前互动中”状态；没有新证据时，关系权重和置信度只按恢复证据与当前时间派生；
- 恢复失败的记忆侧保持空引用，不猜测历史关系。

### 2.6 只读消费者边界

- Runtime 暴露 `other_model_snapshot()` 只读克隆查询；另提供带审计的 `query_other_model(query_key)`。
- Runtime 是唯一他者状态写入口；Decision / Attention / Goal / Learning / Motivation / Action / Neural 等叶子模块不得持有可变 `&mut OtherModel` 或内部写方法。
- `DecisionContext` 可携带一条有界 `OtherRelationshipRef` 或必要只读引用；决策只能读取，不能直改他者账本。
- 静态隔离测试需扩展：叶子模块不能引用 `OtherModel` 写入口、不能引用他者存储实现。
- M36 不把他者假设写回 `SelfModel`；社会镜映、评价来源分级和自我校准留 M37。

### 2.7 审计事件与常量（计划）

- 新增模块常量 `MODULE_OTHER = 16`。
- 新增事件码：
  - `KIND_OTHER_MODEL_UPDATED = 44`
  - `KIND_OTHER_MODEL_QUERIED = 45`
- 更新事件载荷记录版本、关系键、假设/证据计数、最后证据 ID；查询事件只记录查询键、身份数、假设数和证据引用数，不把快照正文写入审计环。
- 非法零证据、零父事件、零关系键或非法 role 走既有 `KIND_AUDIT_FAULT` 口径并累加 `other_model_faults` 统计。

## 3. 有界容量、失败语义与明确不做

### 3.1 有界与确定性

建议冻结默认容量：

- `MAX_OTHER_IDENTITIES = 16`；
- `MAX_HYPOTHESES_PER_OTHER = 8`；
- `MAX_EVIDENCE_REFS_PER_OTHER = 16`；
- `MAX_RECENT_EVIDENCE_REFS = 32`；
- `OTHER_STALE_AFTER_NS = 100_000`；
- `OTHER_DECAY_STEP_BP = 500`。

所有列表查询带 limit；相同脚本、相同初始账本的双 Runtime，重建后的身份键、证据引用、假设状态和关系权重必须一致。

### 3.2 失败语义

- 非法信封/零关系键：拒绝写入他者账本，记录 audit fault，不影响世界事件、注意力、决策和记忆主链路。
- 证据缺失：对应引用不出现在快照中，不补造记忆。
- 他者模型内部故障不阻断闭环；它是派生视图，不是主闭环写者。
- 存储失败沿用既有 MemoryStorePort 错误隔离语义；M36 不新增其他存储端口。

### 3.3 明确不做

- 不接 LLM、向量库、embedding、自然语言话语解析、姓名生成、关系传记或全文检索；
- 不输出读心结论、必然信念、必然意图、情绪定性、人格标签、性格评价、信任度、亲近度、好感度或声誉排名；
- 不做群体统计到个体标签的映射，不保留偏见分数；
- 不让他者权重绕过 ActionGate、WorldBoundary、沙箱二次门、躯体保护或资源恢复边界；
- 不把他者评价直写自我模型、身份核心参数或自传留痕；
- 不新增网络、线程、异步 worker、真实硬件、多写者锁、新磁盘家族、新磁盘格式或外部账号体系；
- 不破坏 M29 反射、M30 躯体保护、M31 内分泌参数闭环、M32 目标—动作—学习对齐、M33 资源恢复、M34 分层记忆和 M35 最小自我快照。

## 4. 拆分工单

### M36.1 他者模型现状复核与工单设计

- 核对 `port_contracts.rs`、`world_boundary.rs`、`memory.rs`、`ports.rs`、`runtime.rs`、`decision.rs`、`self_model.rs` 和既有静态隔离测试；
- 冻结身份键、证据层、假设槽位、反例/衰减/恢复规则、有界容量、决策只读引用边界和审计事件；
- 验收：本文件入库，路线和常量冻结，未改生产代码。

### M36.2 他者模型结构与 Runtime 接线

- 新增 `other_model.rs` 与导出类型；
- Runtime 持有内部 `OtherModel`，新增内部更新、重建和只读查询入口；
- 处理 Other 世界事件时归并身份、追加行为证据并刷新关系引用；
- 决策上下文携带有界他者关系引用，在澄清/信息类候选的 Relationship 账本中使用有界权重；
- 新增他者更新/查询审计事件码、模块常量和 fault 统计；
- 保持 Runtime 为唯一他者状态写者。

### M36.3 持久恢复、只读边界与重放契约测试

至少覆盖：

1. 重复 Other 行为证据更新同一身份的支持计数、置信度、版本和审计事件；
2. 同一 `relation_key` 不产生重复身份；
3. 反例证据进入 counter 计数/反例证据 ID，降低支持或置信度，不删除原始记忆；
4. 长期未互动按确定性规则进入 Stale/衰减状态；
5. 关系权重只进入澄清/信息类候选的 Relationship 槽位，不能放宽威胁处置或行动门控；
6. 文件记忆重启后 Relational 历史可恢复，他者身份和引用按关系键重建，ID 续接不重复；
7. 只读他者查询不改变原始记忆、目标或学习条目；
8. Decision/Attention/Goal/Learning/Motivation/Action/Neural 等叶子模块静态引用禁区不能直写他者模型；
9. Observer/Environment 信封不创建他者关系或关系权重；
10. 双 Runtime 相同脚本重放，他者快照身份键、计数、置信度和引用一致；
11. 零 observer、零关系键、非法 role 被拒绝并记 fault，不 panic；
12. 他者模型不写回自我模型，也不生成人格/情绪/信任标签。

### M36.4 文档回写、验证与 Git 收口

- 回写 M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单；
- 跑完整验证：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 推送远端并确认 GitHub Actions success；
- 沉淀 M36 handoff，明确最终 HEAD、CI、测试数、证据路径和 M37 开工指针。

## 5. 验收断言对照

1. **重复行为证据更新他者假设和置信度**：支持证据、计数、置信度、版本和最后证据引用可审计；同一关系键不重复建账。
2. **关系权重能改变候选估值，但不是全局人格标签**：Relationship 账本只接受有界工程权重，候选类型受限；快照和事件中不出现信任、亲近、敌意、性格等结论性标签。
3. **他者模型有衰减、遗忘和反例入口**：Stale/衰减可确定性触发；反例有独立证据引用；热记忆淘汰后的缺失证据不会被补造。
4. **重启后关系历史恢复，ID 续接不重复**：从已恢复 Relational 记忆按稳定关系键重建；不另发重复身份号；缺失账本保持空引用。

## 6. M36.1 冻结证据

- 本阶段只新增本工单，未改生产代码。
- 基线 HEAD：`1841a320f7bf61b58b1ba43a4842229066c96f35`。
- 本地验证命令均通过：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 测试基线：345 passed / 0 failed / 0 ignored；本阶段未新增测试。
- 冻结提交：`80748f4bed2917e22cb991d764df46113d777062`（`M36: freeze other model work order`）。
- 冻结提交 CI：GitHub Actions run `47200091789` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47200091789>。
- 证据日志位于交付目录：
  - `m36.1-baseline-fmt.log`
  - `m36.1-baseline-check.log`
  - `m36.1-baseline-full-test.log`
  - `m36.1-baseline-build.log`
  - `m36.1-ci-list.json`
  - `m36.1-ci-run.json`
  - `m36.1-ci-success.log`
  - `m36.1-head.txt`

## 7. 已收口决策与后续开放点

### 7.1 M36 已拍板口径

- `DecisionContext` 采用完整有界 `OtherRelationshipRef`；当前未收敛为更窄裸数值引用。理由：候选生成只需要关系键、权重、置信度、证据/反例计数和最后证据链，复制面仍有界；若后续基准证明上下文复制成为热点，再单独做窄引用收敛。
- Belief/Desire/Intention/Emotion 在 M36 保留枚举槽位，不从单条 world content 推断内心事实；显式编码事件留后续动作结果/语言协议阶段复核。
- 时间衰减步长 `OTHER_DECAY_STEP_BP=500` 与陈旧阈值 `OTHER_STALE_AFTER_NS=100_000` 保持确定性、有界、可重放；后续如微调必须沿用逻辑时钟刻度。
  - **M44.2 口径指针（不改本条历史结论）**：衰减节奏已由「每次 `advance` 调用减一步」改为「按完整陈旧周期计次」，新增 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s，拍板值）与 per-identity `decay_periods_applied` 幂等计数；`OTHER_DECAY_STEP_BP = 500` 与 `OTHER_STALE_AFTER_NS = 100_000` 未变，同一段时长不重复扣减，不足一个完整周期只置 `Stale`、不动数值，衰减不跨会话。见 `M44-WORK-ORDERS.md` §10.1、`M44-CLOSURE-2026-12-05.md`、总纲 `SPEC-REL-01` 与运维手册 §17.1。

### 7.2 仍未落地的开放点

- `record_other_counter` 是 Runtime 内部受控入口；live 动作结果如何编码“反例”仍需在后续动作结果链路复核，不能从单条 world content 自然语言推断。
- 反例证据与反例计数属于进程内派生视图，未写入 Relational 持久记忆；重启重建只能从既有 Relational 支持证据恢复，不新增他者磁盘 DTO/文件家族。
- 社会镜映、评价来源分级、冲突仲裁、自我校准权重和外部 `SelfSocialPort` 适配器留 M37 及后续阶段。

## 8. M36.2–M36.4 收口证据

### 8.1 M36.2 结构与 Runtime 接线

- 代码提交：`b92aaaa982eec2386b6e3f9a817a99c362f503fc`（`M36: wire other model references`）。
- CI run：`47211569168` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47211569168>。
- 本地基线：351 passed / 0 failed / 0 ignored。
- 落地内容：`other_model.rs` 身份/证据/假设/关系引用结构；Runtime 内部 `OtherModel` 写持有、快照/查询入口、Other 世界事件归并；`DecisionContext.other_relationship`；关系权重只进入 `Observe` / `RequestConfirmation`；模块码 `MODULE_OTHER=16` 与事件码 `KIND_OTHER_MODEL_UPDATED=44`、`KIND_OTHER_MODEL_QUERIED=45`。

### 8.2 M36.3 持久恢复、只读边界与重放契约

- 代码提交：`37a5fbea1a69c4af017a462832374f3a8555840e`（`M36: add other model recovery and replay contracts`）。
- CI run：`47221891028` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47221891028>。
- 本地全量验证：362 passed / 0 failed / 0 ignored；`other_model.rs` 6 个单元测试，M36 集成测试 10 项。
- 落地内容：输入校验 helper；支持/反例计数、置信度与关系权重确定性派生；`Countered`/`Stale` 状态与衰减保护；Relational 重建返回无效记录数；Runtime 对无效重建记录记 fault；只读查询不改 Goal/Learning/Memory/Self/Other 事实账本；双 Runtime 重放一致；叶子模块静态写者隔离；Observer/Environment 排除；他者模块不回写自我模型且不含 trust/personality/affinity 等标签词。
- CI 备注：run `47221891028` 首次作业曾在 autonomy 基准 `tick_benchmarks_remain_within_l2_l3_budgets` 因 regulation tick p99 超过 100ms 失败；未改生产代码，重跑作业后 success。首跑失败日志与重跑成功日志均保存在交付目录。

### 8.3 M36.4 文档回写与收口

- 回写范围：M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单。
- 主文档提交：`b7e0e391fc093fb548d7cfe7b0c606ca3248345b`（`M36: write other model closure docs`）。
- 主文档 CI run：`47223022284` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47223022284>。
- 本地全量验证：362 passed / 0 failed / 0 ignored；CI 作业 `144669966373` fmt 与 workspace test 通过。
- 记录本工单收口证据的后续提交、最终 HEAD 与 M36 总交接件路径以本轮收口时生成的 `M36-HANDOFF-2026-12-04.md` 为准。
