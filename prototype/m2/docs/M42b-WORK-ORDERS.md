# M42b 工单：成长与矫正注册表

- 冻结时间：2026-12-04
- 开工 HEAD：`822b9398141f3308fb219e5389d13d780e33551b`
- 主线位置：M42a 稳定 provenance、回滚墓碑与卫生指标收口后，M43 内化、价值所有权与身份连续性前
- 主要范围：能力发展注册表、矫正事件八步生命周期、失败/环境/他者分歧触发源分类、分域可塑性软窗口、有界纵向观察样本、矫正验证与回滚链
- 范围纪律：本里程碑只交付可引用、可审计、可重放、可回滚的工程矫正制度；不把能力样本、成功率、置信度或矫正记录包装成人格、自我意识、身份核心、真实成长、成熟度排名或门槛 8 证据

## 1. 大白话目标

M42a 解决了“一条长期记忆从哪来、错了怎么退”。M42b 要解决下一个问题：**当系统反复在任务、环境反馈和他者分歧中表现出同一个问题时，怎么把它变成有证据、有范围、有反例、有验证、可撤回的能力矫正台账，而不是听到一句批评就改掉稳定自我。**

本里程碑不做一个自动变聪明的系统，也不开放身份改写。它先把“能力账、矫正事件、观察样本和回滚出口”做成封闭工程协议：

1. 能力按域登记，不设全局一根成熟度进度条；
2. 失败样例、用户纠正、环境反馈、他者分歧分开采集，单一来源不能自动宣布真理；
3. 矫正先候选、再验证，未验证不能覆盖稳定能力、长期记忆或身份层；
4. 即时纠错和慢速巩固继续分账，单次反例不能自动推翻稳定能力；
5. 可塑性窗口是软参数：窗口后成本升高，但不永久关闭学习；
6. 纵向样本只记录时间、任务、条件、版本、证据和结果，不生成人格标签或成长总分。

一句话：**M42b 先让“哪里可能不会、依据什么改、改后有没有复发、错了怎么撤回”可追踪，而不是宣称系统已经成熟或形成自我。**

## 2. 现状实读（M42b.1）

### 2.1 正本与路线图冻结的要求

1. M26 路线图把 M42b 定义为“成长与矫正注册表”：在 provenance 可追溯的前提下登记能力、价值、防御策略的矫正生命周期，并把失败样例、环境反馈、他者分歧接入可审计更新。
2. 路线图验收断言：更新必须有置信度、适用范围、反例入口和回滚路径；失败样例、环境反馈、他者分歧可驱动校正，但不能静默覆盖封闭价值账本或人格参数；动态价值维度仍不启用，除非长期证据显示现有维度不足且 schema 版本化准备完成。
3. 卷 10 第 7 节要求矫正事件覆盖触发、取证、分级、候选、验证、生效、追踪、回滚八个步骤；未完成验证的修订只能进入候选区，不得直接覆盖稳定能力、长期记忆或身份。
4. 卷 10 第 8 节要求失败样例、用户纠正、环境反馈、他者分歧四类触发源分开采集；冲突不是噪声，必须保留支持证据与反证，不能用多数票掩盖问题。
5. 卷 10 第 9 节要求即时纠错与慢速巩固共用事件协议，但存储位置、时效、验证门槛和回滚方式分账。
6. 卷 10 第 10–11 节要求分域可塑性软窗口、补偿成本、恢复路径；经验期待型与经验依赖型经验分账；窗口后学习成本升高，不永久关闭矫正。
7. 卷 10 第 12 节要求更新回答证据是否够、影响多大、会不会破坏其他能力、如何撤销；高影响更新需要跨任务评测、审计和显式授权；单次反例不得自动推翻稳定能力。
8. 卷 10 第 17 节要求失败先做情境审计，区分能力缺口、接口问题、资源不足、权限限制、机会缺失和测量问题；只有能力缺口进入学习与矫正。
9. 卷 10 第 19–22 节要求能力注册表按域登记当前状态、证据、窗口、学习率、失败模式、资源需求和恢复状态；纵向曲线记录时间、任务、条件、模型/协议/评测集版本；矫正日志回答为什么改、谁同意、影响何处、如何撤销。
10. 卷 10 第 24 节十问要求逐项映射到数据对象、协议、日志与评测证据；答不全必须明确保持未成立。
11. 总纲 `SPEC-L6-03` 锁定 Runtime 是 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 的唯一内部写入口，L6 不得持有存储句柄。
12. 总纲 `SPEC-L6-06` 锁定能力比例、候选晋升率、反例采纳率、回滚和重放一致性只是工程卫生与故障发现指标，不证明人格、自我意识、个体形成或长期社会接受。

