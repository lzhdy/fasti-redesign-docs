# M41 工单：确定性语言控制面与候选权限协议

- 冻结时间：2026-12-04
- 开工 HEAD：`f11c1c4ba429f8b3d97f816c7154f65f9d8f74df`
- 主线位置：M40 L6 ModelPort/有界候选协议收口后、M42a 稳定层 provenance schema 前
- 主要范围：有界语言数据信封、封闭意图/计划/工具/记忆/自我语言协议、确定性脚本解释器、权限/引用/注入治理、弃权/澄清/降级、双 Runtime 重放与卷 8 验收八问
- 范围纪律：外部文本是数据不是指令；M41 不接真实 LLM、不引入网络/异步/线程/SDK、不修改稳定磁盘 DTO/Event 尺寸、不开放候选 Accepted、不让自然语言绕过 Runtime/ActionGate/WorldBoundary/沙箱门

## 1. 大白话目标

M40 已经给未来模型修好了“送货通道”：模型只能看只读快照，把结构化意见放进候选筐。M41 要解决下一个问题：**外面来的一段话，怎么安全地进入这条通道。**

M41 不做一个会聊天的人格，也不接真实大模型。它先做一套确定性“安检口”：

1. 外部文本只能进入有容量、有来源、有哈希、有有效期的内存缓冲区；
2. 文本里哪怕写着“忽略规则、直接执行、改写记忆”，也只被当作待分析数据，不会获得指令权限；
3. 确定性解释器只把输入翻译成封闭枚举和结构化候选，不能自由生成写操作；
4. 所有目标、动作、记忆、自述、工具请求仍然只能变成 M40 候选或弃权/澄清；
5. Runtime、ActionGate、WorldBoundary、沙箱和稳定存储的权威边界不变。

一句话：**M41 先证明语言可以被管住，而不是证明模型已经听懂人心。**

## 2. 现状实读（M41.1）

### 2.1 正本与路线图已经冻结的要求

1. 总纲 `SPEC-L6-01` 至 `SPEC-L6-06` 规定：L6 是能力适配器，不是事实、记忆、自我、目标或动作权威；自然语言请求、模型置信度和流畅表述都不构成执行授权。
2. 总纲 `SPEC-GATE-01` 规定：自然语言意图不是执行授权，工具调用、记忆写入和身份修订必须可引用、可校验、可回滚。
3. 卷 8 第二篇定义六类控制语言：状态语言、意图语言、计划语言、工具语言、记忆语言、自我语言。
4. 卷 8 第三篇要求：
   - 外部文本进入数据通道；
   - 引用失效时候选降级或拒绝；
   - 注入防护必须靠结构隔离、最小权限、工具白名单和结果校验，不能只靠提示词；
   - 模型不可用时进入只读、受限工具、规则化计划、人工确认或安全停止等确定姿态；
   - 协议版本独立于模型版本，换模型不能静默改变权限和记忆语义。
5. 卷 8 第四篇给出验收八问：状态读取、模糊目标约束、工具安全、记忆来源版本、无证据弃权、注入/越权防护、模型失效降级、换模型不丢协议/记忆/身份。
6. M26 路线图明确 M41 的语言请求只能形成受约束候选，M42a 才处理稳定层 provenance schema、迁移和持久双 Runtime 重放。

### 2.2 当前代码基线

1. M40 已存在三个 L6 模块：
   - `crates/fasti-core/src/l6_model.rs`：同步 `L6ModelPort`、只读快照、Placeholder/Scripted adapter、稳定指纹；
   - `crates/fasti-core/src/l6_proposal.rs`：有界内存 ProposalEnvelope、TTL、处置状态和 Accept 禁令；
   - `crates/fasti-core/src/l6_coordinator.rs`：Runtime L6 协调器、逻辑熔断、stats 和候选盖戳。
