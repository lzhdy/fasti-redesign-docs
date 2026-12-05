# M46 工单：真实感知/行动适配器（接入契约与失败隔离）

- 冻结时间：2026-12-05
- 开工 HEAD：`f5f34b0`（M45.7/M45.8 收口；远端 CI run `47502291324` success）
- 主线位置：阶段 F 第三站；M45 运维与部署加固已收口；M47 外部评审矩阵与 M48 进程外真实模型接入的前置
- 主要范围：外部感知/行动适配器的**接入契约**、失败隔离、动作输出三闸（风险/可逆性/权限）
- 范围纪律：不接真实硬件、外部 SDK、C/C++ 驱动、网络、异步、线程、第三方依赖；不新增端口（仍 10 个）；不新增第四个主状态文件；不推进任何门槛；**默认路径零改动**（无适配器时行为、审计 payload、trace hash 全部不变）

## 1. 大白话目标

M46 要解决的是「这套系统怎么跟外部世界打交道，同时不把外部世界的脏东西带进内部」。

现在的事实是：

1. **权限这一闸根本不存在**。`ActionPort` 契约（`port_contracts.rs:141-156`）的输入里白纸黑字写着「权限上下文」，但 `ActionGate::authorize`（`action.rs:23-27`）只做一件事：`risk <= 0.8 || reversible`。全仓在动作路径上 grep「权限 / authority / permission」零命中。路线图 M46 的验收第二条「动作输出有风险/可逆性/权限校验」，前两项有、第三项是空的。
2. **没有「外部适配器」这个概念**。`WorldPort` 只有两个实现：`WorldBoundary`（校验协议、观察者信封、有界队列）和 `InMemoryWorldPort`（测试用）。真实硬件/SDK/驱动要接进来，没有任何契约可实现，也没有「外部失败不许污染内部」的守卫。
3. **外部失败会污染内部**。动作一旦发布，内部立刻执行沙箱、写学习样本、推进目标。如果外部交付其实失败了，内部会把「失败」当成「成功经验」学进去——内部模型和现实分叉。
4. **生理值纪律只有一半**。`somatic.rs:107-118` 的 `request_change(Thermal)` 返回 `UnsupportedField`（经 `SomaticPort` 映射为 `PortError::Unavailable`），这条守卫在；但没有任何机制阻止「外部适配器」这条新通道绕过它。

一句话：**M46 不接真实硬件（没有真实传感器来源，也不得虚构体温、心跳、呼吸），只交付「外部适配器怎么接、失败了怎么隔离、动作出口怎么过三闸」这套可引用、可审计、可重放的契约，并用确定性故障适配器证明隔离成立。** 真实驱动接入留到有真实环境与部署形态时（与 M48.1 进程外协议同批评估）。

## 2. 现状实读（M46.1）

### 2.1 路线图与正本要求

1. 路线图 M46 段：「可选硬件、外部 SDK、C/C++ 驱动通过 WorldBoundary/ActionGate 接入；无真实传感器来源时不得虚构体温、心跳、呼吸等生理值」，验收为「适配器失败不污染内部状态；动作输出有风险/可逆性/权限校验」。
2. M48 拍板（已冻结）：真实 LLM 不塞进 M45/M46/M47；M46 只覆盖感知与行动。
3. M45 范围纪律仍然有效：不新增端口、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件。
4. 路线图 §12 要求每个里程碑回写：契约/端口定义、实现与测试、故障注入/边界证据、总纲与 changelog、手册必要段落、Git 提交与交接件、未实现边界清单。

### 2.2 当前代码与文档证据（已核实）

1. **动作三道门的位置**（已逐处核对）：
   - 决策层：`decision.rs:1164` 用 `ActionGate.authorize(option.candidate())`，拒绝记 `DeniedReason::SafetyGate`；
   - Runtime 授权步：`runtime.rs:4353-4375` 构造 `ActionCandidate`、过 `action_gate.authorize`、审计 `KIND_ACTION_AUTHORIZATION`，通过才发布 `KIND_WORLD_ACTION`；
   - 总线后二次门：`runtime.rs:4874-4878` 从事件 payload 重算 risk/reversible 再过一次门，然后才 `sandbox.execute`（`:4898`）并写学习样本（`:4910` 起）。