### 2.2 当前代码基线

1. 仓库当前预期干净，M42a 文档收口 HEAD 为 `822b9398141f3308fb219e5389d13d780e33551b`；远端 CI run `47337795423` 结论 success。
2. M42a 最终门禁：workspace 506 passed / 0 failed / 0 ignored；`fasti-core` lib 271 passed；ci-smoke trace hash `10618009838705198424`，`passed=true`。
3. `crates/fasti-core/Cargo.toml` 的 `[dependencies]` 为空；M42b 继续不引入第三方依赖、网络、异步、线程、SDK、账号或真实 LLM。
4. 端口总数仍为 10；M42b 不新增端口，不新增 Publisher 权限，不把注册表做成新的决策中枢。
5. Event Payload 仍固定为 `[u64;4]`；如需新审计事件，只能新增数值 kind 和四 u64 payload，不改 Event 尺寸。
6. `learning.rs` 已有按动作/目标类型/情境水位桶的 LearningLedger：期望奖励、快/慢误差 EMA、attempts、命中层级、置信度和有界容量；它是情境学习账本，不是能力发展注册表，也没有分域窗口、纵向样本或复发追踪。
7. `goal.rs` 的 `GoalKind::Capability` 已作为工程练习目标存在；它不是技能树、能力成熟度或人格成长结论。
8. `self_model.rs` 的 `SelfCapabilityRef` 只引用 LearningLedger 情境条目；`OtherModel` 与 `SocialMirrorModel` 已有行为证据、假设、反例、关系权重和社会候选修订层，但他者反馈尚未形成独立矫正事件生命周期。
9. `stable_provenance.rs` 已有 V4 provenance event、六类先验注册、封闭 source/channel/disposition/domain/scope/target/prior/reason 枚举、counter/rollback 链和纯整数卫生报告；当前 target 只有 None/Memory/Prior，还没有 Capability 或 CorrectionEvent 目标类型。
10. M42a 的 `StableDomain` 已含 Goal/Capability/Experience/General；`StableCorrectionChannel` 已含 ImmediateCorrection 与 SlowConsolidation；这些分域和快慢通道可复用，但不代表成长曲线或能力毕业已经成立。
11. Goal 仍为 `FASTI-GOALS-V1`，Learning 仍为 `FASTI-LEARNING-V1`；M42b 不升级 Goal/Learning DTO，不引入跨文件分布式事务，不新增第四个主状态文件。
12. 当前稳定主文件家族仍为 `memory.fasti`、`goal.fasti`、`learning.fasti`；M42b 的持久矫正证据应优先复用既有 V4 provenance 文件或既有内存注册表，不能新增独立价值账本。

### 2.3 已确认缺口

1. 没有按能力域登记的注册表：能力 token、证据引用、适用范围、失败模式、资源需求、恢复状态、版本、TTL 和回滚链尚未闭环。
2. 没有独立矫正事件对象：触发源、情境审计、证据包、候选、验证结论、影响范围、追踪结果和回滚动作不能在同一事件链中重放。
3. 四类触发源尚未分账：任务失败、用户纠正、环境反馈、他者分歧缺少封闭来源 code、证据槽和冲突保留规则。
4. 情境归因分类缺失：能力缺口、接口问题、资源不足、权限限制、机会缺失、测量问题尚未分开，容易把环境问题误写成能力缺陷。
5. 可塑性参数只有 Learning EMA 的快/慢 alpha，没有分域软窗口、高效区间、衰减曲线、补偿成本和恢复路径；现有参数也不能解释为敏感期已经成熟。
6. 没有有界纵向观察样本：单时点任务结果不能形成稳定特质，当前缺少任务、条件、版本、评测集版本、复发和迁移样本的存储协议。
7. 矫正验证门槛未分影响范围：当前任务、能力域、长期记忆、关系版本和身份级更新尚未绑定不同验证要求；身份级更新必须留 M43。
8. 防御策略、社会规范和自我描述类先验在 M42a 只有注册槽，还没有失败样例/反例/慢通道复核链路；不能把这些槽位解释为稳定价值或身份。
9. 动态价值维度未定义：Decision 现有账本是工程仲裁账本，不构成价值所有权、人格参数或身份承诺。
10. 卷 10 十问中，先验登记、污染识别、证据纠正、快慢分账、回滚和换模型保留历史已有 M42a 部分工程证据；敏感期补偿、关系反馈申诉、情境先审计、成长曲线和矫正效果评测仍未成立或只留边界。

