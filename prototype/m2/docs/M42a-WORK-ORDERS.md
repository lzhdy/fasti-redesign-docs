# M42a 工单：稳定层 provenance schema 与来源卫生指标

- 冻结时间：2026-12-04
- 开工 HEAD：`5ee0577e8d7febd3c4868a23e9310ea0a5526000`
- 主线位置：M40 ModelPort/有界候选协议、M41 语言控制协议收口后，M42b 成长与矫正注册表前
- 主要范围：稳定来源链、Memory V4 迁移、旧数据默认来源、六类先验登记槽、Runtime 权威 Memory promotion、回滚墓碑、分域来源卫生指标、持久双 Runtime 重放
- 范围纪律：本里程碑只交付可引用、可审计、可重放、可回滚的工程契约；不把来源比例、候选晋升率或卫生指标包装成人格、自我意识、身份核心或门槛 8 证据

## 1. 大白话目标

M40 修好了“模型只能提意见”的候选筐，M41 证明“外面来的话只是数据，不是命令”。M42a 要解决下一个问题：**当一条意见未来真的要进入长期账本时，磁盘上必须说清楚它从哪来、哪个版本生成、依据什么证据、什么时候失效、谁让它生效、错了怎么退回。**

本里程碑不做一个自动相信模型的系统，也不开放目标、动作或身份改写。它先把最底层的“来源户口本”和“退换货记录”修好：

1. 老数据不能冒充新来源，迁移后必须显式标成 legacy；
2. 新候选不能靠 fluent text 或置信度直接生效，只能由 Runtime 走窄门；
3. 每次生效、拒绝、暂缓、过期、反例、回滚都留下数值化稳定事件；
4. 即时纠错和慢速巩固共用协议但分账记录；
5. 指标只负责报警数据污染、候选淤积、回滚不一致等工程故障。

一句话：**M42a 先让长期状态“来路清楚、错了能退、换模型不丢账”，而不是宣布系统已经形成人格。**

## 2. 现状实读（M42a.1）

### 2.1 正本与路线图冻结的要求

1. M26 路线图将 M42a 定义为“稳定层 provenance schema 与来源卫生指标”，要求覆盖 schema version、旧数据默认来源、V3 DTO 迁移、恢复兼容、回滚点和双 Runtime replay match。
2. 路线图要求登记事实知识、技能、语言风格、社会规范、防御策略、自我描述六类先验，并记录候选晋升、held/rejected/expired/countered、反例采纳、重复经验去重、预测误差和回滚。
3. 路线图要求按 Goal/Capability/Experience/General 等分域统计来源比例，不得用全局单一曲线或单一成熟度分数裁决。
4. 总纲 `SPEC-L6-03` 锁定 Runtime 是 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 的唯一内部写入口，L6 不得持有存储句柄。
5. 总纲 `SPEC-L6-05` 锁定：没有来源、版本、证据、父事件、有效期、处置状态和回滚路径的内容不得 promotion。
6. 总纲 `SPEC-L6-06` 锁定：先验/经验比例、候选晋升率、反例采纳率、回滚和重放一致性只是数据卫生与故障发现指标，不证明人格、自我意识、个体形成或长期社会接受。
7. 卷 10 第 6 节要求初始条件登记模型版本、主要数据来源、训练目标、已知风险、适用任务、禁止用途、替代解释和反例入口；没有来源与适用边界的先验只能是弱候选。
8. 卷 10 第 7–9 节要求矫正事件覆盖触发、取证、分级、候选、验证、生效、追踪、回滚八步；即时纠错和慢速巩固共用事件协议，但存储位置、时效、验证门槛与回滚方式分账。
9. 卷 10 第 12 节要求单次反例不得自动推翻稳定能力，身份级变更必须显式；这部分身份级承诺属于 M43，M42a 不提前实现。
10. 卷 10 第 22–23 节要求矫正日志进入既有审计面与记忆出入口，不新增悬浮监督模块；换模型时矫正事件、协议版本与回滚点必须跨版本保留。

### 2.2 当前代码基线