2. **动作事件 payload 编码**（`runtime.rs:4378-4386`）：`word(0)=candidate_id`（`u32`，高 32 位空闲）、`word(1)=reversible_bit<<32 | risk.to_bits()`、`word(2)=kind.code()`、`word(3)=goal_id`。**权限位可以零成本放进 `word(0)` 高 32 位**，默认 0 时与现状逐字节相同。
3. **`world_boundary.rs` 有硬性依赖约束**：`tests/world_boundary_tests.rs:122-173` 断言该文件不得出现 `crate::action`、`ActionGate`、`crate::runtime`、`crate::decision`、`SomaticState` 等。**所以适配器闸门不能写进 `world_boundary.rs`，必须是独立模块。**
4. **新模块自动受静态边界保护**：`m39_boundary_tests.rs:474-512` 的 `leaf_and_adapter_modules_hold_no_write_handles` 扫描 `fasti-core/src` 下所有非 store/runtime/lib 模块，断言不出现 11 个写文件 token、不命名 `.fasti`、不实现 store port。新增 `adapter.rs` 天然落在扫描范围内——这正好是「适配器没有写句柄」的静态证据。
5. **端口数与占位集合被锁死**：`contract_tests.rs:507`（`len == 10` + 精确名字序列 + placeholder 集合 `["SelfSocialPort","ModelPort"]`）、`m42b_growth_registry_tests.rs:386`、`m42c_growth_persistence_tests.rs:53`、`m43_identity_{acceptance,decision,persistence}_tests.rs:228/401/178`。M46 不得新增端口，也不得把 `ActionPort` 改成 Placeholder。
6. **crate 里没有 `Box<dyn>`**（全仓 grep 零命中），Runtime 已是四泛型（`Runtime<S, G, L, M2>`），M40 的可插拔先例是泛型 builder（`with_l6_model<M2: L6ModelPort>`）。给 Runtime 再加一个泛型会波及全部构造器与测试里的类型标注，因此适配器槽采用 `Option<AdapterSlot>`（内部 `Box<dyn WorldAdapter>`），默认 `None`。
7. **构造器收口**：`new` / `with_store` / `with_stores` / `with_all_stores` / `with_plain_store` 最终都汇到 `new_with_projections` 的一个结构体字面量（`runtime.rs:596-620`）；`with_l6_model` 会解构 Runtime 全部字段（`:646` 起），新增字段必须同步补进解构模式。`RuntimeStats` 用 `Default` 构造（`:601`），加字段安全。
8. **审计与拒绝原因可安全扩展**：`event.rs` 的 `KIND_*` 到 50，无任何测试断言种类数量或上界；`DeniedReason`（`decision.rs:683-692`）30 处引用全是构造与比较，没有穷尽 `match`。但 M46 仍**不改决策层**（见拍板 3）。
9. **生理值守卫现状**：`somatic.rs:107-118`（Thermal → `UnsupportedField`）、`port_contracts.rs:264-267`（映射 `PortError::Unavailable`）、`somatic.rs:234`（Thermal bounds `(0.0, 0.0)`）。
10. **ci-smoke 基线会产生拒绝动作**：`AutonomyReport` 有 `decision_safety_denied` 计数（`fasti-autonomy/src/lib.rs:202`），说明默认路径里存在被安全门拒绝的候选。**因此任何既有审计 payload 的编码改动都会让 trace hash 漂移**——这是 M46 的硬约束来源。
11. **M45 遗留的时间基准**：`clock.rs:10-15` 的 `LogicalClock::new` 从 0 起，跨进程重启后时间回退；M45.5 已用 `updated_at_ns = max(既有高水位, 本次观测时间)` 保证可恢复，跨文件水位比对仍有偏差（手册 §19.6 登记）。

### 2.3 按两条验收逐项核对

