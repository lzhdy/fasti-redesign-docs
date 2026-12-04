# M40 工单：L6 ModelPort 与有界候选协议冻结

- 冻结时间：2026-12-04
- 开工基线：`053215a9242bf626175fdf92ec63785ffadeccbd`
- 主线位置：M38 工程硬化收口后、M41 语言控制协议前
- 主要范围：`fasti-core` L6 端口契约、只读快照 DTO、进程内有界候选区、确定性占位/脚本适配器、Runtime 降级接线与静态禁写测试
- 范围纪律：只冻结模型适配协议和候选信封；不接真实 LLM、不新增网络服务/线程/异步 worker、不修改稳定磁盘 DTO/文件家族、不开放 Runtime 单一写者、不绕过 ActionGate/WorldBoundary、不宣称人格/自我意识/门槛 8 达成

## 1. 大白话目标

M40 要先给未来的大模型或感知模型修一条“送货通道”，但暂时不请真正的模型进门。

这条通道只允许两件事：

1. 模型拿到一份**复制出来的、带版本和指纹的只读状态快照**；
2. 模型把意见放进一个**有容量、有来源、有有效期、有处置状态、可回滚的候选筐**。

模型不能直接改记忆、目标、学习账本、自我/他者/社会镜映视图，也不能直接执行动作。它说得再流利，也只是候选；能不能生效，仍由 Runtime、ActionGate、WorldBoundary 和既有审计链决定。

M40 做完后，系统仍不是语言控制面，更不是完整的人；它只是证明未来模型可以被安全地接进来，而且坏了、超时了、说错话时不会抢走系统权威。

## 2. 现状实读（M40.1）

### 2.1 文档契约已经冻结的边界

1. 总纲 `docs/architecture-design-spec.md:334-346` 的 `SPEC-L6-01` 至 `SPEC-L6-06` 明确：
   - L6 是能力适配器，不是事实、记忆、自我、目标或动作权威；
   - L6 只读版本化快照，只提交 `ProposalEnvelope`；
   - Runtime 是 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 的唯一内部事实写者；
   - M40/M41 不改稳定记忆磁盘 DTO，持久 provenance 留到 M42a；
   - 候选晋升率、回滚率等只是数据卫生指标，不证明人格、自我意识或门槛 8。
2. 路线图 `prototype/m2/docs/M26-ROADMAP-2026-12-03.md:277-289` 规定 M40 可以不接真实模型，但必须冻结端口状态、只读快照、候选信封、故障降级和静态禁写测试。
3. 外部评审闭环 `prototype/m2/docs/EXTERNAL-REVIEW-CLOSURE-2026-12-04.md:47-54` 把 M40 归位为六项契约工作：ModelPort trait、端口状态、超时/熔断、只读快照 DTO、ProposalEnvelope、禁写静态测试。
4. 卷 8 `docs/architecture/类人心智架构-第8卷-语言控制面-2026-12-02.md:249-331` 已规定外部文本是数据不是指令、自然语言不是执行授权、引用失效要降级、模型不可用时确定性降级；M40 先实现结构信封，M41 再实现自然语言控制语义。

### 2.2 当前代码基线