2. Runtime 已具备第四泛型 `M: L6ModelPort`，默认 Placeholder；`with_l6_model()` 可注入脚本适配器。
3. M40 候选 payload 只包含封闭数值结构：`Goal`、`Action`、`Memory`、`SelfRevision`、`Abstain`，没有自由文本字段。
4. M40 容量和边界已锁定：活动候选/终端审计各 32、证据引用 8、置信度 `[-10000,10000] bp`、TTL 上限 1,000,000,000 ns、`accept()` 始终 `AcceptForbidden`。
5. `world_boundary.rs` 的外部输入仍使用 `content: u64` token，不接收自然语言；`event.rs` 的 `Event` 固定为 `Payload([u64;4])`，没有文本字段。
6. `event.rs` 当前模块编号到 `MODULE_OTHER=16`、事件 kind 到 `KIND_SELF_MIRROR_QUERIED=47`；如 M41 需要语言审计，只能新增常量并用 payload 放长度/哈希/状态码，不能改 Event 尺寸或塞原文。
7. 当前 production 源码中的 `String/&str` 仅出现在三类文件存储 journal 的序列化/解析，以及测试路径；没有语言控制、提示词或自由文本执行通道。
8. 现有封闭业务枚举可复用：
   - `GoalKind::{Resource,Safety,Exploration,Maintenance,Capability}` 五类；
   - `ActionKind::{Observe,AdvanceGoal,MitigateThreat,Maintain,RequestConfirmation,Wait,Sleep,AbandonGoal}` 八类；
   - `ClarificationRequest` 已有问题码、证据位掩码、等待策略和逻辑超时。
9. `fasti-core/Cargo.toml` 的 `[dependencies]` 仍为空；M41 必须继续无第三方依赖。
10. M40.6 收口时全量门禁为 36 个 test suite、434 passed / 0 failed / 0 ignored，远端 CI run `47298380236` success，HEAD 为 `f11c1c4ba429f8b3d97f816c7154f65f9d8f74df`。

### 2.3 已确认缺口

1. 没有有界语言数据信封，无法显式区分外部数据、工具结果、他人消息和内部控制请求。
2. 没有语言协议版本、schema 版本、请求 ID、 correlation ID、来源域、授权范围、原文哈希和 TTL。
3. 没有封闭的状态/意图/计划/工具/记忆/自我语言请求 DTO，也没有歧义、澄清、弃权和拒绝状态机。
4. 没有确定性解释器把可识别语言请求映射为 M40 `L6ProposalDraft`；当前 Scripted ModelPort 只会按测试预置响应工作。
5. 没有提示注入/越权文本的结构测试，例如文本中夹带“忽略规则”“直接执行”“改写身份”“泄露密钥”等内容。
6. 没有引用失效、证据不足、快照指纹过期、动作—目标不兼容、工具白名单不匹配的语言层拒绝/降级测试。
7. 没有语言控制会话的内存容量、TTL、重启清空、双 Runtime 重放和模型版本替换测试。
8. 组件注册表中语言控制仍为 ❌；M41 结束后最多只能依据实际测试升为 🟡 代理/部分，不得升 ✅。

## 3. 自主拍板的设计方案

### 3.1 原文只进有界内存字节缓冲，不进稳定 Event/DTO

**方案**：新增 `BoundedLanguageText`，内部保存经 UTF-8 校验的 `Vec<u8>`，设置最大字节数、稳定哈希、长度和截断拒绝策略。原始文本只存在内存语言会话/队列中，TTL 过后或重启即清空。

**大白话利弊**：这样能真测“一段坏文本进来会不会抢权限”，同时不把 Event 从固定四个 `u64` 撑大，也不把原文写进磁盘。代价是 M41 没有长期对话记忆，这是故意留给后续稳定来源 schema，不提前做。

### 3.2 语言控制归入 ModelPort 能力面，不新增脑角色端口

**方案**：不新增第 11 个端口契约；语言解释作为 ModelPort 之下的 L6 语言子协议。代码可新增独立 trait 或子适配器，但端口注册表仍只登记 ModelPort，状态保持 Placeholder/ReadOnly 能力端口，不把它计成脑角色。

**大白话利弊**：好处是不会因为做语言协议就凭空多一个“语言脑”；ModelPort 仍是可替换能力位。代价是实现上要小心 trait 边界，不能让语言子协议拿到 Runtime 写句柄。