| 验收条 | 现状 | 缺口 |
| --- | --- | --- |
| 适配器失败不污染内部状态 | 无适配器概念；动作发布后内部立即提交 | 缺接入契约、缺失败隔离、缺「外部失败 ⇒ 内部零变化」顺序约束 |
| 动作输出有风险/可逆性/权限校验 | 风险 ✓（`risk <= 0.8`）、可逆性 ✓（payload bit32 + 二次门）、权限 ✗ | 权限维度完全缺失；且三闸目前不可归因（只有一个 bool） |

## 3. 自主拍板

### 3.1 不接真实硬件/SDK/C/C++ 驱动，只交付接入契约

M46 只做「契约 + 失败隔离 + 三闸」，用**确定性故障适配器**（脚本化，进程内）验证。无真实传感器来源时不得虚构体温、心跳、呼吸；crate 冻结不新增第三方依赖/SDK/网络/异步/线程，真实驱动也无法在 core 内落地。真实驱动接入留到有真实环境与部署形态时，与 M48.1 进程外异步协议同批评估。

### 3.2 不新增端口，扩展既有 WorldPort / ActionPort 语义

端口数被四处测试锁死为 10。适配器是 `WorldPort` 的**外部实现方**，核心只认 trait；`all_port_contracts()` 只更新 `WorldPort` / `ActionPort` 的 `failure_semantics` 与 `ActionPort` 的 inputs 说明，端口数与 placeholder 集合不变。

### 3.3 权限是部署授权，不是决策输入（不改决策层）

权限在 **Runtime 授权步 + 适配器闸门**两处裁决，决策层（`decision.rs`）不动、不新增 `DeniedReason`。

- 利：默认路径决策语义与 trace 完全不变；权限与部署配置绑定，语义更正确（权限是「谁被允许产生外部效果」，不是「哪个候选更好」）。
- 弊：决策层看不到权限拒绝，由 Runtime 侧审计事件承载。

### 3.4 默认路径零改动是硬约束

无适配器时：动作 payload `word(0)` 仍等于 `candidate_id`（权限位为 0）、不产生任何新审计事件、不改任何既有审计 payload、不新增报告字段。判据：ci-smoke trace hash `10618009838705198424` 不漂移、753 项测试基线只增不减。

### 3.5 外部效果先于内部提交

有适配器且动作被授权为 External 时，顺序改为「三闸 + 种类授权 + 转发适配器 → 成功才执行沙箱 / 写学习样本 / 推进目标」；外部失败 ⇒ **内部零变化**（只有适配器计数与审计事件）。

- 利：外部失败不会被内部当成成功经验学进去。
- 弊：外部副作用已发生而内部提交失败时，会出现「外部已做、内部未记」。不做分布式事务，用适配器回执 `evidence` + 审计事件留痕。

### 3.6 外部时间戳只进审计；不修跨进程逻辑时钟

`AdapterPercept.observed_ns` 只写入 `KIND_ADAPTER_PERCEPT` 审计 payload，不进 `.fasti` 行、不参与内部水位；内部事件仍用逻辑时钟。**M45 遗留的跨进程时钟不连续本轮不修**：M46 仍无真实部署形态，修时钟要动核心不变量并威胁刚冻结的 753/trace 基线，而该缺陷已被 M45.5 的钳制降级为「可观测性偏差」而非「不可恢复」。

### 3.7 生理值纪律：类型上不给通道

`AdapterPercept` 不提供任何生理字段；适配器输出只能经 `WorldBoundary::inject` 进入（内容是不透明 `u64`），不得触达 `SomaticState` 写入口；`Thermal` 继续 `Unavailable`。静态证据由 `leaf_and_adapter_modules_hold_no_write_handles` 覆盖，动态证据由新测试覆盖（注入前后躯体快照不变）。

### 3.8 伪造外部动作必须拒绝

事件声明 External 但当前无适配器或种类未授权 ⇒ 拒绝 + 计数 + 审计。这条堵住「把权限位写进 payload 就能绕过闸门」的路。

### 3.9 driver 不接线适配器

M46 不在 `fasti-autonomy` 里挂任何适配器，也不给 `AutonomyReport` 加字段（无真实硬件；挂假适配器会污染长稳与 trace 基线）。可运维证据走独立脚本 + example，不进 CI 主门禁的 soak/ci-smoke 路径。