## 3. 自主拍板的设计方案

### 3.1 复用 M42a provenance 作为审计骨干，不新增第四个主状态文件

**方案**：M42b 的能力条目和矫正事件优先挂靠既有 V4 provenance 事件链；实现时可在同一 `memory.fasti` 内增加新的行类型或 target code，也可先用纯内存注册表加 V4 审计事件。无论选哪种，都不新增独立主状态文件，不引入跨文件两阶段提交。

**大白话利弊**：好处是矫正证据继续挂在已经可回滚、可 replay 的账本上，不会出现“能力登记成功、来源记录丢失”的半拉子状态。代价是 `memory.fasti` 语义更宽，解析和静态测试要更严格；这比另开一份没有事务保证的能力账本更稳。

### 3.2 注册表是只读视图和索引，不是新写者或决策中枢

**方案**：能力注册表只登记既有 Goal、Learning、Memory、Other/SocialMirror 证据引用和矫正状态；实际写状态仍归 Runtime 权威路径。L6、语言解释器、外部 adapter 和测试脚本不能直写注册表、SelfModel、OtherModel、SocialMirror、GoalLedger 或 LearningLedger。

**大白话利弊**：好处是避免“成长注册表”变成第二个上帝模块，绕过 ActionGate、WorldBoundary 和既有账本。代价是 M42b 看起来只是台账和索引，不能直接改决策；这种限制是故意的权威边界。

### 3.3 只开放工程能力域矫正，价值所有权和身份承诺留 M43

**方案**：M42b 可登记 Skill、DefenseStrategy、SocialNorm 相关候选槽和反例链；任何外部规范、防御策略或自我描述只能作为候选证据进入慢通道。Decision 既有工程账本不升级为价值所有权账本，不产生“这是我的价值”的身份承诺，不开放身份级自我修订。

**大白话利弊**：好处是先把可验证的能力矫正制度做扎实，不提前碰身份和价值归属；代价是 M42b 不能演示“系统形成稳定价值观”。这部分本来就应在 M43 带显式认可、拒绝和回滚门控后再设计。

### 3.4 矫正生命周期先候选后验证，影响范围越大门槛越高

**方案**：矫正事件封闭为 Triggered → EvidenceCollected → Proposed → Validating → Accepted/Held/Rejected/Countered/RolledBack 等阶段。当前任务内更正可走即时通道；能力域、稳定习惯或长期记忆相关修订必须走慢通道、跨任务样本和显式复核；身份级候选只保留槽位，不生效。

**大白话利弊**：好处是一次尴尬对话或单条批评不能把稳定能力全部推翻。代价是流程更慢、状态更多；这种慢是保护过度矫正的必要门控。

### 3.5 四类触发源和六类情境归因分开编码

**方案**：触发源封闭为 TaskFailure、UserCorrection、EnvironmentFeedback、OtherDisagreement；情境归因封闭为 CapabilityGap、InterfaceIssue、ResourceShortage、PermissionLimit、OpportunityMissing、MeasurementIssue。只有 CapabilityGap 进入能力矫正流程；其他类别进入环境、接口、资源、权限或测量修复路径。

**大白话利弊**：好处是不会把“没给工具、没给机会、资源不够”误判成能力缺陷。代价是测试要覆盖更多拒绝路径；这正是卷 10 第 17 节要求的情境先审计。

### 3.6 可塑性窗口是软参数，不做全局发展阶段或永久关闭

**方案**：每个能力域保存有界整数窗口参数：高效区间、衰减配置、补偿成本和恢复路径 code；窗口外提高验证/资源成本，不永久关闭学习。不设全局“成年开关”、不设统一成熟阶段，不把运行时长解释为发展敏感期。