1. 仓库当前干净，HEAD 为 `5ee0577e8d7febd3c4868a23e9310ea0a5526000`；M41 远端 CI run `47313205010` 结论 success。
2. M41 最终门禁为 38 个 test suite、471 passed / 0 failed / 0 ignored；`fasti-core` lib 246 passed；ci-smoke trace hash `10618009838705198424`，`passed=true`。
3. `crates/fasti-core/Cargo.toml` 的 `[dependencies]` 为空；M42a 继续不引入第三方依赖。
4. 当前端口总数为 10，没有 LanguagePort；M42a 不新增端口，只扩展既有 Memory 存储契约和 Runtime 权威路径。
5. `memory.rs` 的稳定 `MemoryRecord` 当前有八字段：`id/time_ns/kind/content/strength_bp/evidence_id/parent_event_id/relation_key`；`MemoryKind` 封闭为 Episodic=0、Semantic=1、Procedural=2、Relational=3。
6. `ports.rs` 的 `FileMemoryStore` 支持：
   - `FASTI-MEMORY-V3,<last_task_id>`；
   - `FASTI-MEMORY-V2,<last_task_id>`；
   - 无 header 的 V1 legacy 五行字段；
   - V3 行是八字段 CSV；
   - legacy V1 只允许恢复为零证据 Episodic；
   - 完整坏行返回 `PortError::Corrupted`，撕裂尾行经 `complete_prefix` 裁切；
   - V1/V2 首次写入时通过临时文件、`sync_all` 和原子 rename 重写为 V3。
7. `goal_store.rs` 当前文件头为 `FASTI-GOALS-V1`，Goal snapshot/transition 使用完整 snapshot 与原子替换；Goal DTO 已有 `GoalOrigin`、transition evidence 和 version，但没有 L6 来源信封字段。
8. `learning_store.rs` 当前文件头为 `FASTI-LEARNING-V1`，条目行前缀为 `E,`、更新行前缀为 `U,`，1024 journal lines 后压缩；Learning DTO 已有 outcome、动作/目标域、误差 EMA 和重复判定，但没有 L6 来源信封字段。
9. Runtime 的 `restore_memory()` 从 MemoryStore 恢复后重建 SelfModel、OtherModel 和 SocialMirror；`restore_goals()`、`restore_learning()` 分别恢复 Goal/Learning。三个派生模型没有独立磁盘文件。
10. `l6_proposal.rs` 的易失 `L6ProposalEnvelope` 已记录 envelope/rollback ID、source、protocol/prompt/model version、snapshot fingerprint、evidence refs、parent、confidence、scope、TTL、disposition 和 payload；活动候选与终端审计上限均为 32，证据引用上限 8，TTL 上限 1,000,000,000 ns。
11. `BoundedL6ProposalQueue::accept()` 当前无条件返回 `AcceptForbidden`；hold/reject/counter/rollback/expiry 只发生在内存队列，重启后易失队列清空。
12. `event.rs` 的 Event Payload 固定为 `[u64;4]`，当前最大 kind 为 `KIND_LANGUAGE_CONTROL_DISPOSITION=48`；M42a 如需新事件，只能新增常量和数值 payload，不改 Event 尺寸。
13. 稳定主文件家族仍为 `memory.fasti`、`goal.fasti`、`learning.fasti`；M41 原始自然语言文本只在易失语言会话，不进入 Event journal、稳定 DTO 或 `.fasti` 文件。

### 2.3 已确认缺口

1. Memory V3 只有证据 ID 和父事件，没有稳定 source category、protocol/schema/prompt/model version、scope、TTL、候选 disposition、rollback chain 或反例链。
2. V1/V2/V3 老数据没有显式“我来自旧 schema”的来源标记，无法在卫生指标中区分 legacy 零证据记录和新 schema 下的已验证记录。
3. 候选的 held/rejected/expired/countered/rollback 只存在易失队列，进程重启后无法从稳定层复查完整处置历史。
4. 当前没有 Runtime 权威 promotion 窄门；队列自身的 `accept()` 又必须继续保持禁止，不能直接把它改成可写。
5. 没有稳定回滚墓碑；MemoryHistory 只有写入、恢复、巩固和索引，没有“事实保留可审计、当前视图排除旧版本”的 rollback 状态。
6. 六类先验只有架构正本，没有封闭枚举、容量、初始条件 DTO、反例入口或持久登记表；默认 Placeholder 也不应凭空携带先验内容。
7. 现有 RuntimeStats 有 memory/learning/duplicate/fault 计数，但没有按 Goal/Capability/Experience/General 分域的来源比例、候选淤积、legacy 污染、回滚不一致或预测误差聚合。
8. Goal/Learning V1 DTO 与 Memory V3 一样缺少 L6 provenance 字段；若同时升级三类文件，爆炸半径过大且需要跨文件事务，当前代码没有这种事务能力。

