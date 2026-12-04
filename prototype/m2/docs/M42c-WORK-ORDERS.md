# M42c 成长注册表持久重放工单

- 冻结时间：2026-12-04
- 开工 HEAD：`e702f8506c93a48089793732082cf9e74ee9c295`
- 主线位置：M42b 成长/矫正纯内存注册表收口后，M43 内化、价值所有权与身份连续性前
- 主要范围：同一 `memory.fasti` 内的成长持久行、Runtime 启动重建、权威窄门持久写入、损坏/原子失败/双 Runtime 重放测试
- 范围纪律：本里程碑只把 M42b 工程台账从“进程内规则表”推进为“可跨重启重放的工程事件流水”；不宣称人格、自我意识、身份连续性、真实成长、成熟度、生物敏感期或价值所有权已经成立

## 1. 拍板结论

**采用事件溯源式混合方案：**

1. `GrowthRegistry` 继续留在 Runtime 内存中，承担当前能力条目、矫正事件、观察样本的有界只读视图和状态机。
2. 既有 `memory.fasti` 是唯一持久主文件；不新增 `growth.fasti`，不新增第四个主状态文件，不引入跨文件两阶段提交。
3. 在 `memory.fasti` 中新增成长数值行：注册行、矫正事件行、观察样本行。原有 M42a `P,` provenance 行和 `M,` Memory 行语义不变。
4. File store 启动时解析成长行并调用 GrowthRegistry 的封闭重放规则重建内存表；持久事件流水是事实来源，内存条目是确定性投影。
5. 所有成长写入仍只允许 Runtime crate 内权威窄门调用；L6、语言解释器、外部 adapter、测试脚本和 leaf module 不获得成长注册表或存储 adapter 直写句柄。
6. 任一持久化失败都必须回滚 Runtime 内存突变，保持“内存已改、磁盘没改”的半状态不可见。

大白话：内存表像当前屏幕，`memory.fasti` 像黑匣子流水账。系统重启后不靠猜，也不另开一本账，而是按黑匣子把屏幕重新算出来。

## 2. 现场复核事实

### 2.1 已核实的 M42b 现状

1. `GrowthRegistry` 当前由 `next_seq`、`entries`、`events`、`samples` 组成，底层均为进程内 `BTreeMap`；没有文件、网络、异步或第三方依赖。
2. `GrowthRegistry::restore()` 已能从调用方提供的 entries/events/samples 确定性重放，但当前没有存储端口在重启前保存、重启后自动喂入这些数据。
3. Runtime 字段 `growth: GrowthRegistry` 在构造时固定初始化为空；`register_growth_candidate` 是 `pub(crate)` 预留窄门，生产 loop 尚未自动调用。
4. M42b 容量上界仍为能力 32、矫正事件 128、观察样本 128、证据 8；持久化不得绕过这些上界。
5. M42b 静态边界要求 `growth_registry.rs` 生产源码不出现 StorePort、GoalLedger、LearningLedger、ActionGate、WorldBoundary、String、async、网络和 SDK token；持久 CSV 适配应放在 `ports.rs`，不把存储依赖倒灌进注册表领域模块。

### 2.2 已核实的 V4 现状

1. 当前稳定主文件家族仍为 `memory.fasti`、`goal.fasti`、`learning.fasti`；M42c 不新增主文件。
2. `memory.fasti` V4 文件头为 `FASTI-MEMORY-V4,last_task_id,stable_schema,next_provenance_seq`，正文当前只接受 `P,` provenance 行和 `M,` Memory 行。
3. `StableTargetKind` 只有 `None=0`、`Memory=1`、`Prior=2`，没有 Capability 或 Growth target；因此不能把成长数据伪装成现有 Memory target。
4. 现有 `P,` 行固定 35 字段，不能完整容纳 M42b 的可塑性参数、eval-set 版本、复发/迁移引用、任务/条件 code 和观察样本。
5. File store 已有整文件原子替换、legacy V1/V2/V3 迁移备份、torn tail 截断、损坏检测和故障注入；M42c 复用这套机制，而不是引入新依赖。

## 3. 自主拍板的设计方案

### 3.1 新增成长行但不改动 M42a `P,` 行语义

持久行使用纯数值 CSV：

- `R,`：能力注册行，保存注册 seq、注册请求、版本包和可塑性参数；
- `G,`：矫正事件行，保存阶段、证据/反例、父事件、scope、版本、counter/rollback seq；
- `S,`：观察样本行，保存任务/条件、版本、证据、结果、错误、复发和迁移引用。

所有行固定字段数、固定证据槽，证据不足或未知 code 一律 `Corrupted`/fail-closed。原有 `P,`、`M,` 解析规则保持不变。

大白话利弊：新增行能完整表达 M42b 字段，又不把 M42a 已经验收的 Memory provenance 行塞成大杂烩；代价是 parser 和故障测试更多，但这比滥用 35 字段 P 行更可审计。

### 3.2 内存注册表是投影，持久流水是事实来源

启动时 File store 解析 `R/G/S` 行，先重建注册请求、事件和样本，再调用 GrowthRegistry 的重放校验。非法 code、重复 seq、未知能力、容量超限、事件/样本断序、R/G 不匹配都拒绝打开文件。

派生计数（sample_count、counter_sample_count、recurrence_count、migration_sample_count、version_match_count、version_mismatch_count）由事件/样本重放计算，不把磁盘上的派生计数当权威真相。

### 3.3 Runtime 窄门负责一次内存/持久原子边界