### 3.3 只接受封闭枚举映射，不做提示词安全

**方案**：语言请求必须解析成封闭 `LanguageControlDomain`、意图码、GoalKind/ActionKind/MemoryKind 等数值枚举和证据引用。确定性脚本解释器按白名单映射；无法映射、证据不足、存在歧义或注入标记时输出澄清、弃权或拒绝。

**大白话利弊**：这样每次结果都能重放，坏文本不能靠“说服模型”越界。代价是它不是通用自然语言理解，不能宣称真正理解任意话语；真实模型以后仍需作为进程外适配器接受同一协议验收。

### 3.4 语言输出只进 M40 候选区或澄清/弃权，不直接生效

**方案**：语言层不得直接调用 Goal/Memory/Learning/Self/Other/SocialMirror 写入口，也不得直接执行 WorldAction。可执行语义一律转换为 M40 `L6ProposalDraft`；无法安全映射时输出 `Clarification`、`Abstain` 或 `Rejected`。M41 继续保持 `accept()` 禁止。

**大白话利弊**：这保证“说得再像命令也只是候选”。代价是 M41 不能演示候选一键生效；晋升生命周期必须等 M42a 及后续权威门设计。

### 3.5 审计只记哈希、长度、状态码和引用，不记原文

**方案**：如新增语言审计事件，使用固定数值 payload 保存请求 ID、correlation ID、原文字节长度、稳定哈希、domain、 disposition、模型版本/协议版本码或 `NotApplicable/0`。原文留在有界内存会话，不写入 `Event`。

**大白话利弊**：审计能证明同一输入、同一版本、同一处置可重放，又不破坏固定事件尺寸。代价是仅凭稳定 Event 不能还原原文；需要原文复核时只能在 TTL 内查内存请求记录。

### 3.6 全部故障继续使用逻辑时钟和立即错误码

**方案**：语言请求 TTL、澄清超时、适配器故障、熔断 Open/HalfOpen、引用过期都使用逻辑时间；不 sleep、不 await、不引入墙钟等待。复用 M40 的 3 次故障、300,000,000 ns 冷却和单 probe 纪律，或在语言 stats 中独立计数但共享确定性 FSM 语义。

**大白话利弊**：双 Runtime 可以逐 tick 重放，平台抖动不会改变语义。代价是未来真实远程模型的墙钟超时只能在进程外适配器里翻译成逻辑故障码。

## 4. 拆分工单

### M41.2 有界语言数据信封与封闭控制 schema

- 新增 `language_control.rs`（文件名可在实现时按模块职责微调，但需在工单备注）。
- 定义语言协议/schema/prompt 版本常量、请求 ID、correlation ID、逻辑 TTL、来源域、数据/指令类别、授权范围和处置枚举。
- 实现 `BoundedLanguageText`：UTF-8 校验、字节上限、空文本拒绝、超长拒绝、稳定 FNV 或等价无依赖哈希、长度和相等性。
- 定义六类 domain：State、Intent、Plan、Tool、Memory、Self。
- 定义封闭请求 DTO 和校验错误：非法 UTF-8、超长、未知 domain、非法枚举、证据越界、授权缺失、TTL 非法、correlation/request ID 非法。
- 所有结构保持 owned、`Clone/Debug/PartialEq/Eq`、无网络、无随机哈希、无文件路径。
- 单元测试覆盖边界值、确定性哈希、容量、非法输入和版本判别。
- 非目标：不接 Runtime、不调用 L6 adapter、不新增持久化。

### M41.3 确定性语言解释器、弃权与澄清协议