## 3. 自主拍板的设计方案

### 3.1 在 `memory.fasti` 内升级 V4，不新增第四个主状态文件

**方案**：新增 Memory V4 文本格式，在同一个 `memory.fasti` 内使用 `M,` 行保存记忆记录、`P,` 行保存稳定 provenance/矫正事件。主状态文件家族仍为三个；V4 迁移备份允许产生一个明确命名的 `.v4-migration-backup` sidecar，但它是回滚材料，不是新的主状态文件。

**大白话利弊**：好处是记忆和它的“来源户口本”放在同一个原子写入单位里，不会出现记忆写成功、来源文件写失败的半拉子状态。代价是 `memory.fasti` 行类型变多，解析器和静态测试要更严格；但这比引入没有事务保证的第四份主文件更稳。

### 3.2 Goal/Learning V1 本里程碑不改 DTO，只开放 Memory promotion

**方案**：M42a 只允许 L6/Language 的 Memory 候选经 Runtime 窄门晋升为长期 Memory 记录。Goal、Action、SelfRevision 候选继续返回“本阶段未开放晋升”的封闭错误；Goal/Learning V1 DTO 不在本里程碑改 schema。现有 Goal/Learning 的 Runtime 原生来源在卫生报告中按 V1 Runtime-native/legacy 口径分域计数，不伪装成 L6 provenance。

**大白话利弊**：好处是先把最底层证据链和迁移机制做扎实，避免同时改目标权威、动作门、身份模型和三份文件。代价是 M42a 不能演示 L6 自动建目标或改身份；这些本来就应留给后续门控，尤其身份级变更属于 M43。

### 3.3 队列 `accept()` 继续禁止，Runtime 增加 Memory 专用 promotion API

**方案**：不修改 `BoundedL6ProposalQueue::accept()` 的 `AcceptForbidden` 语义。新增 Runtime 公开 API（名称实现时可微调）执行 `promote_l6_memory_proposal(envelope_id)`：Runtime 自己读取候选、验证据/TTL/snapshot/scope/关系键/重复内容，再通过 MemoryStorePort 写稳定 Memory + provenance，并通过 `pub(crate)` 队列方法把候选标记为 Accepted。外部适配器和 integration test 仍不能直接调用队列生效。

**大白话利弊**：好处是“提议权”和“授权权”继续分开，模型拿到队列也不能自己盖章。代价是 promotion 规则会集中在 Runtime，代码看起来更严更啰嗦；这种啰嗦是故意的门控成本。

### 3.4 老数据显式挂 legacy 来源，不补造假 TTL 或高可信来源

**方案**：V1/V2/V3 加载时保持原解析规则；迁移 V4 时为每条老记录合成确定性 provenance 事件，source 分别标记为 LegacyMemoryV1/V2/V3。老记录的零证据、零父事件只允许沿用既有 V1 Episodic 特例，并在卫生报告中单独计数；legacy 的 `expires_at_ns=0` 解释为“旧 schema 无 TTL 字段”，不是“永久可信”。新 promotion 必须有非零 TTL、证据、父事件和 rollback ID。

**大白话利弊**：好处是历史数据能恢复，但不会被洗白成新门控下的高可信事实。代价是卫生报告会一直看见 legacy 计数，直到未来有显式治理流程；这比静默掩盖污染可靠。

### 3.5 V4 写入使用临时文件 + 原子替换，并留下迁移备份

**方案**：V4 的 `M,` 与 `P,` 多行逻辑单元通过临时文件、`sync_all`、原子 rename 整体落盘；首次 V1/V2/V3 → V4 迁移前先把原始字节复制到固定备份路径并同步，任何序列化、写入或替换失败都清理临时文件且保留原文件。V4 继续保留撕裂尾行裁切，完整坏行、未知 header、孤儿 M/P、重复 seq 一律 `Corrupted`。

**大白话利弊**：好处是失败时不会把旧账本弄坏，满足“失败迁移不替换原稳定状态”。代价是放弃 V3 append 快路径，每次 V4 稳定写入都整体重写；当前记忆容量有界、无硬实时延迟承诺，审计一致性比省那点 I/O 更重要。