### 3.10 适配器故障注入进 CI 主门禁（与 M45 相反）

M45 的 OS 层故障注入需要 `chmod`、影响环境，所以不进 CI。M46 的适配器故障是**进程内确定性故障**，纳入 `cargo test` 主门禁更划算：每次 CI 都验证「失败不污染内部状态」。

## 4. 冻结的 M46 契约方向

1. **动作三闸可归因**：`ActionGate::authorize_with(candidate, permission, granted) -> Result<(), AuthorizationDenial>`，`AuthorizationDenial` 为封闭枚举（`Risk` / `Irreversible` / `Permission`）；既有 `authorize(candidate) -> bool` 语义不变（等价于 `Internal` + 已授权）。
2. **权限模型**：`ActionPermission { Internal, External }`；`ActionGrant` 为按 `ActionKind` code 的位掩码（默认空 = 不授权任何外部效果）；动作事件 `word(0)` 高 32 位携带 permission code。
3. **适配器契约**：`WorldAdapter` trait（`perceive` / `act`）、`AdapterPercept`（含 `observed_ns`，无生理字段）、`AdapterReceipt`、`AdapterError` 封闭枚举（`Timeout` / `Unavailable` / `ProtocolMismatch` / `OutOfRange` / `DirtyData` / `Refused`）、`AdapterSlot`（适配器 + 授权 + 计数）。
4. **失败隔离**：感知侧校验失败或适配器报错 ⇒ 不入内部队列、不消耗事件 ID、只计数；行动侧外部闸门失败 ⇒ 不执行沙箱、不写学习样本、不推进目标、只计数 + 审计。
5. **审计**：新增 `KIND_ADAPTER_PERCEPT` / `KIND_ADAPTER_FAULT` / `KIND_ADAPTER_ACTION`（51/52/53），**仅在有适配器时产生**。

## 5. 拆分工单

### M46.1 现状复核与工单冻结

本文档；路线图 M46 段补冻结与范围纪律。

### M46.2 动作三闸：权限维度与可归因拒绝

`action.rs` 新增 `ActionPermission`、`ActionGrant`、`AuthorizationDenial`、`authorize_with`；既有 `authorize` 保持原语义并加测试锁定等价性；不改 `decision.rs`。

### M46.3 适配器接入契约

新增 `crates/fasti-core/src/adapter.rs`：`WorldAdapter` trait、`AdapterPercept`、`AdapterReceipt`、`AdapterError`（封闭枚举 + `code()`）、`AdapterSlot`、`AdapterCounters`、感知校验纯函数（协议版本 / observer_id≠0 / threat 有限且 ∈[0,1] / role 合法）；`lib.rs` 导出；模块内不得出现写文件 token、`.fasti` 字面量或 store port 实现。

### M46.4 Runtime 接线与失败隔离

Runtime 增可选适配器槽（`Option<AdapterSlot>`，默认 `None`）；`handle()` 在沙箱提交**之前**插入外部闸门（External 且已授权 → 三闸 + 种类授权 + 转发；失败 ⇒ 内部零变化）；未授权/伪造 External 拒绝；`pump_adapter()` 感知注入（校验通过才 `WorldBoundary::inject`）；三个新审计事件；`with_l6_model` 解构同步补字段。

### M46.5 验收测试与静态边界

新增 `crates/fasti-core/tests/m46_adapter_tests.rs`：三闸归因；四类适配器故障后内部状态零变化；感知校验不消耗事件 ID；外部时间戳只进审计；生理值纪律（躯体快照不变 + Thermal 仍 `Unavailable`）；伪造 External 被拒；无适配器行为不变。既有 `m39_boundary_tests` / `world_boundary_tests` / 端口计数测试保持绿。

### M46.6 演练脚本、文档矩阵与 Git/CI 收口

`scripts/adapter-drill.sh` + `fasti-bench` example 输出 `ADAPTER_DRILL: passed=... scenarios=N/N`；手册新增 M46 段；工单 §10 拍板回写；总纲升 v0.55、注册表、路线图 M46 收口；交接件。

## 6. 全局验收口径

