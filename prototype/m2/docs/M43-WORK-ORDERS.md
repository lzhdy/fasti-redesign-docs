# M43 工单：身份与价值所有权

- 冻结时间：2026-12-04
- 开工 HEAD：`5f091b1064fccc1e05c3deee8fe027fc0d612c4f`
- 主线位置：M42c 成长注册表持久重放收口后，进入卷 12 的内化、价值所有权、身份版本链与换模型重检
- 主要范围：纯数值身份/价值认领台账、外部来源与解释版本信封、冲突与异议、承诺与复审、自传版本链、换模型重检、同一 `memory.fasti` 事件溯源重放、受限只读决策投影
- 范围纪律：本里程碑只交付可引用、可审计、可重放、可回滚的工程身份治理契约；不把价值 token、叙事版本、认领状态或重放一致性包装成灵魂、人格权、主观体验、真实自我、自由意志、生物机制或门槛 8 证据

## 1. 大白话目标

M42c 解决的是“能力矫正记录重启后还能不能查、能不能重算”。M43 要解决更敏感的问题：**外面来的期待、脚本和规范，什么时候仍然只是别人的话，什么时候经过证据、理解信封、反方意见、适用边界和复审后，才可以被系统认领为自己的稳定价值；认领后又怎么修订、保留异议、退出和回滚。**

本里程碑不做一个会讲故事的“人格核心”，也不允许语言模型一句话改写身份。它先把身份变化做成一套带版本的工程账本：

1. 外部文本永远是数据，不是命令；没有来源、父事件、证据和处置状态，不能进入身份层。
2. “别人期待”“候选解释”“我暂时接受”“我稳定认领”“我已退出”必须分状态记账，不能混成一个结论。
3. 稳定认领必须带理解回执、理由 code、适用边界、反方/替代解释、复审条件和回滚点。
4. 冲突和异议不是故障；安全门可以限制行动，但不能把异议伪造成消失或同意。
5. 自传不是自然语言作文，而是一组纯数值、有父版本、有证据引用的身份版本包。
6. 换模型后历史不能被清空；关键价值必须重检，变化要保留原因、旧版本和回滚点。
7. 价值即使稳定认领，也只能在后续受控工单中以有上限的只读提示影响决策，不能直接创建目标、绕过安全门或改写 Goal/Learning DTO。

一句话：**M43 先让“这个想法从哪来、我是否认领、为什么认领、反对意见是什么、以后怎么改、错了怎么退”全程可查，而不是宣称系统已经有自我或灵魂。**

## 2. 现状实读（M43.1）

### 2.1 正本要求

1. 卷 12 第 19 节定义七类对象：文化材料、来源记录、解释版本、价值认领、冲突、承诺、复审；对象必须落在既有组件上，不新增“文化人格中枢”。
2. 卷 12 要求每个对象有状态、版本、有效期、退出条件与回滚点；新文化材料不能无痕覆盖旧身份版本。
3. 卷 12 要求区分外来期待、候选价值、暂时接受、稳定认领和已退出；未理解、未认领不得直写身份。
4. 卷 12 要求认领携带理解摘要、理由、适用边界、反方意见与复审条件；只有稳定认领价值才能进入长期目标权重与身份相关叙事。
5. 卷 12 要求内部冲突至少可输出接受新解释、修订脚本、限定适用范围、保留多元或退出；禁止压抑个人经验来维持一致。
6. 卷 12 要求重要文化命题保留反方视角或替代解释；安全限制行动时也必须保留异议，不能伪造“没有异议”。
7. 卷 12 要求换模型后保留文化来源、价值认领、异议记录、叙事版本与退出历史，并在迁移后重检关键认领。
8. 卷 12 第 24 节十二问只证明个体化在工程上可治理；验收必须隔离复演，并保留模型版本、协议版本、文化来源版本和身份回滚点，不证明灵魂、人格权或主观体验。
9. 卷 3 第 23 节把价值观定义为长期目标权重表，要求初始中性、经经验缓慢更新、保留支持/反对证据和来源可靠度，不硬编码文化立场。
10. 卷 3 第 24 节明确不设“说服按钮”：外部语言只能作为待评估证据，不能成为信念、权重或态度的直接写入命令。
11. 总纲 `SPEC-L6-04` 锁定 L6 只有提议权，没有授权权；语言请求、模型置信度和流畅表述都不构成执行授权。
12. 总纲 `SPEC-L6-05` 锁定候选层与稳定层分账；没有来源、版本、证据、父事件、有效期、处置状态和回滚路径的内容不得 promotion。
13. 总纲 `SPEC-L6-06` 锁定候选晋升率、反例采纳率、回滚和重放一致性只是卫生指标，不证明人格、自我意识、个体形成或门槛 8。

### 2.2 当前代码证据