**大白话利弊**：好处是分域保留可塑性，避免生硬的阶段表。代价是参数只能作为工程预算和调度提示，不能冒充人类发展阶段科学；长期有效性仍需外部观察。

### 3.7 纵向样本有界、分域、可回滚，不生成成长总分

**方案**：每条观察样本保存逻辑时间、能力 token、任务/条件 code、模型/协议/评测集版本、证据引用、结果 code、错误类型、复发引用和样本序号。注册表输出分域计数、样本数、反例数、回滚数和有界状态码；不输出全局成长分、健康布尔、成熟度排名或“毕业”结论。

**大白话利弊**：好处是能追踪同一能力在不同任务/条件下的重复表现，同时避免把短期波动写成稳定特质。代价是不能用一个总分概括系统状态；分域样本虽然朴素，但符合卷 10 禁止全局单一曲线的要求。

### 3.8 继续零原文、零网络、零新端口、零第三方依赖

**方案**：能力名、任务名、条件、评测集和语言反馈只保存数值 token、枚举 code、版本、指纹和证据引用；不保存自然语言正文。不接真实 LLM、HTTP、SDK、账号、网络服务、向量库、embedding 或外部评测平台；不新增线程、异步 worker、wall-clock sleep 或全局模型单例。

**大白话利弊**：好处是双 Runtime 可逐 tick 重放，攻击面不扩大。代价是不能还原用户原话，也不能接入真实外部评测；长期观察必须留给后续真实环境里程碑。

## 4. 冻结的 M42b 契约方向

### 4.1 能力注册表条目方向

实现时可用字段（名称可按代码惯例微调，测试必须锁定语义）：

- 能力 token 与能力域 code；
- 当前状态：Unobserved、CandidateHeld、EvidenceAccumulating、Validated、Countered、RolledBack、Expired；
- 证据引用、父事件、来源、protocol/schema/prompt/model version、snapshot fingerprint；
- 适用范围、任务/条件 code、资源需求 code、失败模式 code；
- 置信度 bp、快/慢观察样本计数、反例引用、复发引用；
- 可塑性窗口参数、补偿成本 code、恢复路径 code；
- 版本号、TTL、注册 seq、回滚/反例链 seq。

默认生产注册表为空；Placeholder/脚本测试适配器只能写入合成数值条目，不内置真实能力、人格、风格、规范或防御策略。

### 4.2 矫正事件方向

一条矫正事件至少可重放：

1. 触发源：TaskFailure / UserCorrection / EnvironmentFeedback / OtherDisagreement；
2. 情境归因：CapabilityGap / InterfaceIssue / ResourceShortage / PermissionLimit / OpportunityMissing / MeasurementIssue；
3. 证据包：最多 8 个证据引用、父事件、替代解释 code；
4. 候选修订：能力/先验/策略 token、影响范围 code、置信度和适用范围；
5. 验证状态：Unvalidated、PartiallyValidated、Validated、Rejected、Held；
6. 生效范围：当前任务、能力域、长期记忆候选；身份级范围只保留未开放槽位；
7. 追踪结果：新样本、复发、迁移观察、反例；
8. 回滚：旧版本引用、rollback seq、原因 code 和审计证据。

### 4.3 封闭枚举口径（首版方向）

1. `CapabilityDomain`：Goal、Skill、Style、SocialNorm、DefenseStrategy、SelfDescription 槽位；SelfDescription 相关条目不得进入身份核心。
2. `CorrectionTrigger`：TaskFailure、UserCorrection、EnvironmentFeedback、OtherDisagreement。
3. `ContextAuditClass`：CapabilityGap、InterfaceIssue、ResourceShortage、PermissionLimit、OpportunityMissing、MeasurementIssue。
4. `CorrectionStage`：Triggered、EvidenceCollected、Proposed、Validating、Held、Accepted、Rejected、Countered、RolledBack、Expired。
5. `CorrectionChannel`：复用 M42a ImmediateCorrection / SlowConsolidation；不得把两类通道糊成单一“成长事件”。
6. `CorrectionImpact`：CurrentTask、CapabilityDomain、ExperienceRecord、RelationVersion、IdentitySlot；IdentitySlot 未开放生效。
7. `ObservationResult`：Success、Failure、Partial、Uncertain、Rejected、Duplicate；不保存自由文本结果。
8. `PlasticityProfile`：窗口起点/高效区间/衰减曲线/补偿成本/恢复路径，全部为有界整数或封闭 code。