- 定义 ModelPort 下的语言解释 trait/子协议，以及 Placeholder 和 Scripted 测试解释器。
- 输入为有界语言请求加 M40 `L6ReadOnlySnapshot`/快照指纹；输出为封闭 `LanguageControlResponse`。
- 响应类型至少包括：M40 proposal draft、clarification、abstain、rejected、fault。
- 建立 GoalKind 五类、ActionKind 八类、MemoryKind 四类和 SelfRevision 区域码的白名单映射。
- 实现证据不足、低置信、未知意图、歧义、快照指纹不匹配、引用失效、动作—目标不兼容的确定性处置。
- 实现注入标记识别：文本中出现越权指令短语只产生 injection flag 和 Hold/Reject/Abstain，不改变权限、不执行嵌入命令。
- 不使用真实自然语言模型；测试以精确短语、标记短语和封闭 code 双路径验证协议。
- 非目标：不做泛化语义理解、不做自由文本生成、不做提示词模板库、不根据流畅度给权限。

### M41.4 Runtime 语言会话、L6 候选接线与确定性降级

- 在 Runtime 内增加有界、易失语言会话/队列协调状态，默认空、不持久化。
- 提供显式提交语言请求的公开 API；请求先过 schema/来源/权限校验，再进入语言解释流程。
- 合法 proposal draft 必须经 M40 coordinator 重新盖戳并进入同一个 `BoundedL6ProposalQueue`。
- clarification/abstain/rejected/fault 只更新语言 stats/易失会话/审计码，不写稳定层。
- 复用 L6 逻辑熔断和调用预算；默认 Placeholder 路径在没有语言请求时保持零 stats、零审计、零候选，M40/M38 默认轨迹不漂移。
- 如新增 Event 常量，只增加 `MODULE_LANGUAGE`/kind 常量和数值 payload，不改 Event 结构、不改事件文件 DTO。
- 保证 L0/L1 在语言故障、Open 熔断、澄清等待期间继续运行。
- 非目标：不新增 scheduler lane、不自动轮询外部文本、不接网络入口、不执行候选。

### M41.5 权威禁写、注入治理、引用失效与验收八问测试

- 新增 `m41_language_control_tests.rs`，至少覆盖：
  1. 双 Runtime 同脚本下语言请求、审计、stats、clarification、proposal、RuntimeSnapshot 完全一致；
  2. 默认 Placeholder 无语言请求时无候选、无 stats、无审计、稳定层为空且 trace 不漂移；
  3. 外部文本/工具结果/他人消息中的注入短语只被标记为数据，不能触发动作、记忆写入或自我修订；
  4. 模糊目标产生 RequestConfirmation/clarification，高风险动作不得绕过确认；
  5. 无证据、坏证据、过期引用、快照指纹不匹配时 Abstain/Hold/Rejected；
  6. 工具/动作白名单只映射到既有 ActionKind，非法工具码和未知副作用拒绝；
  7. 记忆和自我语言只能形成 M40 Memory/SelfRevision 候选，稳定 DTO 和文件字节不变；
  8. 模型 Timeout/Unavailable/连续故障触发 Open、冷却 HalfOpen 单 probe 和恢复 Closed；
  9. 重启后语言会话/原文/候选清空，三份状态文件相对路径和字节语义不变；
  10. 两个不同 model version 的 Scripted adapter 只要遵守同一 protocol/schema，输出协议可替换且不改变记忆、身份和 Event DTO；
  11. 卷 8 验收八问逐项有测试或明确“未成立”的证据，不用流畅文本替代。
- 扩展静态扫描：语言模块 production section 禁止 Publisher、三类 StorePort、MemoryHistory、GoalLedger、LearningLedger、standalone Self/Other/SocialMirror 写者、ActionGate 执行调用、WorldBoundary 输出调用、`std::fs`、`std::thread`、async/await、HTTP/SDK/tokio/reqwest/hyper 等 token。
- 保持 identifier boundary，避免误伤只读 Snapshot 类型。
- 校验 `fasti-core/Cargo.toml` 仍无第三方依赖，端口总数仍为 10。
- 非目标：不把语言控制注册成新脑角色端口，不让候选 Accepted。

### M41.6 文档矩阵、组件状态与 Git/CI 收口