1. `crates/fasti-core/src/scheduler.rs:1-32` 已有 `LaneId::L6Model`，默认周期为 100,000,000 ns；但这只是调度 lane。
2. `crates/fasti-core/src/runtime.rs:1728-1796` 的 `Runtime::tick()` 当前把 L6 lane 与其他 lane 一样用于事件队列预算，没有 ModelPort、模型请求、候选区或熔断逻辑。
3. 全仓精确检索确认当前不存在 `ModelPort`、`ProposalEnvelope`、`ModelSnapshot`、`ModelProposal`、`ModelStatus`、`CircuitBreaker` 等 Rust 符号。
4. `crates/fasti-core/src/port_contracts.rs:37-45` 已有可复用的 `PortStatus::{Implemented, Partial, Placeholder}`；同文件 `all_port_contracts()` 当前注册 9 个端口，`contract_tests.rs:506-532` 也锁定数量为 9，且只有 `SelfSocialPort` 是 Placeholder。
5. `crates/fasti-core/src/port_contracts.rs:352-374` 的 `SelfSocialPort` 仍是无真实语义的内存占位；M40 不得把它改成外部模型适配器。
6. `crates/fasti-core/src/runtime.rs:227-266` 显示 Publisher、三类存储、MemoryHistory、GoalLedger、LearningLedger、SelfModel、OtherModel 和 SocialMirrorModel 都在 Runtime 私有字段内；`runtime.rs:751-753` 虽暴露 `publisher()`，但 M40 的 ModelPort 禁止获取该句柄。
7. `crates/fasti-core/Cargo.toml` 的 dependencies 为空；workspace `Cargo.toml:16-18` 只有本地 path 依赖。当前核心库没有 HTTP、异步运行时、远程 SDK 或线程依赖。
8. `crates/fasti-core/src/memory.rs:29-38` 的 `MemoryWriteRequest` 保持七字段，`memory.rs:59-68` 的 `MemoryRecord` 保持 V3 八字段；M40 禁止修改。
9. 本地在开工 HEAD 执行：

   ```bash
   PATH=/home/user/.cargo/bin:$PATH cargo test \
     --manifest-path /home/user/fasti-redesign-docs/prototype/m2/Cargo.toml \
     --workspace --no-fail-fast -- --test-threads=1
   ```

   结果：**403 项测试全部通过，0 failed，0 ignored**。

### 2.3 已确认缺口

1. 没有独立 L6 ModelPort trait，也没有 Placeholder/Partial/Implemented 的模型端口健康与状态语义。
2. 没有只能读、不能写的版本化 L6 输入快照，也没有稳定输入快照 hash。
3. 没有有界 `ProposalEnvelope` 候选区、TTL、处置状态、回滚 ID、模型版本、协议版本和证据引用约束。
4. 没有模型超时、拒答、不可用、熔断打开/半开/恢复的确定性测试；现有 `PortError::Timeout` 是立即返回的逻辑错误，不睡眠阻塞。
5. 没有静态测试证明 L6 模块不能持有 Publisher、不能直连三类稳定存储、不能碰 Self/Other/SocialMirror 内部写者、不能绕过 ActionGate/WorldBoundary。
6. 当前 L6 lane 只是调度空位；若直接接入真实模型，会越过协议、候选区和降级门，因此必须先补契约再谈 M41 语言。

## 3. 自主拍板的设计方案

### 3.1 同步、确定性、进程内 trait，真实远程模型以后外置

**方案**：在 `fasti-core` 内定义同步 `L6ModelPort` trait 和确定性占位/脚本适配器；核心库不引入网络、异步运行时或真实 SDK。未来真实远程服务只能作为进程外适配器，在边界把结果翻译成同一 trait 的确定性响应。

- 好处：测试可重放、无网络依赖、不会把远程延迟塞进 L0/L1 热路径，也符合当前零外部依赖核心库。
- 代价：真实模型不能直接在核心库里发 HTTP 请求；需要以后由外层宿主做进程隔离。
- 结论：采用。远程能力是适配器实现细节，不能反过来决定核心权威边界。

### 3.2 用泛型注入 ModelPort，Runtime 默认挂 Placeholder

**方案**：参考现有 Memory/Goal/Learning store 的泛型风格，为 Runtime 增加默认 `PlaceholderL6ModelPort`；测试通过构造器注入脚本化 Partial 适配器，生产默认路径不调用真实模型。

- 好处：默认运行轨迹容易保持稳定，测试可替换故障模型，不需要 `Box<dyn ...>` 或全局单例。
- 代价：Runtime 泛型参数和构造器数量增加。
- 结论：采用。默认 Placeholder 不产生模型故障噪音，只有显式配置的 Partial/Implemented 端口发生故障时才记录 L6 故障/降级。

### 3.3 M40 只收结构化数值候选，自然语言留 M41

**方案**：第一版候选 payload 使用封闭枚举和数值引用，覆盖 Goal、Action、Memory、SelfRevision、Abstain；不引入自由文本、提示词字符串或外部消息解析。

- 好处：先锁权限和状态机，避免 M40 就滑入自然语言语义、提示注入和人格叙事。
- 代价：M40 不能直接验证聊天/指令理解；这正是 M41 的工作。
- 结论：采用。M40 验收看协议、边界、重放和降级，不看语言流畅度。

### 3.4 候选区只存在内存，稳定层 provenance 留 M42a