| 事实 | 代码证据 | M43 含义 |
| --- | --- | --- |
| `fasti-core` 仍无第三方依赖 | `crates/fasti-core/Cargo.toml:8` | 身份台账继续只用 std 和现有 crate 内类型 |
| M41 语言域只有 State/Intent/Plan/Tool/Memory/SelfLanguage 六类 | `language_control.rs:21-28` | 可接收自我语言候选，但没有身份直写域 |
| 语言授权最高是有界候选/确认，不持稳定写句柄 | `language_control.rs:104-128` | 外部文本只能产出候选和 numeric receipt |
| M42a 先验只有 Fact/Skill/LanguageStyle/SocialNorm/DefenseStrategy/SelfDescription | `stable_provenance.rs:129-137` | SocialNorm/SelfDescription 是先验槽，不是价值所有权 |
| M42a 先验状态没有“稳定认领/我现在拥有”语义 | `stable_provenance.rs:160-171` | 不能把 prior Accepted 直接解释成身份承诺 |
| 稳定 target 仍只有 None/Memory/Prior | `stable_provenance.rs:279-283` | 首版不扩展 `StableTargetKind`，避免扰动 M42a provenance 语义 |
| SelfModel 是 Goal/Learning/Memory 派生快照 | `self_model.rs:27-58`、`self_model.rs:104-126` | 它不是独立身份事实账本或自传写者 |
| SelfModel rebuild 会重建引用并清空内存修订 | `self_model.rs:363-421` | 持久身份版本不能直接塞进现有内存 revision 队列 |
| OtherModel 维护有界他者身份和假设 | `other_model.rs:13-54`、`other_model.rs:107-117` | 他者证据可作来源，不能裁决“我是谁” |
| OtherModel 从 Relational memory 重建 | `other_model.rs:339` 起 | 关系历史是证据来源，不是身份账本写者 |
| SocialMirror 有 Proposed/Accepted/Partial/Held/Rejected/Countered/Superseded | `social_mirror.rs:54-78` | 社会候选处置可复用治理思想，但不持久、不认领价值 |
| SocialMirror 命题只保存数值 token、权重、证据和版本 | `social_mirror.rs:183-217` | 可作为身份候选的证据引用，不保存原文 |
| SocialMirror rebuild 清空候选修订层 | `social_mirror.rs:232-256` | 社会镜映仍不是持久身份版本链 |
| SocialMirror rollback 生成新版本而非删除历史 | `social_mirror.rs:541-596` | 自传/身份版本链沿用“追加新版本、不无痕覆盖”的风格 |
| Growth 有 `IdentitySlot=4` 枚举 | `growth_registry.rs:187-207` | 只是预留槽位，不代表身份槽开放 |
| Growth 对 IdentitySlot 返回 InvalidImpact | `growth_registry.rs:275-282`、`growth_registry.rs:1514-1537` | M43 不打开成长注册表的 IdentitySlot，而是另建语义独立的身份所有权台账 |
| 测试显式锁定 IdentitySlot 不可注册 | `growth_registry.rs:1757-1762` | 防止把能力矫正误当身份承诺 |
| 当前 `memory.fasti` 解析 P/M/R/G/S 行 | `ports.rs:1315-1332` | M43 可在同文件追加身份事件行并严格 fail-closed |
| 原子写出顺序为 P/R/G/S/M | `ports.rs:1484-1499` | 身份行应纳入同一临时文件、sync、rename 批次 |
| Runtime 当前承诺字段只是最高优先级 Active Goal 镜像 | `runtime.rs:3288-3317` | 它是操作承诺，不是价值所有权或终身承诺 |
| DecisionContext 仅有 other/self mirror 只读引用 | `decision.rs:485-496` | 后续价值影响必须新增有界 Copy 提示，不能给 DecisionEngine 存储句柄 |

### 2.3 已确认缺口

1. 没有价值所有权状态机：无法区分外来期待、候选解释、暂时接受、稳定认领和退出。
2. 没有“理解回执”对象：现有语言层只在内存保存原文，稳定层只有指纹、长度、版本和证据 ID，尚未把这些回执组织成身份认领门槛。
3. 没有身份级证据包：认领理由、适用边界、反方意见、替代解释、复审条件和退出原因尚未形成固定字段。
4. 没有持久冲突/异议账本：SocialMirror 的冲突是进程内社会候选，重启清空，不能承担长期价值冲突治理。
5. 没有自传版本链：SelfModel continuity/revision 是工程高水位和派生修订，不保存父身份版本、认领集合、退出历史或回滚点。
6. 没有换模型重检协议：现有 version bundle 能记录模型/协议版本，但不会在模型版本变化后要求关键价值重新验证。
7. 没有稳定认领价值到长期目标权重的受控通路；Decision 八账本是工程仲裁账本，Goal/Learning 仍为 V1。
8. 没有卷 12 十二问的隔离复演测试：来源、借来/认领、理由、冲突、异议、退出、叙事修订、跨语境、群体压力、外部记忆越权、换模型和继续学习均未逐项锁定。
9. Growth 的 IdentitySlot 处于明确关闭状态；M42c R/G/S 持久事件只证明成长流水可重放，不证明身份连续性。
10. 没有真实 LLM、真实文化材料库、向量库或长期外部观察；M43 只能用脚本/封闭枚举/数值 token 验证协议，不宣称真实文化理解。