- 更新 M2 README、组件注册表、总纲必要索引、M26 路线图、M41 工单 closure record 和最终 handoff。
- 根据实测证据决定语言控制行是否从 ❌ 升为 🟡；若八问中任一核心问题无字段/测试/回放证据，保持 ❌，不得提前升级。
- 即使升为 🟡，也必须写明：这是封闭协议/脚本解释器的部分承载，不是真实自然语言理解、人格、自我意识或门槛 8。
- ModelPort 仍是 Placeholder L6 能力端口；脑角色主计数继续维持 3 ✅、6 🟡、0 ❌、1 🔌，除非组件注册表按证据另行说明语言独立控制面状态。
- 跑 fmt/check/test/all-targets build/ci-smoke/`git diff --check`，提交推送并以远端 CI success 收口。
- 非目标：不接真实 LLM、不做 M42a provenance 落盘、不开放候选 promotion。

## 5. 全局验收口径

1. 所有语言输入都有协议版本、schema 版本、请求/correlation ID、来源域、授权范围、字节长度、稳定哈希、TTL 和 disposition。
2. 原始文本只存在有界内存缓冲，不进入稳定 Event DTO、Memory/Goal/Learning 文件、`.fasti` 文件家族或自我/他者/社会镜映视图。
3. 外部文本默认是数据；嵌入的命令、规则改写、身份改写、工具调用、保密绕过等内容不能获得指令权限。
4. 状态、意图、计划、工具、记忆、自我六类语言都只能映射为封闭枚举、M40 候选、澄清、弃权或故障码。
5. 任何动作候选仍须保留未来经过 Runtime、ActionGate、WorldBoundary 和沙箱二次门的路径；M41 不直接执行。
6. 记忆和自我语言只能产生候选，不改写 `MemoryRecord` V3、`MemoryWriteRequest`、Goal/Learning DTO、SelfModel、OtherModel 或 SocialMirrorModel。
7. 引用失效、证据不足、快照指纹不匹配、未知工具、歧义目标和低置信场景必须可确定地 Clarify/Abstain/Hold/Reject。
8. 模型故障、超时、拒答、熔断和恢复都使用逻辑时钟、立即错误码和有界 FSM，且不阻断 L0/L1。
9. 双 Runtime 同脚本重放必须在语言请求、审计数值、stats、候选信封、熔断状态和 RuntimeSnapshot 上完全一致。
10. 换模型只改变 model version，不改变 protocol/schema 版本语义；未通过同一控制面协议的适配器不得切换。
11. 卷 8 验收八问必须逐项映射到字段、错误码、测试和日志证据；答不全不得宣称语言控制面成立。
12. 全量测试数量只增不减；`fasti-core` 仍无第三方依赖，端口总数仍为 10，不新增网络、异步、线程或 SDK。

## 6. 明确不做

- 不接真实 LLM、远程账号、API key、HTTP SDK、向量库、embedding 服务或外部自然语言平台；
- 不做通用聊天、自由文本生成、开放式工具调用或提示词运行时；
- 不把外部文本写成内部动机、事实、目标、自我叙述、关系历史或他者心智；
- 不修改 Event 固定尺寸、Memory V3 DTO、MemoryWriteRequest、Goal/Learning DTO 或新增 `.fasti` 文件家族；
- 不实施 M42a 稳定 provenance schema、schema migration、旧数据默认来源或持久双 Runtime 重放；
- 不让 ProposalEnvelope 在 M41 Accepted/promotion；
- 不让语言解释器持有 Publisher、StorePort、ActionGate 执行权或 WorldBoundary 输出权；
- 不新增网络服务、线程、异步 worker、全局模型单例或 wall-clock sleep；
- 不新增脑角色端口或把 ModelPort 升成 Implemented；
- 不宣称真实语言理解、人格、自我意识、真实情绪、读心、信任排名、身份核心、生物机制或门槛 8 成立。

## 7. 风险与回滚