**方案**：`ProposalEnvelope` 进入独立、有界、进程内候选区，可 TTL 过期和候选层回滚；不写 `.fasti` 文件，不改 Memory/Goal/Learning DTO，重启后候选区清空，只能从持久事实重新生成。

- 好处：不会把未经 Runtime 裁决的模型先验污染长期事实层，回滚只影响候选层，风险小。
- 代价：重启不会恢复未裁决候选；需要以后通过审计和 M42a 来源链补齐持久治理。
- 结论：采用。M40 的候选不是事实，没有资格获得稳定存储。

### 3.5 独立逻辑预算和立即故障，不使用 wall-clock sleep

**方案**：超时、熔断和恢复都用逻辑时钟、错误码和有限状态机表达；超时立即返回 `PortError::Timeout` 或 L6 专用错误，不睡眠、不阻塞 tick。L6 只在 L6 lane 触发，L0/L1 预算和安全反射不变。

- 好处：确定性测试可重复，平台调度抖动不进入语义状态。
- 代价：真实远程调用的墙钟等待必须由外层服务隔离，不能在核心内 await。
- 结论：采用。

## 4. 拆分工单

### M40.2 L6 只读快照、ModelPort trait 与 Placeholder 适配器

- 新增独立模块（建议命名 `l6_model.rs`），集中定义：
  1. `L6_PROTOCOL_VERSION`；
  2. `L6ModelPort` trait；
  3. 复用 `PortStatus` 的 Placeholder/Partial/Implemented 状态；
  4. 独立的模型健康/故障枚举；
  5. `ModelVersion`/非 L6 `NotApplicable/0` 表达；
  6. `L6ReadOnlySnapshot`、`L6ModelRequest`、`L6ModelResponse`。
- `L6ReadOnlySnapshot` 必须是 owned DTO，只包含现有 Runtime/Self/Other/SocialMirror 只读快照或其标量/ID 摘要，不包含 `&mut`、Publisher、store trait object 或任何写句柄。
- 实现固定 u64 指纹函数，显式按小端字节喂入版本、时间、字段和有界引用；不依赖随机哈希状态。
- `PlaceholderL6ModelPort` 默认返回弃权/不可用语义，但 Runtime 默认路径不把 Placeholder 当作故障刷屏。
- 补单元测试：协议/模型版本、快照指纹稳定、非法版本/超界置信度拒绝、Placeholder 不产出候选。
- 非目标：不接真实模型、不解析自然语言、不接 Runtime 候选队列。

### M40.3 ProposalEnvelope 与有界候选区

- 定义封闭 `L6ProposalKind`：Goal、Action、Memory、SelfRevision、Abstain；第一版只允许结构化数值 payload 和证据引用。
- `ProposalEnvelope` 至少包含：
  1. envelope ID 与 rollback ID；
  2. source category；
  3. protocol version、prompt version、model version；
  4. input snapshot hash；
  5. 有界 evidence refs 与 parent event；
  6. confidence bp；
  7. scope/applicability；
  8. created/expires at 与 TTL；
  9. disposition；
  10. 封闭 payload。
- 候选区使用固定容量常量（建议 `L6_MAX_PROPOSALS = 32`、`L6_MAX_EVIDENCE_REFS = 8`，实施时集中定义并用测试锁定），满容返回显式 Capacity 错误，不得静默覆盖旧候选。
- 处置状态至少覆盖 Pending、Held、Rejected、Expired、Countered、RolledBack、Accepted；M40 保留 Accepted 枚举但禁止任何稳定层晋升路径，尝试在 M40 直接 Accept 必须返回 InvalidInput/Unavailable。
- 实现逻辑时钟 TTL sweep、候选层回滚和确定性顺序；回滚不得修改 Memory/Goal/Learning/Self/Other/SocialMirror 事实。
- 非目标：不持久化候选、不做模型先验 promotion、不接 ActionGate 授权。

### M40.4 Runtime 接线、独立预算与确定性降级