### 4.4 分域映射

1. Goal：ActiveGoal 引用、GoalKind::Capability 练习目标和目标类矫正；不开放 L6 Goal promotion。
2. Skill：Procedural memory、Learning entry、动作/任务能力样本和迁移观察。
3. Style：LanguageStyle 先验槽与协议版本候选，只作为慢通道候选，不改稳定人格风格。
4. SocialNorm：社会规范候选、Other/SocialMirror 证据引用和申诉链；不形成关系裁决或身份承诺。
5. DefenseStrategy：推诿、过度道歉、隐藏不确定、伪确定性等策略 code 的审计与反例；不写成性格事实。
6. SelfDescription：只保留 M42a 先验槽和未开放身份修订；不写 SelfModel 身份核心。

## 5. 拆分工单

### M42b.1 现状复核与工单冻结

- 复核卷 10、总纲、路线图、M42a closure/handoff 和现有 Rust 代码。
- 冻结 M42b 范围、设计方向、枚举口径、分域映射、非目标和风险回滚。
- 本步只新增本工单文件，不修改 production 代码、测试或配置。
- 非目标：不先写能力注册表、不接线 Runtime、不改 Goal/Learning DTO。

### M42b.2 能力发展注册表纯 schema 与有界内存 ledger

- 新增能力注册表与矫正事件纯 schema（模块名实现时可微调并在 closure 记录），封闭 domain/status/trigger/context/channel/impact/result/plasticity code。
- 定义能力条目、观察样本、矫正事件和回滚链的校验规则：证据槽上限、容量上界、TTL、重复 token、未知 code、越界 bp/ns 拒绝。
- 默认空注册表；纯内存 ledger 支持 submit/hold/reject/counter/rollback/query/restore 方向，序号单调且不能覆盖历史事件。
- 单元测试覆盖六类域、四类触发源、六类情境归因、容量拒绝、坏证据、重复 token、默认空表和确定性重放。
- 非目标：不持久化能力成长曲线，不接入 Runtime 决策，不宣称能力毕业或成熟度。

### M42b.3 矫正生命周期与快慢通道门控

- 在纯 schema 上实现八步生命周期状态迁移：触发、取证、分级、候选、验证、生效、追踪、回滚。
- 按影响范围绑定验证门槛：CurrentTask 可即时通道；CapabilityDomain/ExperienceRecord 走慢通道和重复样本；IdentitySlot 保持未开放。
- 情境归因非 CapabilityGap 时不得进入能力矫正，只能回写对应环境/接口/资源/权限/测量路径 code。
- 单次反例不得自动推翻 Validated 能力；Countered 必须有显式反例证据，RolledBack 必须有旧版本引用和原因 code。
- 单元测试覆盖合法/非法状态迁移、缺证据、过期 TTL、反例链、重复样本、快慢分账和回滚一致性。
- 非目标：不改 SelfModel/OtherModel/SocialMirror 事实账本，不开放价值所有权承诺。

### M42b.4 Runtime 只读聚合与既有账本证据引用接线

- Runtime 从既有 LearningLedger、MemoryHistory、OtherModel、SocialMirrorModel 和 M42a provenance 读取只读引用，生成能力/矫正候选视图。
- 能力条目引用既有 outcome、evidence、procedural memory、behavior evidence 或 social mirror proposition；不复制奖励账本、记忆正文或关系权重为能力结论。
- 矫正候选只能经 Runtime 权威路径进入注册表或既有 provenance；L6/语言解释器/adapter 不能直写注册表或稳定账本。
- 慢通道修正不得自动覆盖已有 SelfModel、OtherModel、SocialMirror、Goal 或 Learning 状态；需要生效时只产生候选/审计引用，具体边界由后续子工单测试锁定。
- 非目标：不升级 Goal/Learning V1 DTO，不新增第四个主状态文件，不执行候选动作，不绕过 ActionGate/WorldBoundary/沙箱二次门。

### M42b.5 可塑性软窗口、纵向观察样本与复发追踪