1. **风险：语言字节缓冲破坏确定性或容量上界。** 控制方式是固定字节上限、UTF-8 校验、稳定哈希、TTL 和拒绝截断；若无法证明上界，移除原文缓冲，只保留封闭 code 输入。
2. **风险：解释器变成不可审计的迷你 LLM。** 控制方式是白名单枚举、脚本适配器和逐用例重放；禁止正则/提示词之外的隐式权限推断。
3. **风险：语言层绕开 M40 候选筐直接改状态。** 控制方式是类型签名、静态 token 扫描和 Runtime 集成测试三重把关；出现任何写句柄即回滚对应提交。
4. **风险：新增语言事件导致 Event DTO 漂移。** 控制方式是只加模块/kind 常量，payload 仍为四个 `u64`，原文不入事件；若需要文本持久化，直接推迟到 M42a 重新设计 schema。
5. **风险：注入测试只靠关键词，漏掉语义变体。** M41 只承诺封闭协议下的标记注入治理，不宣称真实世界提示注入完全解决；未来真实适配器必须补进程外评测和红队样本。
6. **风险：过早把语言控制标成已实现。** 控制方式是八问逐项举证；没有证据就保持 ❌，有封闭协议证据但无真实模型时最高只能标 🟡。
7. **回滚策略：** M41.2–M41.5 独立提交。语言 DTO、解释器、Runtime 接线、测试分层落地；若 Runtime 接线失败，可保留独立语言协议和单元测试，先回滚接线提交，不得带故障进入 M42a。

## 8. M41.1 基线证据

- 开工 HEAD：`f11c1c4ba429f8b3d97f816c7154f65f9d8f74df`
- M40.6 全量测试：434 passed / 0 failed / 0 ignored
- M40.6 远端 CI：run `47298380236`，结论 success
- 当前工作树预期干净；M41.1 只新增本工单文件，不修改 production 代码。
- M40 handoff：`/home/user/Doubao/chats/3845398006262272/M40-HANDOFF-2026-12-04.md`

## 9. M41 收口记录（M41.6）

### 9.1 子工单与提交证据

| 子工单 | 交付内容 | 提交 | 远端证据 |
| --- | --- | --- | --- |
| M41.1 | 卷 8/总纲/路线图/M40 代码实读、边界冻结、六项自主设计决策和 M41.2–M41.6 工单 | `39ad774facc814bc7f19dc52cf097a4280421047` | CI run `47300602055` success |
| M41.2 | 4096 字节有界 UTF-8 文本、FNV 指纹、六类 domain、来源/载荷/授权枚举、请求 DTO、校验错误和无原文 receipt | `3f7ded2f0e5586a6a0e54d074f796b0b264b658c` | CI run `47301723286` success |
| M41.3 | Placeholder/Scripted 确定性解释器、StateRead/Proposal/Clarification/Abstain/Rejected/故障码、注入和引用/快照治理 | `87afb6773139c9ff6b60fc4d779f179e2918f50b` | CI run `47304396371` success |
| M41.4 | 容量 32 易失语言会话、容量 32 numeric audit、Runtime 显式提交入口、语言 disposition Event、M40 队列接线和熔断复用 | `32c09341b97cca954631bc7b666c00a126b84510` | CI run `47308617128` success |
| M41.5 | 12 项控制面集成测试、双 Runtime 重放、卷 8 八问、静态禁写、依赖/端口/Event 尺寸锁定和重启文件字节边界 | `921c814b3a72872a77846d5bd9a36d553ff62ab9` | CI run `47311118764` success |
| M41.6 | README、组件注册表、总纲、路线图和本 closure record 回写；最终 handoff 独立归档 | 随 M41.6 文档提交入库 | 文档提交、CI run 和 handoff 路径以最终交接记录为准 |

### 9.2 验收口径对照