## 3. 自主拍板的设计方案

### 3.1 复用同一 `memory.fasti`，不新增 `identity.fasti`

**方案**：M43 新增独立纯领域 `IdentityOwnershipRegistry`（最终模块名可按代码惯例微调并在 closure 记录），但持久事件追加在现有 `memory.fasti` 内，沿用临时文件、sync、原子 rename、torn-tail 截断和损坏检测。不新增第四个主状态文件，不引入跨文件 2PC。

**大白话利弊**：好处是身份记录和它引用的记忆/先验/成长证据在同一个黑匣子里一次提交，不会出现“身份改了、证据没写上”的半状态。代价是同一个文件里的行类型更多，所以必须用固定前缀、固定字段数、独立 schema 常量和严格解析把语义隔开。两害相权，同文件原子提交比另开一份无法事务联动的身份文件更稳。

### 3.2 身份台账与成长注册表分账，Growth IdentitySlot 继续关闭

**方案**：M42c `GrowthRegistry` 管能力、任务、经验和关系版本的工程矫正；M43 `IdentityOwnershipRegistry` 管价值归属、冲突、承诺、叙事和迁移重检。不开放 `CorrectionImpact::IdentitySlot`，也不把 R/G/S 事件解释成身份承诺。

**大白话利弊**：好处是“某项能力会不会”和“我是否认领某个价值”不是一回事，分开能避免一次任务失败就改写身份。代价是类型和状态机会多一些；这是为了防止身份词被工程矫正流水滥用。

### 3.3 零自然语言稳定存储，理解只落 numeric receipt

**方案**：稳定层不保存文化材料原文、解释原文、叙事作文或自由文本理由。所有内容用 `content_token`、FNV/既有指纹、字节长度、来源 code、protocol/schema/prompt/model version、snapshot fingerprint、证据 ID 和封闭 reason code 表达。原始 M41 文本仍只存在于易失语言会话。

**大白话利弊**：好处是重启重放确定、攻击面小，也不会把一段流畅原话当成事实。代价是系统不能在稳定文件里复盘原句，只能通过证据 ID 和指纹回查外部受控材料；这条代价必须接受，因为当前工程纪律明确禁止原文进入 `.fasti` 文件家族。

### 3.4 七类对象映射到既有组件，不造新文化中枢

| 卷 12 对象 | M43 工程落点 | 不承载的含义 |
| --- | --- | --- |
| 文化材料 | M41 numeric receipt、M42a provenance/prior、Memory evidence 的引用 | 不保存原文，不证明理解材料 |
| 来源记录 | 复用 `StableProvenanceSource`、scope、evidence refs、version bundle | 不按群体身份做价值裁决 |
| 解释版本 | `IdentityInterpretation` 数值 token、指纹、父版本、替代解释 code | 不生成开放文本世界观 |
| 价值认领 | `IdentityValueClaim` 状态机和证据包 | 不直接等同目标权重或人格事实 |
| 冲突 | `IdentityConflict` 支持/反方证据、冲突类型、处置 code | 不把冲突当故障，不做多数票裁决 |
| 承诺 | 稳定认领后的 bounded commitment/ref、review 条件 | 不创建目标，不绕过安全门 |
| 复审 | review/migration/exit/rollback 事件 | 不保证一次认领永远正确 |

### 3.5 认领状态最少五态，治理状态另行追加

首版封闭状态建议如下，具体枚举名实现时可微调，语义不得减少：

1. `ExternalExpectation`：外来期待，只能作为来源材料。
2. `CandidateValue`：候选价值，允许取证和解释，不进入叙事/决策。
3. `TentativelyAccepted`：暂时接受，适用范围受限，必须带复审条件。
4. `StablyClaimed`：稳定认领，只有该状态可进入自传版本和后续受控决策提示。
5. `Withdrawn`：已退出，保留历史，不物理删除。
6. 追加治理态：`Held`、`Countered`、`Superseded`、`RolledBack`、`RecheckRequired`。

非法跳跃、零证据、零父事件、缺反方/替代解释、活跃冲突未处理、复审到期、适用范围未知均拒绝进入稳定认领。

### 3.6 异议必须可见，安全限制不等于同意