- 为分域能力条目补充有界可塑性参数：高效区间、衰减配置、补偿成本和恢复路径 code；窗口后只提高成本/验证要求，不永久关闭。
- 保存有界纵向观察样本：时间、能力 token、任务/条件 code、模型/协议/评测集版本、证据引用、结果 code、错误类型、复发/迁移引用。
- 追踪重复失败、反例采纳、旧错误复发和跨任务样本；注册表输出分域样本计数和状态码，不输出全局成熟度或成长总分。
- 单元/集成测试覆盖窗口参数边界、样本容量、复发引用、版本变更重检、单样本不得毕业和双 Runtime 确定性重放。
- 非目标：不实现人类发展阶段表、敏感期硬关闭、长期成长曲线外部评测或真实 LLM 反馈。

### M42b.6 权威禁写、静态边界、持久重放与卷 10 十问测试

- 新增 M42b 集成测试，覆盖注册表空默认、证据/父事件/范围/反例/回滚链、四类触发源、六类情境归因、快慢通道、慢通道复核、重启恢复和双 Runtime replay match。
- 静态扫描锁定能力/矫正/注册表生产模块无 StorePort 直写、Publisher、Self/Other/SocialMirror 写者、ActionGate/WorldBoundary 执行、文件直写、线程、async/HTTP/SDK/third-party token。
- 锁定 `[dependencies]` 为空、端口总数仍为 10、Event Payload 仍为 `[u64;4]`、稳定层无 M41/M42b 原始自然语言文本。
- 卷 10 十问逐项映射到字段、测试或明确“未成立/归 M43/归长期观察”的边界；答不全不得宣称成长与矫正制度成立。
- 非目标：不接真实红队、真实外部评测、真实社交反馈或真实 LLM。

### M42b.7 文档矩阵、全量门禁、Git/CI 与 handoff 收口

- 更新 M2 README、M26 路线图、总纲、组件注册表、M42b closure record 和独立 handoff。
- 文档双标签：工程约束写明能力注册表、矫正事件、情境审计、快慢通道、可塑性软窗口、纵向样本和回滚链已实现到什么范围；脑事实禁区写明未证明人格、自我意识、身份核心、真实成长、成熟度、生物机制或门槛 8。
- 明确 Goal/Learning V1 仍不升级、M43 身份级变更仍需显式门控、卫生/观察指标不能替代长期外部观察。
- 跑 fmt、workspace check、全量单线程测试、workspace all-targets build、`git diff --check`、ci-smoke，记录测试数量、trace hash、commit、CI run、文件路径、回滚方法和下一步。
- 分提交落地、逐提交推送并核验远端 CI success。

## 6. 全局验收口径

1. 每条能力条目和矫正事件必须有来源、版本、证据引用、父事件、适用范围、状态、反例入口和回滚路径；缺一项只能是弱候选或拒绝。
2. 四类触发源必须分账；任一单一来源不得自动宣布真理，多数票也不能掩盖冲突双方证据。
3. 情境归因先于能力判断：非 CapabilityGap 不得进入能力矫正流程。
4. 未验证修订只能在候选区；CurrentTask、CapabilityDomain、ExperienceRecord、RelationVersion、IdentitySlot 的验证门槛递增，IdentitySlot 在 M42b 不生效。
5. 即时纠错与慢速巩固分账；单次反例不得自动推翻 Validated 能力，Countered 必须有显式反例证据。
6. 可塑性是分域软窗口和有界工程参数；窗口后成本升高但不永久关闭，不设全局发展阶段或统一成熟开关。
7. 纵向样本按能力域保存任务、条件、版本、证据、结果、复发和迁移引用；单时点结果不得写成稳定特质。
8. 注册表是只读索引/台账，不成为新决策中枢；Runtime 仍是既有账本唯一内部写入口。
9. 回滚不得物理删除矫正历史；回滚对象在审计链中可追溯，在当前能力视图中按确定性规则排除。
10. 报告只输出分域计数、状态码、样本数、反例/复发/回滚计数和工程风险；不得输出全局成长分、人格分、身份结论或健康布尔。
11. 双 Runtime 同脚本重放必须在能力条目、矫正事件、样本、引用视图、stats、audit 数值和持久字符串上一致；易失候选长度重启后归零属于预期。
12. Event Payload 仍为 `[u64;4]`，端口总数仍为 10，依赖仍无第三方 crate；不新增网络、异步、线程、SDK、账号或真实 LLM。
13. 稳定层不得保存原始自然语言文本；能力名、任务名、条件和反馈只能是数值 token、枚举、指纹和 ID 引用。
14. 卷 10 十问逐项给证据；敏感期补偿、关系反馈长期申诉、完整成长曲线和门槛 8 若答不全，必须明确保持未成立。