Runtime 先在内存 GrowthRegistry 执行既有状态机校验；成功后把完整注册表投影交给 Runtime stable memory port 校验并落盘。存储返回错误时，Runtime 恢复操作前快照，对外只暴露失败，不暴露半成功状态。

这不是分布式事务：所有成长行与 Memory/provenance 行都在同一个 `memory.fasti` 原子重写批次内，不引入跨文件 2PC。

### 3.4 InMemory/File/Faulting 三类存储分别锁定语义

- InMemoryStore：保存可重放成长投影，支持进程内确定性测试，不访问文件系统。
- FileMemoryStore：在同一 `memory.fasti` 原子写 `R/G/S` 行，重开时重建 GrowthRegistry。
- FaultingStore：继续对 Runtime stable 写入返回 Unavailable/Corrupted/Timeout/PartialWrite，不伪装持久成功。

### 3.5 继续零原文、零网络、零新依赖、零新端口

成长行只保存枚举 code、u16/u32/u64、指纹和证据 ID；不保存自然语言能力名、用户原文、模型响应文本、URL、账号或 SDK 句柄。manifest dependencies 继续为空，端口总数继续为 10，Event Payload 继续为 `[u64;4]`。

## 4. 子工单拆分

### M42c.1 现状复核与工单冻结

- 复核 GrowthRegistry、Runtime、FileMemoryStore、V4 parser、M42a/M42b 测试和静态边界。
- 冻结同文件成长行、事件溯源重建、Runtime 权威窄门方案。
- 非目标：不改 production Rust。

### M42c.2 成长持久行与存储端口

- 在 growth registry 领域层增加注册记录和 journal restore 入口，保持无 IO、无 String、无存储端口依赖。
- 在 ports 层实现 `R/G/S` CSV 格式化、解析、容量/字段/证据校验。
- InMemoryStore 与 FileMemoryStore 持有经校验的 GrowthRegistry 投影；FaultingStore fail-closed。
- 不新增端口、依赖、线程、异步、网络或主状态文件。

### M42c.3 Runtime 重建与权威写入

- Runtime 构造时从 Runtime stable memory port 克隆已校验 GrowthRegistry。
- 将预留 `register_growth_candidate` 接入持久提交，并补齐 crate 内观察、取证、提议、验证、接受、反例、回滚、终端态窄门。
- 存储失败时恢复内存快照；外部模块仍不能直写 GrowthRegistry 或存储 adapter。

### M42c.4 持久故障重放与边界测试

- 覆盖 R/G/S CSV 回环、File store 重开重建、双 Runtime match、torn tail、坏行、未知 schema/code、重复/断序、容量、原子替换失败、FaultingStore 失败回滚。
- 静态锁定：无第四个主文件、无第三方依赖、端口总数 10、Payload 四槽、growth_registry.rs 无 StorePort/String/网络/异步 token。
- 复核卷 10 十问：持久化增强的是工程证据可重放性，不产生成长总分、人格、身份、自我意识或生物机制结论。

### M42c.5 文档矩阵与 Git/CI 收口

- 更新 README、M26 路线图、总纲、组件注册表，新增 M42c closure record 和独立 handoff。
- 跑 `cargo fmt --all`、workspace 全量单线程测试、all-targets build、ci-smoke、`git diff --check`。
- 分提交推送并核验远端 CI success；本机缺 cargo-clippy 的证据缺口继续保留。

## 5. 全局验收口径

1. 删除进程并使用同一 `memory.fasti` 重开后，GrowthRegistry 的 entries/events/samples、状态、seq、计数器、证据引用和视图必须确定性一致。
2. 任一损坏成长行、重复/断序 seq、未知枚举、容量超限或注册/事件不匹配都必须拒绝加载，不得静默跳过。
3. 持久写入失败后，Runtime GrowthRegistry 必须回到操作前快照；文件保留最后一个完整原子版本。
4. 不新增 `growth.fasti`、网络、异步、线程、SDK、第三方依赖或公开写句柄。
5. 成长持久行不含自然语言文本、人格标签、成熟度分、身份承诺或价值所有权。
6. M43 相关 IdentitySlot 仍关闭；持久化只证明工程流水可追踪，不证明身份连续性。

## 6. 明确不做

- 不接真实 LLM、HTTP、SDK、账号、外部评测平台、向量库、embedding 或真实社交反馈。
- 不实现全局成长分、成熟度排名、健康布尔、技能毕业或人格标签。
- 不开放 Goal/Action/SelfRevision 新权威，不改变 L6 公共 accept 禁令。
- 不把 Learning EMA、命中率、confidence 或单次反例包装成真理裁决。
- 不提前实现 M43 的价值所有权、身份级自我承诺、自传版本链或身份连续性。
- 不做跨文件分布式事务，不新增独立成长主文件。

## 7. 风险与回滚

1. **风险：成长行破坏 M42a V4 兼容。** 控制：保留 `P/M` 解析与 header，新增 `R/G/S` 独立分支，legacy/V4 故障测试全量保留。
2. **风险：内存和磁盘出现半成功。** 控制：Runtime 保存前置快照，store 原子重写失败即恢复内存投影。
3. **风险：派生计数被手工篡改。** 控制：磁盘持久注册请求、事件和样本，重建时重新计算派生计数。
4. **风险：持久工程台账被误读为长期人格。** 控制：文档和测试继续双标签，只输出工程状态码/计数/证据链。
5. **回滚策略：** M42c 按子工单独立提交。若持久解析或原子写无法证明，回退到 M42b HEAD `e702f8506c93a48089793732082cf9e74ee9c295`，保留已验收纯内存注册表，不带故障进入 M43。