- 为 Runtime 增加默认 Placeholder 模型端口和脚本测试端口注入构造器，保留现有构造器兼容。
- 只在 `LaneId::L6Model` 且满足独立预算时构造只读快照并调用端口；L0/L1 路径不等待 L6，也不改变其预算。
- 新增 L6 协调状态：调用次数、成功候选数、容量拒绝、超时、拒答、不可用、熔断打开/半开/恢复、降级次数。
- 熔断使用逻辑时钟和有限状态机；连续失败阈值、冷却 tick、半开试探均为命名常量并有测试。
- 降级姿态封闭表达为 ContinueDeterministic、Wait、RequestClarification、SafeStop、Abstain；M40 的默认核心闭环采用 ContinueDeterministic/Abstain，不因为模型故障停掉既有确定性循环。
-  Partial 脚本端口可产出候选进入 M40.3 候选区；任何候选都不得直接调用 Goal/Memory/Learning 写方法或 ActionGate/WorldBoundary 执行。
- 默认 Placeholder 路径不得改变现有 M38 soak 的语义计数和 trace hash；新增统计只有在显式注入非 Placeholder 端口时才变化。
- 非目标：不新增线程/异步 worker、不做 wall-clock 超时等待、不开放 Accepted 生效。

### M40.5 权威禁写、静态隔离与双 Runtime 重放测试

- 新增 `m40_model_port_tests.rs`，至少覆盖：
  1. 相同脚本下双 Runtime 的快照 hash、候选序列、处置状态和审计序列一致；
  2. Placeholder 默认路径无候选、无稳定层写入、无 trace 漂移；
  3. Partial 端口超时/拒答/容量错误进入确定降级，L0/L1 继续运行；
  4. 熔断打开后不重复调用故障端口，逻辑冷却后半开只放一次试探；
  5. TTL 过期、Countered、RolledBack 只改变候选层；
  6. 重启后候选区为空，三份既有 `.fasti` 状态文件 schema/字节语义不因 M40 改变；
  7. 非 L6 事件/内部候选的模型版本为 `NotApplicable/0`。
- 增加源码静态测试，扫描 L6 模块禁止出现：`Publisher`、`MemoryStorePort`、`GoalStorePort`、`LearningStorePort`、`MemoryHistory`、`GoalLedger`、`LearningLedger`、`SelfModel`、`OtherModel`、`SocialMirrorModel`、`ActionGate`、`WorldBoundary`、`std::fs`、`std::thread`、`async`、`await`、HTTP/SDK 依赖等越权 token。
- 扩展端口契约测试：注册 `ModelPort` 后端口总数从 9 变为 10，但状态为 Placeholder；它是 L6 能力适配器，不计入脑角色计数，不改变语言控制 ❌ 状态。
- 校验 `fasti-core/Cargo.toml` 仍无第三方依赖，workspace 不新增网络/异步 crate。
- 非目标：不用提示词约束代替结构隔离，不把静态扫描当成唯一保障；类型签名和运行时测试必须同时上锁。

### M40.6 文档矩阵、注册表与 Git/CI 收口

- 更新 M2 README、组件注册表、总纲必要索引、M26 路线图收口状态、M40 工单收口记录和最终 handoff。
- 明确 ModelPort 是独立 L6 控制面/能力端口，不是新脑角色；组件计数继续维持 3 ✅、6 🟡、0 ❌、1 🔌，语言控制仍 ❌，SelfSocialPort 仍 🔌。
- 文档必须双标签写清：
  - 【工程约束】协议版本、快照 hash、TTL、熔断、候选容量、故障码、重放结果；
  - 【脑事实禁区】不得把候选、置信度、弃权或降级解释成情绪、人格、读心、信任排名、身份核心、自我意识或生物机制。
- 跑 fmt/check/test/build、ci-smoke 和必要 verify；提交推送后以远端 CI success 作为收口证据。
- 非目标：不在 M40 文档中宣称 M41 语言控制成立，不提前实施 M42a provenance 落盘。

## 5. 全局验收口径