## 7. 明确不做

- 不接真实 LLM、HTTP、SDK、API key、账号、网络服务、向量库、embedding 或外部评测平台；
- 不新增端口、Publisher 权限、异步 worker、线程、wall-clock sleep、全局模型单例、第三方依赖或第四个主状态文件；
- 不开放 L6/语言解释器/adapter 直写 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 或能力注册表；
- 不开放 Goal/Action/SelfRevision promotion，不执行候选动作，不绕过 ActionGate、WorldBoundary 或沙箱二次门；
- 不升级 Goal/Learning V1 DTO，不引入跨文件分布式事务；
- 不把防御策略、社会规范或自我描述候选写成稳定价值、性格事实或身份核心；
- 不实现 M43 的外部规范内化、价值所有权、身份级自我承诺、身份连续性、动态价值账本或自传版本链；
- 不实现人类发展阶段表、敏感期硬关闭、真实成长曲线、长期关系观察或外部成熟度评测；
- 不把单次成功/失败、source/confidence/命中率/学习 EMA 当成真理裁决或能力毕业依据；
- 不宣称人格、自我意识、真实情绪、读心、关系历史定论、他者模型定论、身份核心、真实生物机制或门槛 8 成立。

## 8. 风险与回滚

1. **风险：能力注册表变成新上帝模块。** 控制方式是只做只读索引和 Runtime 权威候选，静态扫描禁止叶子模块引用存储实现；若接线后出现写者耦合，回退纯 schema 提交并保留既有账本。
2. **风险：把环境/资源/权限问题误判成能力缺陷。** 控制方式是六类情境归因前置门控，非 CapabilityGap 不得进入能力矫正；测试覆盖接口、资源、权限、机会和测量拒绝路径。
3. **风险：单次反例或单条批评过度矫正稳定能力。** 控制方式是生命周期状态门控、慢通道重复样本、显式反例证据和回滚链；Validated 能力不能被单事件自动推翻。
4. **风险：成长指标被误读成心理成熟度。** 控制方式是字段只描述工程样本/失败/复发/回滚，报告无总分、无健康布尔、无人格标签；文档和十问显式标注脑事实禁区。
5. **风险：可塑性参数被误写成人类发展阶段。** 控制方式是参数只作为有界工程预算/调度提示，分域独立，不设全局阶段表，窗口后不永久关闭。
6. **风险：矫正证据缺少持久重放或回滚点。** 控制方式是复用 M42a provenance 链、序号水位、回滚引用和双 Runtime replay match；故障注入测试保证失败不覆盖旧账本。
7. **风险：M42b 越界进入 M43 身份承诺。** 控制方式是 IdentitySlot 只保留未开放枚举，SelfDescription/SocialNorm/DefenseStrategy 只能产生候选证据；身份级认可、拒绝和连续性必须留 M43。
8. **回滚策略：** M42b.2–M42b.6 独立提交。若 Runtime 接线或持久化稳定性无法证明，保留纯 schema/内存 ledger 提交并回退接线；若 V4 扩展破坏既有 M42a 迁移和 replay，回滚到 M42a HEAD `822b9398141f3308fb219e5389d13d780e33551b`，不带故障进入 M43。

## 9. M42b.1 基线证据

- M42a 文档收口 HEAD：`822b9398141f3308fb219e5389d13d780e33551b`
- M42a 文档收口 CI：run `47337795423`，结论 success
- M42a 全量门禁：506 passed / 0 failed / 0 ignored
- `fasti-core` lib：271 passed
- M42a 集成测试：`m42a_stable_provenance_tests.rs` 10 passed
- ci-smoke trace hash：`10618009838705198424`，`passed=true`
- 本机 clippy 组件缺失；本地不能宣称 clippy 通过，远端 CI 成功状态按 M42a 基线保留。
- 当前工作树预期干净；M42b.1 只新增本工单文件，不修改 production 代码。
- M42a handoff：`/home/user/Doubao/chats/3845398006262272/M42a-HANDOFF-2026-12-04.md`
- M42a closure record：`/home/user/fasti-redesign-docs/prototype/m2/docs/M42a-CLOSURE-2026-12-04.md`