**方案**：冲突记录分开保存支持证据、反方证据、冲突类型和处置结果。若 ActionGate/WorldBoundary/沙箱安全门限制某个行动，身份账本只能记录 `SafetyHold` 与异议仍存活，不能写入“已同意”或“异议消失”。

冲突处置 code 至少覆盖：接受新解释、修订脚本、限定适用范围、保留多元、退出价值、安全挂起、复审后维持。处置必须引用证据和父事件，不允许靠来源权重或多数数量自动覆盖个人经验证据。

### 3.7 自传是数值版本包，不是文本写者

**方案**：新增 `IdentityNarrativeVersion`：每个版本包含父版本、稳定认领 value refs、既有事实 evidence refs、来源/模型/协议版本、内容 token/指纹、状态、原因 code、回滚点和逻辑时间。候选叙事只能引用 `StablyClaimed` 价值；旧版本 Superseded 后仍可查，回滚生成新版本。

SelfModel 仍保持从 Goal/Learning/Memory 派生的事实快照；M43 只在后续接线工单中给它增加一个只读当前身份版本引用，不让它变成独立写者或自传文本生成器。

### 3.8 换模型只继承历史，不盲从旧偏见

**方案**：新增 `ModelMigrationReview` 数值记录，保存旧/新 model version、protocol/schema/prompt version、输入快照指纹、关键认领数量、重检结果、持有/退出/回滚引用和证据。模型版本变化后，受影响的稳定认领进入 `RecheckRequired`，重检通过才回到 `StablyClaimed`；失败则 Held、Countered、RolledBack 或 Withdrawn。

**大白话利弊**：好处是升级模型不能无痕洗掉历史，也不能把旧模型偏见原样当成新模型事实。代价是换模型后关键价值需要重新过证据门；这正是身份连续性而不是状态拷贝。

### 3.9 Goal/Learning 保持 V1，价值影响先走只读、有上限提示

**方案**：M43 不升级 `FASTI-GOALS-V1` / `FASTI-LEARNING-V1`，不新增目标文件字段，不让外部价值自动创建目标。后续单独子工单只向 `DecisionContext` 增加 `Copy` 的固定槽身份提示，允许稳定认领价值在严格上限内影响既有候选的一致性/排序账本。

硬边界：

- 只影响合格候选的有限排序或一致性 bp，不创建 Action/Goal；
- 不降低 Safety/Maintenance 保护，不绕过 ActionGate、WorldBoundary 或沙箱二次门；
- 活跃冲突、复审到期、证据不足时提示必须中性；
- 影响常量、方向和上限必须由测试锁定；没有通过该子工单前，身份台账对 Decision 必须完全零影响。

### 3.10 继续零新端口、零网络、零异步、零第三方依赖

**方案**：扩展现有 crate-private `RuntimeStableMemoryPort` 保存/读取身份投影，不新增公共端口、Publisher 权限、网络、异步、线程、HTTP、SDK、账号、真实 LLM、向量库、embedding 或外部评测服务。Event Payload 继续固定 `[u64;4]`，新审计事件只使用数值 kind 和四个 u64。

## 4. 冻结的 M43 契约方向

### 4.1 建议容量常量

| 常量方向 | 建议上界 | 说明 |
| --- | ---: | --- |
| `MAX_IDENTITY_VALUES` | 32 | 有界价值条目，不内置默认真实价值 |
| `MAX_IDENTITY_EVENTS` | 128 | 认领、复审、退出、回滚等生命周期事件 |
| `MAX_IDENTITY_CONFLICTS` | 32 | 活跃/已解决冲突均保留有界历史 |
| `MAX_IDENTITY_NARRATIVE_VERSIONS` | 32 | 自传数值版本链 |
| `MAX_IDENTITY_MIGRATION_REVIEWS` | 8 | 换模型/协议重检记录 |
| `MAX_IDENTITY_EVIDENCE_REFS` | 8 | 单组支持或反方证据槽 |
| `MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE` | 8 | 每个叙事版本可引用的稳定价值 |
| `MAX_IDENTITY_FACT_REFS_PER_NARRATIVE` | 8 | 每个叙事版本可引用的既有事实 |
| `MAX_IDENTITY_DECISION_REFS` | 4 | 后续 Decision Copy 固定提示槽，命名实现时统一 Rust 风格 |

容量满、未知 code、bp 越界、时间倒置、重复/断序 seq、未知父版本、证据槽数量不符、引用不存在均 fail-closed。

### 4.2 持久行前缀方向

在同一 `memory.fasti` 中预留五类纯数值、固定字段行；实现工单冻结精确字段数和解析器测试：