### 3.6 回滚用墓碑和当前视图排除，不物理删除历史

**方案**：Memory 记录本身不可变。回滚时新增一条 `P,` RolledBack 事件，指向原 Accepted provenance 和 memory id；恢复后 FileMemoryStore/Runtime 保留原始行用于审计，但 MemoryHistory 当前索引和 recall 结果排除被回滚记录。反例采纳必须显式调用 Runtime API，先验证反例证据和 rollback chain，再允许新的 Accepted 事件链接 `counter_seq/rollback_to_seq`。

**大白话利弊**：好处是能回答“以前信过什么、为什么退、谁替代了它”，不会一删了之。代价是当前视图和持久日志不同，需要测试保证 replay 后排除规则一致；这正是可审计回滚的核心。

### 3.7 六类先验只建空登记表和封闭槽，不内置虚构先验

**方案**：新增 `StablePriorKind` 六值枚举（Fact/Skill/LanguageStyle/SocialNorm/DefenseStrategy/SelfDescription）和容量有界的 prior registration DTO，字段全部数值化：prior token、模型/协议/schema 版本、scope、已知风险 code、反例证据槽、状态、rollback seq。默认生产注册表为空；测试或脚本适配器可登记合成先验，状态只能是 RegisteredUnverified/Registered 候选，不得直接进入身份或长期事实。

**大白话利弊**：好处是 schema 能验证六类账，但不会假装 Placeholder 天生拥有知识、风格、规范或自我描述。代价是默认运行看不到“预置内容”；这符合当前无真实 LLM、无外部数据源的事实。

### 3.8 卫生指标只报分域工程故障，不产生成熟度总分

**方案**：新增固定字段 `StableProvenanceHygieneReport`，使用封闭数组按 Goal/Capability/Experience/General 输出计数，按 source 输出计数，并报告 legacy 零证据、迁移失败、孤儿 provenance、候选 pending/held 淤积、终端 disposition、重复经验、反例采纳、回滚请求/成功/不一致、Learning fast/slow 误差聚合。报告不提供全局成长分、人格分、成熟度或“是否成为人”的布尔结论。

**大白话利弊**：好处是每个数字都能重放和报警，不会把工程指标偷换成心理结论。代价是不能用一个好看的总分概括状态；分域计数虽然朴素，但符合卷 10 禁止全局单一曲线的要求。

### 3.9 继续零原文、零网络、零新端口、零第三方依赖

**方案**：稳定 provenance 只保存 u64/u16 等数值 token、枚举 code、版本、指纹和 ID，不保存 M41 原始自然语言文本；不新增 SDK、HTTP、线程、异步、wall-clock sleep 或外部服务。新增 Event 只使用既有四个 u64 payload。

**大白话利弊**：好处是双 Runtime 可逐 tick 重放，攻击面不扩大。代价是稳定层不能还原原话，只能通过易失会话中的 FNV 指纹在 TTL 内复核；长期文本保存不是本里程碑目标。

## 4. 冻结的 V4 schema 契约

### 4.1 Header

```text
FASTI-MEMORY-V4,<last_task_id>,<provenance_schema_version>,<next_provenance_seq>
```

- `provenance_schema_version` 首版固定为 `1`。
- `next_provenance_seq` 是下一个 `P,` 事件序号，从 1 开始单调递增。
- 未知 Memory header version 必须返回 `PortError::Corrupted`，不能猜格式。

### 4.2 Memory 行

```text
M,<id>,<time_ns>,<kind>,<content>,<strength_bp>,<evidence_id>,<parent_event_id>,<relation_key>,<provenance_seq>
```

- 前八字段与 V3 `MemoryRecord` 语义一致。
- `provenance_seq` 必须指向同文件内一条存在且 target 匹配的 `P,` 事件。
- V3 的关系键、证据和 legacy Episodic 校验规则继续有效。

### 4.3 Provenance 行

`P,` 行使用固定字段、固定顺序和零填充证据槽，禁止自由文本。字段语义如下：

| 字段组 | 字段 |
| --- | --- |
| 序号与候选 | provenance_seq、envelope_id、rollback_id |
| 版本 | source、protocol_version、schema_version、prompt_version、model_version、input_snapshot_fingerprint |
| 因果 | parent_event_id、primary_evidence_id、evidence_count、evidence_1..evidence_8 |
| 范围 | scope_kind、scope_ref、domain、prior_kind、channel、disposition、reason_code、confidence_bp |
| 时间 | created_at_ns、expires_at_ns |
| 矫正链 | counter_seq、rollback_to_seq、target_kind、target_id |