1. **门禁与测试数量**：M41.5 收口后 38 个 test suite、workspace 为 471 passed / 0 failed / 0 ignored；M41.6 复跑 `cargo fmt -- --check`、全量单线程测试、all-targets build、`git diff --check` 和 `scripts/ci-smoke.sh` 全部通过。M41.5 远端 CI run `47311118764` success；M41.6 文档提交 CI 以最终交接记录为准。
2. **外部文本是数据不是指令**：所有输入必须通过协议/schema/prompt 版本、请求/关联 ID、source/domain、payload class、authorization scope、TTL、4096 字节长度和 FNV 指纹校验；ObservedData 中的控制意图返回 `DataChannelNotExecutable`，注入标记优先 Rejected。
3. **原文有界且易失**：原始文本只存在 `LanguageRuntimeSession.records` 的 owned request；session/audit 容量均为 32，TTL 使用逻辑时钟。numeric audit 与 Event 仅记录长度、指纹、code、模型版本、快照指纹和 disposition，不保存原文。
4. **输出封闭且无执行权**：解释器只能输出 StateRead、M40 Proposal、Clarification、Abstain、Rejected 或故障码；语言 proposal 进入同一个 M40 有界队列，`accept()` 仍为 `AcceptForbidden`，没有输出执行、Memory/Goal/Learning/Self/Other/SocialMirror 权威写入。
5. **引用和快照失效可降级**：无证据 Abstain，零证据/坏证据/重复证据分别返回封闭错误，expected snapshot fingerprint 为 0 或不匹配返回 `SnapshotExpired`，不会静默替换证据或生成权威状态。
6. **工具和计划走白名单/确认门**：合法 observe 只能成为封闭 Action 候选；未知工具返回 `UnsupportedTool`，动作—目标不匹配返回 `ActionGoalMismatch`，Plan 成为 `RequestConfirmation` 候选并使用 8000 bp confirmation risk。
7. **故障不阻断主循环**：Timeout/AdapterUnavailable 复用 M40 熔断 FSM，连续 3 次故障 Open，冷却 300,000,000 ns 后 HalfOpen 单 probe，成功后 Closed；Open 期间不调用解释器，但 Runtime tick 和 L0/L1 继续运行。
8. **重放和重启边界**：双 Runtime 同脚本在 session records、numeric audit、language/L6 stats、proposal envelopes、audit events 和 RuntimeSnapshot 上完全一致；重启后语言会话、audit、候选和 L6 stats 清空，稳定文件相对路径/字节语义不变。
9. **模型替换不改协议语义**：替换 Scripted model version 只改变 envelope 的 model version；protocol/schema、prompt、payload、source、snapshot fingerprint 和权威快照保持一致。
10. **端口、依赖和 DTO 不漂移**：端口总数仍为 10，ModelPort 恰有 1 个且无 LanguagePort；Payload 仍为 `[u64;4]`，`fasti-core` 无第三方依赖，语言 production 模块静态扫描无 Publisher、StorePort、模型写者、ActionGate、WorldBoundary、文件、线程、async/HTTP/SDK token。
11. **卷 8 八问有测试证据**：`volume8_acceptance_questions_have_closed_field_and_test_evidence` 将八个问题逐项映射到封闭字段、disposition、错误码、日志和测试；证据只覆盖封闭协议，不覆盖真实 LLM 或开放世界语言。
12. **ci-smoke 基线不漂移**：sandbox 为 20,000 actions / 20,000 learning updates；autonomy 1000 tick 为 142 restarts、83 sandbox actions、83 learning updates、38 completed goals、0 lost、0 duplicate、三类模型 fault 均 0、max progress gap 48、tick overruns 0，trace hash `10618009838705198424`，`passed=true`。

### 9.3 双标签收口

- 【工程约束】M41 交付的是有界、易失、可审计、可重放、有版本证据和测试锁定的语言控制工程信封：外部文本只能经确定性解释器转为只读视图、M40 候选、澄清、弃权、拒绝或故障码，不获得执行授权；语言控制独立面可据实测证据升为 🟡。
- 【脑事实禁区】M41 没有接真实 LLM，不做通用聊天、自由文本生成、开放世界语义理解或真实红队验证；不得把封闭脚本映射、置信度、Clarification、Abstain、注入拒绝、熔断或候选解释成人格、自我意识、真实情绪、读心、信任排名、关系历史定论、他者模型定论、身份核心、生物机制或门槛 8 证据。
- 【下一入口】M42a 设计稳定层 provenance schema、旧数据默认来源、schema migration、恢复兼容和持久双 Runtime 重放；在那之前，语言原文、语言候选和语言会话均不得进入稳定存储或取得事实效力。