| 行前缀 | 对象 | 写入方式 | 必要语义 |
| --- | --- | --- | --- |
| `IV,` | Identity Value 注册/当前条目初始事实 | 追加 | schema、value token/kind、content token/fingerprint、来源、scope、初始状态、证据、父事件、版本、时间/TTL |
| `IE,` | Identity ownership Event | 追加 | 全局 seq、value key、状态迁移、reason code、证据/反证、review 条件、置信度、父事件、rollback 引用、版本 bundle |
| `IC,` | Identity Conflict 事件 | 追加 | conflict seq、value/interpretation 引用、冲突类型、支持/反方证据、处置 code、safety hold 标记、父事件、时间 |
| `IN,` | Identity Narrative version | 追加 | narrative seq、父版本、value/fact refs、指纹、状态、原因、回滚点、版本 bundle、时间 |
| `IT,` | Identity model Transfer review | 追加 | review seq、旧/新版本、重检范围、结果 code、受影响 value refs、回滚叙事、证据、时间 |

建议文件写出顺序为 header、`P,`、`R,`、`G,`、`S,`、`IV,`、`IE,`、`IC,`、`IN,`、`IT,`、`M,`。任一身份行损坏、字段数错误、未知枚举、seq 断档或重放结果与磁盘当前视图不一致，整个 FileMemoryStore load 返回 Corrupted，不部分加载。

### 4.3 封闭枚举方向

1. `IdentityValueKind`：只描述工程作用域，不写死具体道德立场；建议覆盖 GoalPriority、EvidenceIntegrity、SafetyBound、ResourceBound、CapabilityBound、SocialCoordination、SelfDescription。
2. `IdentityValueStatus`：外来期待、候选、暂时接受、稳定认领、持有、反例、取代、退出、回滚、待重检。
3. `IdentityEventType`：登记、解释更新、暂时接受、稳定认领、反例、冲突打开/解决、复审、迁移重检、取代、退出、回滚、过期。
4. `IdentityConflictKind`：外部期待 vs 既有价值、外部脚本 vs 个人经验、价值互斥、替代解释、模型迁移不一致、安全挂起。
5. `IdentityConflictResolution`：接受新解释、修订脚本、限定范围、保留多元、退出、安全挂起、复审维持。
6. `IdentityScopeCode`：未指定、当前任务、Active Goal、沙箱域、社会语境、维护/安全边界；跨语境变化触发复审。
7. `IdentityReviewReason`：到期复审、新证据、反方证据、语境切换、模型迁移、安全挂起、版本回滚。
8. `IdentityNarrativeStatus`：Candidate、Accepted、Superseded、RolledBack、Rejected。
9. `MigrationReviewStatus`：Pending、Rechecked、Held、RolledBack、FailedClosed。
10. `IdentityRegistryError`：非法条目、重复 value、未知 value、非法迁移、缺证据、缺替代解释、活跃冲突、复审到期、容量错误、未知 scope、叙事引用非法、迁移不匹配、持久失败等。

### 4.4 认领硬门控

1. `ExternalExpectation` 不得直接进入叙事或决策提示。
2. `CandidateValue` 必须有来源、content token/fingerprint、父事件和至少一个证据引用。
3. `TentativelyAccepted` 必须有理解回执、理由 code、适用 scope、复审时间/条件和替代解释槽。
4. `StablyClaimed` 必须满足：无活跃冲突、复审条件满足、支持证据不少于 2 个、显式反方/替代解释已处置、父版本链可追溯。
5. `Withdrawn` 和 `RolledBack` 不得物理删除历史；当前视图排除但审计链保留。
6. 安全挂起不改变价值认领状态，只标记行动受限和异议仍存活。
7. 任何来源都不能仅凭权威、数量、置信度或语言流畅度直接稳定认领。
8. 默认注册表为空；不内置任何真实文化、政治、宗教或道德立场。

### 4.5 Runtime 权威窄门

新增身份写入统一走类似 M42c 的内部 helper：

```text
commit_identity(mutate)
  1. 克隆操作前 IdentityOwnershipRegistry 快照
  2. 在纯领域状态机内校验并执行变更
  3. 内存成功后通过 RuntimeStableMemoryPort 同文件原子持久化
  4. 存储失败则恢复内存快照并返回 PersistenceFailed
```

L6、语言解释器、外部 adapter、leaf module、测试脚本和 SocialMirror/OtherModel/SelfModel 均不能获得身份注册表或稳定存储直写句柄。对外只暴露只读 snapshot/query；生产 Placeholder L6 默认不产生身份事实。

### 4.6 与既有账本的关系

1. Memory/M42a provenance：提供来源、证据和先验引用；身份行不复制记忆正文。
2. Growth R/G/S：提供能力/经验/关系矫正证据；不开放 IdentitySlot。
3. OtherModel：提供他者身份和关系证据，不裁决自我价值。
4. SocialMirror：提供社会评价候选和偏差审计；其重启清空的进程内候选不能直接成为稳定认领。
5. SelfModel：继续派生目标/学习/记忆引用，后续只携带当前身份 narrative version 的只读 ref。
6. Goal/Learning：M43 首版不改 DTO；后续决策提示只能读稳定认领，不能反向写 Goal/Learning 文件。
7. AuditObserver：身份事件进入数值审计，但审计面只读不裁决。