1. 三闸可归因：风险 / 不可逆 / 权限三类拒绝各有封闭原因码与审计事件。
2. 适配器失败不污染内部状态：`AdapterError` 各类型注入后，内部 world 队列、`accepted_inputs`、躯体快照、学习账本、目标账本、记忆计数零变化（除适配器计数与审计事件）。
3. 感知校验：NaN / 越界 threat / `observer_id == 0` / 协议版本不符 / role 非法 ⇒ 边界拒绝，不入内部队列、不消耗事件 ID。
4. 外部时间戳只进审计：`observed_ns` 出现在 `KIND_ADAPTER_PERCEPT` payload，不出现在任何 `.fasti` 行、不参与内部水位。
5. 无适配器行为不变：ci-smoke trace hash `10618009838705198424` 不漂移；测试基线 753 只增不减。
6. 门禁：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`bash scripts/ci-smoke.sh`、`git diff --check` 全绿。

## 7. 明确不做

- 真实硬件、外部 SDK、C/C++ 驱动、网络端点、异步、线程、第三方依赖。
- 新增端口（仍 10 个）、第四个主状态文件、`.fasti` 行格式改动、schema 迁移。
- 任何生理值来源（体温、心跳、呼吸）；`Thermal` 继续 `Unavailable`。
- 跨进程持久逻辑时钟（见 3.6）。
- driver 接线与报告字段扩展（见 3.9）。
- 决策层权限语义、`DeniedReason` 扩展、既有审计 payload 编码改动。
- 指标导出、观测面板、自动修复、分布式事务或外部副作用补偿。

## 8. 风险与回滚

1. **动作 payload 编码**：只在 `permission != Internal` 时写 `word(0)` 高位，默认零变化；用测试锁定「无适配器时 `word(0) == candidate_id`」。
2. **Runtime 新增字段**：`with_l6_model` 会解构全部字段，必须同步补；漏补会编译失败（不会静默）。
3. **`Box<dyn WorldAdapter>` 是 crate 内首例**：与 M40 的泛型 builder 先例不同。取舍是「不动 Runtime 泛型签名、不波及全部构造器与测试类型标注」；代价是失去静态单态化。默认 `None` 时无任何运行时影响。
4. **外部先于内部提交的顺序**（3.5）会改变有适配器时的行为，但无适配器时是纯 no-op。
5. **回滚**：M46 改动集中在 `action.rs`（新增 API，不改既有 `authorize`）、新模块 `adapter.rs`、`runtime.rs` 三处插入与一个可选字段；`git revert` 对应提交即可回到 M45 收口态（`f5f34b0`）。

## 9. 实施回写（M46.6）

### 9.1 实跑后对工单预期的修正

1. **`adapter.rs` 单测为 7 项**（§5 M46.3 预期 6 项）：多出的一项锁定 `ActionGrant` 对越界种类码的忽略行为。
2. **「不消耗事件 ID」口径修正**：被拒绝/故障的感知帧会各写一条故障审计，而审计事件由 `LogicalClock::make_event` 分配 ID，因此它们**会**消耗逻辑时钟 ID。修正后的可断言口径是「被拒绝的帧不创建任何世界输入事件、不进入内部队列」，由 `invalid_percepts_and_adapter_faults_never_enter_internal_state` 锁定「合法帧的世界事件 ID 紧跟在故障审计之后」。默认路径无适配器 ⇒ 无故障审计 ⇒ ID 分配与 M45 逐位一致（ci-smoke trace hash 未漂移）。
3. **静态守卫真实拦截**：`m42c_growth_persistence_tests` 与 `m43_identity_acceptance_tests` 对 `crates/fasti-core/src` 做全量小写扫描，禁止 `sdk` / `tokio` / `reqwest` / `hyper` / `async fn` / `.await` / `http://` / `https://` / `api_key` / `identity.fasti` / `growth.fasti`（含注释）。`adapter.rs` 文档注释里的「外部 SDK」措辞被拦下，已改为「外部驱动或第三方运行时」。这不是误报：M46「不接真实硬件/SDK」的纪律由此获得静态强制。
4. **世界输入事件不进审计**：`pump_adapter` 只写 `KIND_ADAPTER_PERCEPT`，其 payload `word(2)` 记录被注入的世界事件 ID 作为关联；与 `inject_world_envelope` 会把事件写进审计不同。这是有意为之，避免在适配器路径上改变审计结构。
5. **内部边界拒绝码**：队列容量满记 101，其他记 102（按 `PortError::Capacity` 判定）。
6. **顺带修掉的真实缺陷**：旧 `ActionGate::authorize` 在「风险为 NaN + 动作可逆」时会放行（`NaN <= 0.8` 为 false 但 `|| reversible` 为 true）；`authorize_with` 改为先判风险合法性（非有限或越出 [0,1] 一律拒绝），再判风险/可逆性。
7. **本轮不新增稳定条款 ID**：M46 的契约由代码类型（`WorldAdapter` / `AdapterPercept` / `AdapterError` / `ActionGrant` / `AuthorizationDenial`）与本工单 §4 冻结方向承载；在没有真实外部系统之前，不在总纲里为接入面写 `SPEC-*` 条款。真实驱动接入（M48.2）时再评估是否升格。