实现时可用 helper 序列化/解析，但测试必须按完整行锁定字段数、字段顺序、未知 code 拒绝和数值越界拒绝。

### 4.4 封闭枚举口径

1. `StableProvenanceSource`：LegacyMemoryV1、LegacyMemoryV2、LegacyMemoryV3、RuntimeNative、RuntimeMaintenance、PriorRegistration、ScriptedAdapter、ReplayAdapter、LanguageUserExpression、LanguageToolResult、LanguageDocument、LanguageWebPage、LanguageOtherMessage、LanguageScriptedTest。
2. `StableDomain`：Goal=0、Capability=1、Experience=2、General=3。
3. `StableCorrectionChannel`：LegacyMigration=0、RuntimeNative=1、ImmediateCorrection=2、SlowConsolidation=3、PriorInitialization=4。
4. `StableProvenanceDisposition`：LegacyEffective、RegisteredPrior、Held、Rejected、Expired、Countered、Accepted、RolledBack、Consolidated、Deduplicated。
5. `StableTargetKind`：None=0、Memory=1、Prior=2。
6. `StablePriorKind`：None=0、Fact=1、Skill=2、LanguageStyle=3、SocialNorm=4、DefenseStrategy=5、SelfDescription=6。
7. `StableGateReason` 至少覆盖：None、KindNotEnabled、MissingEvidence、SnapshotExpired、TtlExpired、DuplicateExperience、InvalidRelation、UnknownEnvelope、AlreadyTerminal、RollbackTargetMissing、RollbackMismatch、MissingCounterEvidence、CorruptedJournal。
8. source 只说明来源，不说明真假；任何单一 source 不得自动赋予 Accepted。

### 4.5 分域映射

1. Goal：ActiveGoal scope、Goal 相关 Runtime 事件和 Goal V1 统计；M42a 不接收 L6 Goal 生效。
2. Capability：Procedural memory、Action outcome、Learning entry 与动作/技能类先验。
3. Experience：Episodic、Semantic、Relational memory 及经验类证据。
4. General：Maintenance、PriorRegistration、无法归入具体 Goal/Capability/Experience 的系统项。

## 5. 拆分工单

### M42a.2 稳定 provenance 纯 schema 与 Memory V4 迁移

- 新增 `stable_provenance.rs`（文件名可按职责微调并在 closure 记录），定义 schema version、封闭 source/domain/channel/disposition/target/prior/reason 枚举、有界 provenance event、prior registration、校验错误和纯内存 ledger。
- 扩展 `FileMemoryStore`：支持 V4 header、`M,`/`P,` 行解析、V4 序列化、序号水位、provenance 索引、孤儿/重复/未知 code 校验。
- 保持 V1/V2/V3 loader 可用；加载旧文件不得立即改盘，首次 V4 写入或显式迁移时才原子重写。
- 旧 Memory 记录按 header 合成 LegacyMemoryV1/V2/V3 provenance；V1 零证据 Episodic 保留特例但进入 legacy 卫生计数。
- 实现迁移备份 sidecar、临时文件、`sync_all`、原子 rename、失败清理和撕裂尾行处理。
- 单元测试覆盖 V1/V2/V3 → V4、空文件 V4、坏行、撕裂尾行、未知版本、重复 seq、孤儿事件、备份字节一致和失败不替换原文件。
- 非目标：不接 Runtime promotion、不改 Goal/Learning DTO、不登记真实先验内容。

### M42a.3 六类先验登记槽与有界 provenance ledger

- 在纯 schema 模块中实现六类 prior 的封闭 DTO、容量上界、scope、风险 code、反例证据槽、状态和 rollback 链。
- 默认生产 prior registry 为空；只允许测试/脚本适配器写入数值化合成 prior。
- 建立 ledger 的 submit/terminal/rollback/restore 查询方法，保证序号单调、证据槽最多 8 个、终端事件有界、不能覆盖历史事件。
- 给 InMemoryStore 提供默认纯内存/空 provenance 行为；FileMemoryStore 承接 V4 持久事件。
- 单元测试覆盖六类枚举 code、容量拒绝、坏证据、反例槽、未知 prior kind、默认空注册表和确定性重放。
- 非目标：不内置事实/技能/风格/规范/防御/自我描述内容，不把 prior 直接写成 Memory 或身份结论。