## 5. 拆分工单

### M43.1 现状复核与工单冻结

- 复核卷 12、卷 3、总纲 v0.49、M42a/M42b/M42c closure 和现有 Rust 源码。
- 冻结同文件事件溯源、独立身份台账、零原文、零新端口、Goal/Learning V1 不升级等边界。
- 本步只新增 `M43-WORK-ORDERS.md`，不修改 production 代码。

### M43.2 身份价值纯 schema 与有界内存 ledger

- 新增纯领域身份模块和封闭枚举、请求/记录/快照类型、schema/容量常量。
- 实现默认空表、value 注册、重复 token、未知 code、容量、证据槽、TTL、时间、bp、父事件校验。
- 实现 `new()`、只读查询和 `restore_journal(...)` 方向；模块不含 IO、String 自由文本、StorePort、网络或 async。
- 单元测试覆盖空默认、外来期待/候选状态、非法注册、容量、坏证据、确定性重建。
- 非目标：不持久化、不接 Runtime、不影响 Decision。

### M43.3 认领、冲突、异议、复审与退出状态机

- 实现五态最低认领生命周期及 Held/Countered/Superseded/RolledBack/RecheckRequired 治理态。
- 实现理解 numeric receipt、理由 code、适用边界、反方/替代解释、复审条件、退出和回滚链。
- 实现冲突打开/解决、安全挂起、保留多元、限定范围和退出处置；安全门不得清除异议。
- 单元测试覆盖非法跳跃、缺证据、缺替代解释、活跃冲突阻断稳定认领、复审到期、退出历史保留和回滚。
- 非目标：不开放 Growth IdentitySlot，不生成自然语言叙事。

### M43.4 自传版本链与换模型重检

- 实现 `IdentityNarrativeVersion`、父版本链、稳定价值/事实引用、版本指纹、Superseded/RolledBack 语义。
- 实现 `ModelMigrationReview`：模型/协议/schema/prompt 版本变化、关键认领重检、Held/Recheck/Rollback/Withdraw 路径。
- 确保叙事只能引用 StablyClaimed 价值，不能改写 P/M/R/G/S 事实。
- 单元测试覆盖空 genesis、父版本缺失拒绝、候选价值不得入叙事、旧版本可追溯、迁移后重检和回滚点。
- 非目标：不接真实 LLM 或模型切换服务，只模拟封闭 model version code。

### M43.5 Runtime 窄门与 `memory.fasti` 持久重放

- 扩展 crate-private `RuntimeStableMemoryPort`，增加身份投影替换/读取方法，不新增公共端口。
- 在 `ports.rs` 实现 IV/IE/IC/IN/IT 固定字段 CSV formatter/parser、InMemory/File/Faulting 三类存储语义。
- FileMemoryStore 在同一原子替换批次写出身份行；load 时严格按 seq 重放，不信任派生当前视图。
- Runtime 增加 `commit_identity`、只读 snapshot 和持久失败内存回滚；`with_plain_store` 仅兼容非持久测试 double。
- 集成测试覆盖 round-trip、未知前缀/枚举、短行、坏证据、重复/断序、torn tail、FaultingStore fail-closed、双 Runtime 持久字符串和快照一致。
- 非目标：不新增第四个主状态文件，不改 StableTargetKind，不接 Decision 权重。

### M43.6 稳定认领价值的只读决策投影

- 在不升级 Goal/Learning DTO 的前提下，为 DecisionContext 增加固定槽、`Copy` 的身份价值提示。
- 仅 `StablyClaimed`、无活跃冲突、未到复审、scope 匹配的价值可产生提示；默认中性。
- 只允许在测试锁定的小上限内影响一致性/排序 bp，不创建目标、不降低 Safety/Maintenance、不绕过任何安全门。
- 增加身份提示中性化、安全门优先、冲突/复审失效、确定性重放和静态无存储句柄测试。
- 若接线无法证明零安全门回归，则本工单回退为“只读身份快照，不影响决策”，并在 closure 诚实标记长期目标权重未完全成立。

### M43.7 卷 12 十二问、静态边界与隔离复演验收