1. `cargo fmt --all -- --check`、`cargo check --workspace`、单线程全量 `cargo test --workspace`、`cargo build --workspace --all-targets` 全部通过，测试数量只增不减。
2. 默认 Runtime 不接真实模型、不发网络请求、不创建线程/异步任务；M38 既有确定性脚本和 trace hash 不被默认 Placeholder 改变。
3. L6 输入只能是带版本、逻辑时间和稳定 hash 的 owned 只读快照；输出只能进入有界候选区或显式错误/弃权。
4. ProposalEnvelope 字段完整且全部有界：来源、协议版本、模型版本、prompt 版本、快照 hash、证据、父事件、置信度、适用范围、TTL、处置状态、回滚 ID。
5. 模型超时、拒答、不可用、熔断和恢复均可确定性重放；任何故障都不阻断 L0/L1 安全路径。
6. 类型、源码静态测试和运行时测试同时证明 L6 不持有 Publisher，不直连稳定存储，不直写 Self/Other/SocialMirror，不绕过 ActionGate/WorldBoundary/沙箱二次门。
7. 不新增磁盘 DTO/文件家族；`MemoryRecord` V3 八字段和 `MemoryWriteRequest` 七字段保持不变。
8. 端口注册表可出现 Placeholder `ModelPort`，但脑角色计数不变、语言控制仍 ❌、外部 SelfSocialPort 仍 🔌。
9. 所有指标和故障码只作为工程可观测性；不得宣称人格、情绪、读心、信任排名、身份核心、自我意识、真实生物机制或门槛 8 达成。

## 6. 明确不做

- 不接真实 LLM、远程账号、API key、HTTP SDK 或外部感知服务；
- 不实现 M41 自然语言意图、提示注入治理、语言控制八问或自由文本工具调用；
- 不修改 `MemoryRecord`、`MemoryWriteRequest`、Goal/Learning 持久 DTO，不新增 `.fasti` 文件家族；
- 不实施 M42a 稳定层 provenance schema、schema migration、旧数据默认来源或双 Runtime 持久来源重放；
- 不让候选直接 promotion 成事实、目标、动作、自我叙述或关系历史；
- 不把 SocialMirror 接入决策收益、安全阈值或 ActionGate；
- 不新增网络服务、线程、异步 worker、全局模型单例或运行时阻塞 sleep；
- 不把模型置信度当事实概率、执行授权或人格证据；
- 不宣称门槛 8、长期共处、真实外部他者适配或语言控制面已经成立。

## 7. 风险与回滚

1. **风险：泛型接线影响现有 Runtime 构造器。** 控制方式是保留原构造器并给 ModelPort 设默认 Placeholder；若编译扩散过大，先只落独立模块和候选区，再分第二笔接 Runtime。
2. **风险：新增 L6 统计改变 M38 trace hash。** 控制方式是默认 Placeholder 不发布事件、不写审计；只有显式非 Placeholder 测试端口才产生 L6 记录，并用 M38 smoke/soak 回归锁定。
3. **风险：候选区悄悄变成事实账本。** 控制方式是候选区无 store trait、无文件 IO、无 Accepted 生效路径，静态测试和双 Runtime 重启测试同时把关。
4. **风险：熔断 wall-clock 引入平台不确定性。** 控制方式是只用逻辑时钟和立即错误码，禁止 sleep/await；远程墙钟等待以后留在进程外适配器。
5. **回滚策略：** M40 各子工单独立提交。若 Runtime 接线失败，可回滚接线提交但保留独立协议类型/测试；若任一阶段无法证明禁写边界，不得进入 M41。

## 8. M40.1 基线证据

- 开工 HEAD：`053215a9242bf626175fdf92ec63785ffadeccbd`
- 本地全量单线程测试：403 passed / 0 failed / 0 ignored
- 最近 M38.7 PR CI：`47282802840` success
- M38.6 Release Gate 与 soak artifact 继续作为工程硬化证据；M40 默认路径必须保持其语义边界和稳定文件契约不回退。

## 9. M40 收口记录（M40.6）

### 9.1 子工单与提交证据

| 子工单 | 交付内容 | 提交 | 远端证据 |
| --- | --- | --- | --- |
| M40.1 | 现状实读、缺口、五项设计决策和 M40.2–M40.6 工单冻结 | `f6472487b3563644cf2235401bda76e2f380e39c` | CI run `47284961676` success |
| M40.2 | L6 协议版本、schema 版本、owned 只读快照、ModelPort trait、Placeholder、Scripted adapter、手动稳定指纹 | `be7ef7bab653eac9679e9c2de7832c18da27bee5` | CI run `47286565559` success |
| M40.3 | ProposalEnvelope、封闭 payload、有界内存队列、TTL、Countered/RolledBack、Accept 禁令 | `648137687e13426712d9dca6fb54e1da95cc84d1` | CI run `47288762648` success |
| M40.4 | Runtime 第四泛型、默认 Placeholder、L6 coordinator、逻辑熔断 FSM、候选盖戳和确定性降级 | `3b41738363b0ebcc76e32367ccbfb3f3174b1beb` | CI run `47292947339` success |
| M40.5 | 端口注册、`NotApplicable/0` 哨兵、静态禁写、依赖边界、双 Runtime 审计/快照/候选重放和重启文件字节测试 | `3185232725fde10a33cca7ee438536bb23b4942f` | CI run `47295760493` success |
| M40.6 | README、组件注册表、总纲、路线图和本工单 closure record 回写；最终 handoff 独立归档 | 随 M40.6 文档提交入库 | 文档提交、CI run 和 handoff 路径以最终交接记录为准 |