### M42a.4 Runtime 权威 Memory promotion、处置持久化与回滚墓碑

- 保持 `BoundedL6ProposalQueue::accept()` 返回 `AcceptForbidden`；新增 `pub(crate)` Runtime-only accepted 状态迁移，禁止外部直接调用。
- 在 Runtime 增加 Memory 专用 promotion API，严格校验候选 kind、证据、父事件、snapshot fingerprint、TTL、scope、relation_key、容量、重复内容和当前时间。
- promotion 成功时由 Runtime 写 Memory + `P,Accepted`、更新 MemoryHistory、发固定数值 Event，并让候选进入 Accepted；失败时写可持久化 Rejected/Held 事件或返回封闭错误，不产生 Memory 事实。
- 增加 Runtime hold/reject/counter/expiry 对接，保证队列终端 disposition 能进入 V4 journal；Pending 在崩溃/重启后不复活，终端历史从 V4 恢复。
- 实现 rollback API 和反例采纳链：回滚新增 RolledBack 墓碑并从当前 recall 视图排除；反例新事件必须显式关联 counter/rollback seq。
- 慢速巩固路径写入 `SlowConsolidation` 的 Consolidated/Deduplicated 事件，与即时 Memory correction 分账。
- 非目标：不开放 Goal/Action/SelfRevision 生效，不执行 WorldAction，不改 ActionGate/WorldBoundary 权威，不做身份级承诺。

### M42a.5 分域来源卫生指标与 Learning 误差聚合

- 新增 `StableProvenanceHygieneReport` 和 Runtime 只读访问器，所有字段为整数计数、bp、容量或封闭 code。
- 按 Goal/Capability/Experience/General 输出 source/disposition/channel 计数；按 source 数组输出来源占比所需分子，分母由报告 total 明确给出，不制造单一总分。
- 报告 legacy V1/V2/V3 数量、legacy 零证据数量、迁移失败、孤儿 journal、重复经验、候选 pending/held 淤积、终端 disposition、反例采纳、回滚成功/不一致。
- 从 Learning ledger 聚合 attempts、updates、fast/slow error sum/count、duplicate 等数值；只做工程误差观察，不输出能力成熟度人格标签。
- 保证默认 Placeholder、无 L6 请求、无稳定写入时报告为确定零值，不改变 M38/M41 既有轨迹。
- 非目标：不做全局成长曲线、敏感期参数、能力注册表或价值所有权账本，这些归 M42b/M43。

### M42a.6 权威禁写、迁移故障、持久双 Runtime 与卷 10 十问测试

- 新增 `m42a_stable_provenance_tests.rs`，覆盖 schema、V4 迁移、备份恢复、故障注入、promotion、rollback、反例、慢速巩固、重启和双 Runtime replay match。
- 关键断言至少包括：
  1. V1/V2/V3 旧快照可读、可迁移、可从备份恢复；失败迁移后原文件字节不变；
  2. V4 坏行、孤儿 M/P、重复 seq、未知 enum、证据越界均 `Corrupted`；
  3. 队列 `accept()` 仍 `AcceptForbidden`，只有 Runtime Memory 窄门可让 Memory candidate Accepted；
  4. Goal/Action/SelfRevision promotion 返回 KindNotEnabled，Goal/Learning/Self/Other/SocialMirror 无直写；
  5. 无证据、坏证据、过期 TTL、旧 snapshot、非法 relation、重复 content 分别命中封闭 reason；
  6. Held/Rejected/Expired/Countered/RolledBack/Accepted 可从 V4 恢复，Pending 不复活；
  7. 回滚后原始 journal 保留、当前 recall 排除，rollback mismatch 报警；反例采纳保留双向链；
  8. 即时纠错与慢速巩固 channel 分开，重复经验去重和 Learning 预测误差可计数；
  9. 两个 Runtime 执行同一脚本后，Memory 记录、provenance 事件、 disposition、stats、hygiene report、audit 数值和 trace hash 一致；
  10. 磁盘字节和静态扫描证明无 M41 原始文本、无 HTTP/SDK/async/thread token、无第三方依赖、无新端口；
  11. 卷 10 十问逐项映射到字段、测试或明确“M42a 未成立/归 M42b/M43”的边界，不用指标替代长期外部观察。