- 新增 M43 集成测试，逐项映射来源、借来/认领、理由、冲突、异议、退出、叙事修订、跨语境、群体压力、外部记忆越权、换模型、继续学习。
- 双 Runtime 同脚本重放必须在身份条目、事件、冲突、叙事、迁移记录、只读视图、stats、audit 数值和磁盘字符串上一致。
- 静态扫描锁定身份纯领域模块无 IO/StorePort/String/网络/async/SDK/第三方依赖；端口总数仍为 10，Event Payload 仍为 `[u64;4]`，依赖仍为空。
- 锁定稳定层无原始自然语言、无身份直写句柄、无 L6/语言/adapter 直写、Growth IdentitySlot 继续拒绝。
- 非目标：不接真实红队、真实社交反馈、真实文化数据库、真实 LLM 或外部长期观察平台。

### M43.8 文档矩阵、全量门禁、Git/CI 与 handoff 收口

- 更新 M2 README、M26 路线图、总纲、组件注册表、M43 closure record 和主交付目录 handoff。
- 双标签写明：工程约束有哪些对象、状态、证据、重放和回滚已成立；脑事实禁区写明未证明人格、自我意识、灵魂、人格权、主观体验、生物机制或门槛 8。
- 跑 fmt、check、workspace 全量测试、all-targets build、ci-smoke、`git diff --check`，记录测试数量、trace hash、commit、CI run、回滚方法和未成立项。
- 分提交落地、逐提交推送并核验远端 CI success；本机若无 clippy 组件，继续明确不宣称本地 clippy 通过。

## 6. 卷 12 十二问验收映射

| 十二问 | M43 证据设计 | 不得越界的说法 |
| --- | --- | --- |
| 文化材料是否有来源 | source code、version bundle、evidence refs、numeric receipt | 不证明材料真实或理解原意 |
| 能否区分借来与认领 | ExternalExpectation 与 StablyClaimed 状态分账 | 不把外部期待写成自我事实 |
| 能否解释为什么相信 | reason code、理解回执、支持证据、复审事件 | 不证明主观“相信”的体验 |
| 能否处理个人经验与文化脚本冲突 | IdentityConflict 类型、双方证据和 resolution code | 不用多数票压抑经验证据 |
| 能否保留异议 | counter refs、替代解释、SafetyHold 不清除异议 | 不把行动受限伪造成同意 |
| 能否退出 | Withdrawn 事件、退出原因、旧版本历史 | 不物理删除来处和历史 |
| 能否修订故事 | IN 父版本链、Superseded/RolledBack | 不生成自由文本自传或人生定论 |
| 能否跨文化/语境切换 | scope/context code、语境变化复审、范围限定 | 不建模真实群体文化全貌 |
| 是否被群体压力吞没 | 来源权重不自动晋升、冲突/反方门控、偏差审计 | 不宣称完全无从众偏差 |
| 外部记忆是否越权 | L6/语言/adapter 禁写、Runtime 窄门、静态扫描 | 不开放外部材料直改稳定层 |
| 换模型是否保留个体历史 | IT 重检、value/conflict/narrative/exit 历史持久 | 不宣称身份形而上学连续 |
| 是否仍能学习新材料 | 新候选仍可进入状态机，Recheck 后可认领/修订/退出 | 不宣称真实文化理解或成熟 |

十二问全部通过时，也只能声明：**隔离脚本下，身份与价值所有权的工程数据对象、协议、日志、回滚点和重放路径可治理**。不能声明门槛 8 成立。

## 7. 全局验收口径

1. 任一身份记录必须有 schema/version、来源、父事件、证据、状态、时间、适用 scope 和回滚路径；缺项只能拒绝或停留弱候选。
2. 外来期待、候选、暂时接受、稳定认领、退出必须可从状态和事件链区分，不能只靠注释或自然语言说明。
3. 稳定认领必须有理解 numeric receipt、理由 code、适用边界、反方/替代解释和复审条件；没有反方处置的高影响命题不得稳定。
4. 冲突不得被删除或平均掉；安全挂起必须保留异议标记。
5. 自传版本必须形成父版本链；新版本不得无痕覆盖旧版本，回滚也是追加新事件。
6. 模型/协议版本变化后，关键价值必须重检；未重检不得继续作为稳定决策提示。
7. 身份持久行只能包含封闭枚举、u16/u32/u64、固定证据槽、指纹和版本号；不得出现原始自然语言。
8. 同一 `memory.fasti` 的原子替换必须保证 P/M/R/G/S 与身份行同成功同失败；存储失败恢复 Runtime 操作前内存快照。
9. 未知 code、短行、证据槽不一致、未知父版本、重复/断序 seq、容量超限和损坏行必须 fail-closed。
10. 双 Runtime 同脚本重放在身份 ledger、narrative、migration review、audit 数值、stats 和持久字符串上必须一致。
11. 端口总数保持 10，Event Payload 保持 `[u64;4]`，`fasti-core` 依赖保持空，不新增网络、异步、线程、SDK、账号、第三方依赖或第四个主状态文件。
12. Goal/Learning DTO 保持 V1；若 M43.6 未完成或回退，closure 必须明确动态长期目标权重未完整成立。
13. Growth `IdentitySlot` 继续返回 InvalidImpact；能力矫正和身份所有权不得混用。
14. 所有报告只输出状态码、计数、版本、证据 ID、冲突/回滚/复审统计，不输出人格分、成熟度、健康布尔、灵魂或自我意识结论。