### 9.2 验收口径对照

1. **门禁与测试数量**：M40.5 收口时 36 个 test suite、434 passed / 0 failed / 0 ignored；fmt、单线程全量测试、all-targets build、`git diff --check` 和 `scripts/ci-smoke.sh` 通过，M40.5 远端 CI success。M40.6 复跑 smoke 时 sandbox 为 20,000 actions / 20,000 learning updates，autonomy 1000 tick 为 passed=true、lost/duplicate/三类模型 fault 均 0、max gap 48/500、tick overrun 0。
2. **默认路径不漂移**：默认 Placeholder 在 L6 lane 开头返回，不构造快照、不调用端口、不增加 L6 stats、不发审计事件；M38 默认确定性轨迹和稳定文件契约不被改写。
3. **只读输入有版本证据**：L6 输入为 owned `L6ReadOnlySnapshot`，指纹显式编码整数、浮点 bit pattern、Vec 长度/顺序和 Option 判别字节，不依赖随机哈希或 `Debug` 文本。
4. **候选只进有界内存区**：活动候选与终端审计上限均为 32，证据引用上限 8，置信度限制在 `[-10000,10000] bp`，TTL 上限 1,000,000,000 ns；队列无 store trait、无文件 IO、无 `.fasti` 文件家族，重启清空。
5. **提议权不等于授权权**：M40 `accept()` 始终返回 `AcceptForbidden`；L6 不能改 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror，也不能绕过 ActionGate、WorldBoundary 或沙箱二次门。
6. **故障可确定重放**：Timeout、Unavailable、InvalidRequest、容量拒绝和协议错误均为同步立即故障；连续 3 次故障 Open，300,000,000 ns 逻辑冷却后 HalfOpen 仅放一次 probe，probe 成功回 Closed、失败重新 Open；故障不阻断 L0/L1。
7. **稳定层零 DTO 改动**：`MemoryRecord` V3 八字段、`MemoryWriteRequest` 七字段和 Goal/Learning 持久 DTO 保持不变；重启测试比较三份状态文件相对路径和字节语义。
8. **端口与角色分账**：端口总数从 9 锁为 10，`ModelPort` 为 L6、ReadOnly、Placeholder；Placeholder 列表为 `SelfSocialPort` 与 `ModelPort`。ModelPort 是能力适配器，不是脑角色；组件计数仍为 3 ✅、6 🟡、0 ❌、1 🔌，语言控制仍 ❌，SelfSocialPort 仍 🔌。
9. **依赖边界**：`fasti-core/Cargo.toml` 的 `[dependencies]` 为空；workspace 不新增 tokio、reqwest、async-std、http、hyper、SDK 等网络/异步/第三方依赖，L6 production 源码静态禁写测试禁止文件、线程、async/await、HTTP/SDK 和内部写句柄 token。

### 9.3 双标签收口

- 【工程约束】M40 交付的是可引用、可审计、可重放、有版本证据、有界状态机和测试锁定的模型适配契约；协议版本、快照指纹、TTL、容量、故障码、熔断、候选 disposition、审计序列和文件字节都能回到代码与测试。
- 【脑事实禁区】M40 没有接真实模型，没有自然语言意图、提示注入治理、语言权限、外部社交、关系传记或稳定 provenance；候选、置信度、弃权、容量拒绝和熔断不得解释为情绪、人格、读心、信任排名、他者模型定论、关系历史定论、身份核心、自我意识、真实生物机制或门槛 8 证据。
- 【下一入口】M41 只处理语言控制协议和外部文本“是数据不是指令”的权限/降级问题；M42a 才处理稳定层 provenance schema、旧数据默认来源、迁移、恢复兼容和持久双 Runtime 重放。