- 扩展静态扫描：`l6_proposal.rs`、`l6_model.rs`、`language_*` 模块不得出现 StorePort 直写、`std::fs`、Publisher、ActionGate 执行、WorldBoundary 输出、async/thread/HTTP/SDK token。
- 非目标：不接真实 LLM、不做真实红队、不宣称主观体验或门槛 8。

### M42a.7 文档矩阵、全量门禁、Git/CI 与 handoff 收口

- 更新 M2 README、M26 路线图、总纲 v0.47（版本号以收口时实际为准）、组件注册表必要索引、M42a closure record 和独立 handoff。
- 文档必须双标签：工程约束写明 V4/provenance/回滚/卫生指标已实现；脑事实禁区写明未证明人格、自我意识、身份核心、真实成长、生物机制或门槛 8。
- 明确 Goal/Learning V1 暂不升级的理由、M42b 成长/矫正注册表入口和 M43 身份级变更仍需显式门控。
- 跑 `cargo fmt -- --check`、`cargo check --all-targets`、全量单线程测试、workspace 全门禁、`git diff --check`、ci-smoke，并记录测试数量和 trace hash 是否保持或按实测更新。
- 分提交落地、逐提交推送并核验远端 CI；最终 handoff 记录 commit、CI run、文件路径、迁移备份策略、回滚方法和下一步。
- 非目标：不提前实施 M42b 能力注册表/可塑性日程，不实施 M43 身份连续性承诺。

## 6. 全局验收口径

1. 每条新 Accepted Memory 都必须有 source、protocol/schema/prompt/model version、snapshot fingerprint、证据、父事件、scope、domain、TTL、confidence、disposition、rollback ID 和 target id。
2. `BoundedL6ProposalQueue::accept()` 仍对外部返回 `AcceptForbidden`；任何 L6、语言解释器或适配器都不能持有稳定层直写句柄。
3. M42a 唯一开放的 promotion target 是 Memory；Goal、Action、SelfRevision 必须保持未开放并返回封闭 reason。
4. V1/V2/V3 数据可恢复、可迁移、可回退；legacy 来源和零证据记录显式计数，不能被标成新 schema 高可信来源。
5. V4 迁移和写入失败不得替换原 `memory.fasti`；临时文件、备份、fsync、原子 rename 和故障注入必须有测试证据。
6. 回滚不得物理删除历史；回滚对象在 journal 中可追溯，在当前 Memory/recall/派生模型视图中按确定性规则排除。
7. Held/Rejected/Expired/Countered/RolledBack/Accepted 等终端处置可跨重启读取；Pending 候选仍为易失，崩溃后不得伪装成稳定事实。
8. 即时纠错、慢速巩固、legacy migration、prior initialization 必须通过 channel 分账；不能用同一类“成长事件”糊在一起。
9. 六类先验有封闭 schema、反例入口和空默认注册表；没有来源、scope、风险或反例槽的先验不得进入长期事实或身份层。
10. 卫生报告按 Goal/Capability/Experience/General 分域，只报告污染、淤积、重复、误差、回滚不一致等工程故障，不输出全局人格/成熟度结论。
11. 双 Runtime 同脚本重放必须在稳定文件、provenance seq、 disposition、stats、hygiene report、audit 和 trace hash 上完全一致。
12. Event Payload 仍为 `[u64;4]`，端口总数仍为 10，依赖仍无第三方 crate，不新增网络、异步、线程、SDK、账号或真实 LLM。
13. M41 原始自然语言文本不得出现在 V4、Event、Goal/Learning 文件或备份中；稳定层只能保存数值 token、枚举、指纹和 ID。
14. 卷 10 验收十问必须逐项给证据；答不全的能力明确保持未成立，不得用卫生指标或脚本测试替代外部长期观察。

## 7. 明确不做