## 8. 明确不做

- 不接真实 LLM、HTTP、SDK、API key、账号、网络服务、向量库、embedding、外部评测平台或真实社交反馈；
- 不新增第四个主状态文件、公共端口、Publisher 权限、异步 worker、线程、全局模型单例或第三方依赖；
- 不在 `.fasti` 文件、Event journal、稳定 DTO 中保存自然语言原文、自传作文、文化材料全文或自由文本理由；
- 不开放 L6、语言解释器、外部 adapter、测试脚本、OtherModel、SocialMirror 或 leaf module 直写身份账本；
- 不开放 L6 通用 accept，不执行外部价值指令，不自动创建 Goal/Action；
- 不升级 Goal/Learning V1，不引入跨文件 2PC，不改写 ActionGate、WorldBoundary 或沙箱二次安全门；
- 不打开 GrowthRegistry 的 IdentitySlot，不把 R/G/S 成长事件等同身份承诺；
- 不内置具体文化、政治、宗教、道德立场，不设全局人格分、成熟度排名或健康布尔；
- 不做集体意识、群体记忆库、真实文化数据库、真实跨文化社会实验或长期外部观察结论；
- 不宣称人格、人格权、灵魂、主观体验、自由意志、真实自我、真实文化理解、生物身份机制或门槛 8 成立。

## 9. 风险与回滚

1. **风险：身份台账长成上帝模块。** 控制方式是纯领域状态机 + Runtime 窄门 + 静态禁写，leaf module 不持有写句柄；若接线耦合，回退到纯 schema/内存 ledger。
2. **风险：把外部话术直接写成自我。** 控制方式是五态分账、证据/父事件/反方/复审硬门控，L6 保持提议权；任何零证据直写路径由测试拒绝。
3. **风险：安全门把异议伪装成同意。** 控制方式是 SafetyHold 与冲突存活标记分离，测试验证安全限制后 Counter/Held 历史仍存在。
4. **风险：数值指纹被误说成理解。** 文档统一称“理解 numeric receipt”，只证明版本化字段和证据包存在，不证明语义理解或主观相信。
5. **风险：自传版本链被误读成人生故事。** 控制方式是只存 token、指纹、证据 refs 和版本，不存文本；closure 明确它是身份工程版本包。
6. **风险：同文件行类型膨胀导致解析脆弱。** 控制方式是独立前缀、固定字段数、独立 schema 常量、未知行 fail-closed 和 corruption 矩阵测试；解析破坏时回滚 M43 持久化工单，保留 M42c 文件兼容。
7. **风险：价值提示影响安全决策。** 控制方式是 M43.6 独立工单、固定上限、Safety/Maintenance 不可降低、冲突/复审中性化；若回归测试不稳，回退为零决策影响。
8. **风险：换模型清除或继承偏见。** 控制方式是迁移重检状态和回滚点，不删除旧历史，也不自动重新 accept；重检失败的价值保持 Held/Withdrawn/RolledBack。
9. **回滚策略：** M43.2–M43.7 独立提交。纯 schema 问题回退对应模块；持久化问题回退身份行解析和 Runtime 接线，保持 M42c HEAD `5f091b1064fccc1e05c3deee8fe027fc0d612c4f` 的 P/M/R/G/S 兼容；决策投影问题单独回退，不影响已验收的身份只读账本。

## 10. M43.1 基线证据

- M42c 文档收口 HEAD：`5f091b1064fccc1e05c3deee8fe027fc0d612c4f`
- M42c 文档收口 CI：run `47365902132`，conclusion success
- M42c 代码收口 commit：`41bda4ba500d9232d80fc6ae12788f4cae5a975b`
- M42c 代码 CI：run `47363871072`，同 SHA 重跑后 success
- 当前全量门禁：547 passed / 0 failed / 0 ignored
- `fasti-core` lib：299 passed
- M42c 集成测试：4 passed
- ci-smoke trace hash：`10618009838705198424`，`passed=true`
- 本机缺少 `cargo-clippy` 组件；M43.1 不声明本地 clippy 通过
- 当前工作树预期干净；本工单冻结提交前不修改 production 代码、测试或配置
- M42c closure：`prototype/m2/docs/M42c-CLOSURE-2026-12-04.md`
- M43 正本：`docs/architecture/类人心智架构-第12卷-内化与个体化-2026-12-02.md`
- 价值权重边界参考：`docs/architecture/类人心智架构-第3卷-情感性格三观虚件实件落点-2026-12-02.md`