### 9.2 验收对账（§6 → 承载测试）

| §6 验收条 | 承载测试 | 读数 |
| --- | --- | --- |
| 1 三闸可归因 | `action.rs` 7 项单测；`m46_adapter_tests::grant_mask_limits_which_kinds_reach_the_adapter`、`unauthorized_external_action_never_reaches_adapter_or_internal_state` | 权限 / 风险 / 不可逆三类拒绝各有封闭码与 `KIND_ADAPTER_FAULT` 审计 |
| 2 适配器失败不污染内部状态 | `adapter_action_faults_leave_internal_state_untouched`（Timeout / Unavailable / DirtyData / Refused）、`invalid_percepts_and_adapter_faults_never_enter_internal_state` | 沙箱计数、学习账本、目标账本、记忆计数、躯体快照、输出队列全部零变化 |
| 3 感知校验 | `invalid_percepts_and_adapter_faults_never_enter_internal_state`、`boundary_rejection_is_counted_when_internal_queue_is_full` | 协议版本 / NaN threat / `observer_id == 0` / role 非法 / 队列满均被拒，不入内部队列 |
| 4 外部时间戳只进审计 | `external_timestamps_stay_in_audit_payload_only` | `observed_ns` 只在 `KIND_ADAPTER_PERCEPT` payload `word(0)`；事件自身 `time_ns` 仍是内部逻辑时钟 |
| 5 无适配器行为不变 | `default_path_is_unchanged_without_adapter`、`forged_external_permission_is_rejected_without_adapter`；ci-smoke | trace hash `10618009838705198424` 未漂移；测试基线 753 → 775 只增不减 |
| 6 门禁 | 本地五项 + `bash scripts/adapter-drill.sh` | 见 §9.3 |

### 9.3 门禁读数（最终树）

- `cargo fmt --all -- --check`：0
- `cargo check --workspace --all-targets`：0（0 warning）
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**775 passed / 0 failed / 0 ignored**（53 个 `test result` 块；fasti-core lib 448）
- `bash scripts/ci-smoke.sh`：0（trace hash `10618009838705198424` 未漂移，`CI_SMOKE_MANIFEST` 已输出）
- `git diff --check`：0
- `bash scripts/adapter-drill.sh`：`ADAPTER_DRILL: passed=true scenarios=10/10`
- 本机无 `cargo-clippy` 组件，任何文档不得写「本地 clippy 通过」。

### 9.4 M46 遗留（只登记）

- 真实硬件 / 驱动 / 进程外协议未接（M48.2 与 M48.1）；`observed_ns` 不进内部水位，跨进程逻辑时钟不连续仍未修（M45 遗留③）。
- 外部已做而内部提交失败的不一致不做补偿（§3.5），只靠回执 `evidence` 与审计留痕。
- `Box<dyn WorldAdapter>` 是 crate 内首例动态分发，失去静态单态化；默认 `None` 时无运行时影响。
- 适配器计数未进 `AutonomyReport`、driver 未接线（§3.9）：生产 loop 不会挂适配器，适配器只能由测试与演练显式挂载。