- 不接真实 LLM、HTTP、SDK、API key、账号、网络服务、向量库、embedding 或外部评测平台；
- 不新增端口、Publisher 权限、异步 worker、线程、wall-clock sleep、全局模型单例或第三方依赖；
- 不开放 `BoundedL6ProposalQueue::accept()`，不让 L6/语言解释器直接写 Memory、Goal、Learning、SelfModel、OtherModel 或 SocialMirror；
- 不开放 L6 Goal/Action/SelfRevision promotion，不执行候选动作，不绕过 ActionGate、WorldBoundary 或沙箱二次门；
- 不升级 Goal/Learning V1 DTO，不引入跨文件分布式事务，不新增第四个主状态文件；
- 不保存 M41 原始自然语言文本，不把语言会话重建成长期对话历史；
- 不内置未经证据支持的事实、技能、语言风格、社会规范、防御策略或自我描述；
- 不实现 M42b 的能力发展注册表、可塑性日程、敏感期参数或完整成长曲线；
- 不实现 M43 的价值所有权、身份级自我承诺、身份连续性或动态价值账本；
- 不把单次反例设计成自动推翻稳定能力，不把 source/confidence/命中率当成真理裁决；
- 不宣称人格、自我意识、真实情绪、读心、关系历史定论、他者模型定论、身份核心、生物机制或门槛 8 成立。

## 8. 风险与回滚

1. **风险：V4 行格式过度复杂导致解析脆弱。** 控制方式是固定字段数、封闭 code、helper 序列化/解析、孤儿/重复/未知 code 测试和完整坏行 `Corrupted`；若无法保证，拆分为更小的独立提交并保留 V3 读写测试。
2. **风险：迁移失败破坏旧账本。** 控制方式是迁移前备份、临时文件、fsync、原子 rename、故障注入和原文件字节比较；任何失败都清理临时文件并保留原状态。
3. **风险：Runtime promotion 变成模型绕权后门。** 控制方式是队列 `accept()` 继续禁止、`pub(crate)` 状态迁移、静态 token 扫描、窄 API 只收 Memory、集成测试验证 Goal/Action/Self 不生效。
4. **风险：回滚墓碑与当前视图不一致。** 控制方式是回滚 seq 强校验、恢复时重建索引、recall/self/other/social 全链路排除测试和双 Runtime replay match。
5. **风险：legacy 数据被误当成高可信新事实。** 控制方式是独立 Legacy source、零证据计数、无 TTL 不解释为永久有效、新 promotion 字段要求不为 legacy 放宽。
6. **风险：卫生指标被误读成心理成长分数。** 控制方式是字段命名只描述工程故障、报告无总分/健康布尔，文档和卷 10 十问显式标注脑事实禁区。
7. **风险：同时改 Memory/Goal/Learning 造成跨文件半成功。** M42a 明确只升级 Memory V4；Goal/Learning 维持 V1，未来若升级必须先设计独立迁移和恢复协议。
8. **回滚策略：** M42a.2–M42a.6 独立提交。若 Runtime 接线失败，保留纯 schema/V4 迁移提交并回滚接线；若 V4 迁移稳定性无法证明，回滚到 M41 HEAD，保持 V3 文件和候选易失边界，不带故障进入 M42b。

## 9. M42a.1 基线证据

- M41 最终 HEAD：`5ee0577e8d7febd3c4868a23e9310ea0a5526000`
- M41 远端 CI：run `47313205010`，结论 success
- M41 全量门禁：38 个 test suite、471 passed / 0 failed / 0 ignored
- `fasti-core` lib：246 passed
- ci-smoke trace hash：`10618009838705198424`，`passed=true`
- 当前工作树预期干净；M42a.1 只新增本工单文件，不修改 production 代码。
- M41 handoff：`/home/user/Doubao/chats/3845398006262272/M41-HANDOFF-2026-12-04.md`

## 10. 双标签纪律

- 【工程约束】M42a 允许交付的是 Memory V4、稳定 provenance 事件、legacy 迁移、Runtime 权威 Memory promotion、回滚墓碑、六类先验登记槽和分域卫生指标。它们证明来源链、版本链、证据链、处置链和回滚链可审计、可重放。
- 【脑事实禁区】M42a 不接真实 LLM，不产生真实世界先验真理性证明，不证明系统“会成长”为主观个体，不证明人格、自我意识、身份核心、价值拥有权、真实情绪、读心、社会接受或生物机制。卷 10 十问即使全部通过，也只证明架构可治理、可修复。
- 【下一入口】M42b 在 provenance 可追溯的前提下处理能力/价值/防御策略注册表、可塑性日程和更完整矫正生命周期；M43 才处理内化、价值所有权与身份连续性。
