# M48 工单 · L6 进程外真实模型接入

> 冻结日期：2026-12-05。本轮只做 **M48.1 进程外异步协议**（前置，不接真实模型）；
> **M48.2 真实模型进程外适配器接入** 另行拍板，不在本轮范围。

## 1. 大白话目标

现在 L6 模型通道只有一种调用方式：**问一句、立刻拿到答案**（同步 `evaluate`）。
进程内的占位/脚本适配器这样没问题，但如果有一天真的把模型放到进程外，
"立刻拿到答案"就意味着整个 tick 循环要停下来等一个不知道什么时候回来的东西——
逻辑熔断和逻辑时钟的确定性会同时失效。

M48.1 要做的不是接模型，而是**先把"问出去"和"收回来"之间的规矩定死**：
每个请求有唯一编号和快照指纹，回答必须能对上原请求，必须在逻辑有效期内回来，
超时之后回来的回答一律作废、什么都不许改，同一个回答来两次只算一次，
模型进程死了也不许影响 L0–L5，回答里的候选仍然只能走现在那道权限门。
规矩由纯协议 + 占位实现 + 静态边界测试证明，**不引入网络、SDK、账号或 API key**。

## 2. 现状实读（2026-12-05，全部经源码核对）

### 2.1 同步调用链

| 位置 | 事实 |
| --- | --- |
| `crates/fasti-core/src/l6_model.rs:188-205` | `trait L6ModelPort { protocol_version / model_version / status / is_placeholder / evaluate }`；`evaluate(&mut self, &L6ModelRequest) -> Result<L6ModelResponse, L6ModelFaultReason>` 是**同步**签名，注释明确"必须立即返回，不得阻塞 wall-clock I/O、不得改 runtime 状态" |
| `crates/fasti-core/src/l6_model.rs:207-250` | `PlaceholderL6ModelPort`：`status()` 报 `Unavailable` + `AdapterUnavailable`；`evaluate` 先查协议版本与快照 schema 版本，再返回 `AdapterUnavailable` |
| `crates/fasti-core/src/l6_model.rs:252-314` | `ScriptedL6ModelPort`：按调用顺序弹出脚本响应，耗尽后弃权 |
| `crates/fasti-core/src/l6_model.rs:97-134` | `L6ReadOnlySnapshot::fingerprint()`（FNV-1a 64，覆盖 runtime/self/other/mirror 快照）与 `L6ModelRequest::snapshot_fingerprint()` 已存在，可直接复用 |
| `crates/fasti-core/src/runtime.rs:3504-3534` | `run_l6_model_lane`：占位端口直接 `OpenSkip`；否则 `l6.prepare_call()` 取预算 → 造只读快照 → `l6_model.evaluate(&request)` → `l6.record_response(...)` |
| `crates/fasti-core/src/runtime.rs:3576-3580` | `tick()` 内唯一调用点：`due_lanes` 含 `LaneId::L6Model` 时调用一次，返回的 `L6CallReport` 被丢弃 |
| `crates/fasti-core/src/l6_coordinator.rs:269-291` | `prepare_call`：扫过期 → `l6_ticks += 1` → 熔断器 `before_call` → 返回 `L6CallBudget { l6_tick, logical_deadline_tick = l6_tick + 1, logical_budget_ticks = 1 }` |
| `crates/fasti-core/src/l6_coordinator.rs:301-398` | `record_response` + `validate_response`：`Unavailable` 健康 → 适配器故障；协议版本/快照指纹/草稿数/结局一致性任一不符 → `InvalidRequest`；草稿由 `stamp_draft` 覆写来源、提示版本、模型版本与输入指纹后入 `BoundedL6ProposalQueue` |
| `crates/fasti-core/src/l6_coordinator.rs:400-434` | `record_fault`：熔断器 `on_failure`，连续 3 次开路，冷却 `300_000_000 ns` 逻辑时间后 `HalfOpen` 只放一次 probe |
| `crates/fasti-core/src/l6_proposal.rs:14-20,311` | 队列容量 `L6_MAX_PROPOSALS = 32`、终态审计 32、`submit(now_ns, draft)` |
| `crates/fasti-core/src/l6_proposal.rs:30-45` | `L6ProposalSourceCategory` 现有 8 值（0–7），无进程外来源 |
| `crates/fasti-core/src/stable_provenance.rs:32-73` | `StableProvenanceSource` 现有 14 值（0–13），`from_code` 未知码返回 `None` |
| `crates/fasti-core/src/runtime.rs:2285-2304` | `map_source(L6ProposalSourceCategory) -> StableProvenanceSource` 为穷尽 `match` |

### 2.2 守卫面（新增代码必须同时满足）

| 守卫 | 位置 | 约束 |
| --- | --- | --- |
| L6 三模块禁写者/阻塞 token | `tests/m40_model_port_tests.rs:427-466` | `l6_model.rs`/`l6_proposal.rs`/`l6_coordinator.rs` 生产区禁 `Publisher`、三个 StorePort、`MemoryHistory`/`GoalLedger`/`LearningLedger`、`SelfModel`/`OtherModel`/`SocialMirrorModel`、`ActionGate`/`WorldBoundary`、`async`/`await`/`tokio`/`reqwest`/`hyper`/`sdk`；禁子串 `std::fs`/`std::thread`/`.fasti`/`http`/`https` |
| 语言/L6 模块追加禁词 | `tests/m42a_stable_provenance_tests.rs:640-690` | 上述模块再禁 `String`、`score` |
| 全量 `src` 小写扫描 | `tests/m42c_growth_persistence_tests.rs:60-91`、`tests/m43_identity_persistence_tests.rs:186-215`、`tests/m43_identity_decision_tests.rs:405-428` | `crates/fasti-core/src/**/*.rs`（含注释与 `#[cfg(test)]`）禁 `growth.fasti`/`identity.fasti`/`reqwest`/`hyper`/`tokio`/`async fn`/`.await`/`http://`/`https://`/`api_key`/`sdk` |
| 写文件与状态文件名 | `tests/m39_boundary_tests.rs:289-512` | 非授权模块禁 11 个写文件 token、禁引号内 `.fasti`、禁 `impl ... StorePort for`；第四状态文件名零命中 |
| 关系句柄与标签模块 | `tests/m44_contrast_tests.rs:461-545` | 非白名单模块禁 `OtherRelationshipRef`/`relation_weight_bp`/`other_relation_key`/`relationship_refs`/`relationship_ref(`/`OtherIdentityState`；标签模块非测试区禁引用 `other_model` |
| 端口与依赖 | `tests/contract_tests.rs:506-560`、`tests/m40_model_port_tests.rs:469-505` | 端口必须 10 个、placeholder 集合必须 `["SelfSocialPort","ModelPort"]`；`fasti-core` `[dependencies]` 必须为空；各 crate manifest 禁 `tokio`/`reqwest`/`async-std`/`http`/`hyper`/`sdk` |
| M47 矩阵 | `tests/m47_traceability_tests.rs` + `ci.yml` | 12 卷矩阵必须与词典一致、指针必须存在、禁止宣称词零命中；`scripts/traceability_matrix.py --check` 必须通过 |

### 2.3 本轮不可触碰的基线

- ci-smoke `trace_hash` = `10618009838705198424`（不得漂移）；`trace_hash_v2` = `5998511994638005331`、`trace_hash_version` = 1。
- workspace 测试基线 **787 passed / 0 failed / 0 ignored**（54 个 `test result` 块）。
- `L6ModelPort::evaluate` 同步签名与 `l6_model.rs` 全部内容**保持不变**（M40 冻结模块）。
- 既有审计 payload 编码不变；`.fasti` 行格式与三状态文件家族不变；不新增第四个主状态文件。
- 端口 10 个、placeholder 集合 `["SelfSocialPort","ModelPort"]`、组件计数 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌。
- 门槛口径：门槛 7 部分成立、门槛 8 无任何结论。

## 3. 自主拍板（利弊已记录）

1. **新增独立模块 `l6_outbound.rs`，`l6_model.rs` 一个字节不改。**
   利：M40 冻结模块与既有同步语义零风险；协议边界独立可审。弊：类型要在两个模块间共享（复用 `L6ReadOnlySnapshot`/`L6ProposalDraft`/`L6ModelHealth`/`L6ModelOutcome`/`L6ModelFaultReason`，不重复定义）。
2. **进程外端口由调用方按 tick 注入，Runtime 不持有进程外句柄。**
   入口为 `Runtime::tick_with_outbound_model(now_ns, &mut dyn L6OutboundModelPort)`；`tick()` 保持原样、默认路径零改动。
   利：不加泛型参数（`Runtime<S,G,L,M>` 被 `fasti-autonomy` 等处引用）、不用 `Box`、宿主进程崩溃时核心侧没有需要清理的句柄；默认 tick 行为与 trace hash 完全不变。弊：调用方必须自己保证每 tick 传入同一个端口（进程外适配器的生命周期由宿主负责）。
3. **装了进程外端口的 tick 不再调用同步 `evaluate`。**
   利：一个模型不能同时被两条通道调用；不会出现"同一个 tick 既同步问一次又异步问一次"。弊：同时装同步模型端口与进程外端口时，同步端口在该 tick 被忽略（写入文档）。
4. **逻辑有效期只用逻辑 tick，不用 wall-clock。**
   `L6_OUTBOUND_WINDOW_TICKS = 2`：第 T 次 lane 签发的请求，最迟在 T+2 收集；T+3 起一律作废。
   利：完全确定性、可重放，跨机器一致。弊：真实模型的墙钟延迟与逻辑 tick 无对应关系，窗口必须由宿主侧保证"在窗口内把结果送回来"，否则表现为过期丢弃（这是刻意的保守失败）。
5. **过期 / 重复 / 未知 ID / 指纹不符 / 模型版本不符 / 协议版本不符 → 只记观测计数，不改任何语义状态。**
   不入候选队列、不动熔断器、不发审计事件、不写稳定状态。
   利：满足"超时请求不得改状态"，且一次迟到或重传不会把健康模型打成 Open；判定全部可归因到封闭枚举。弊：**永不响应的适配器不会打开熔断器**——由"pending 有界 + 过期计数 + `submit` 失败仍驱动熔断"兜底，运维侧需对 `expired_requests` 告警（写入 M48.1 运维口径）。
6. **熔断器只由两类可归因事件驱动**：`submit` 失败（立即故障码），以及"已关联、在窗口内"的响应内容不合法（健康 `Unavailable`、结局与草稿不一致、草稿数超容量）。
   利：与 M40 降级语义一致，区分"传输现象"与"模型能力故障"。弊：无法关联的垃圾响应只涨计数，不产生降级（记为已知限制）。
7. **账本有界 + 请求 ID 不复用。**
   `L6_MAX_PENDING_REQUESTS = 2`、`L6_MAX_TERMINAL_RECORDS = 16`；`request_id = (session_nonce << 32) | 序号`，序号单调递增、终态记录淘汰后也不复用；`session_nonce` 默认 0，由宿主握手提供（M48.2 责任）。
   利：内存有上界、幂等判定可覆盖合理时间窗、跨进程混淆有缓解手段。弊：终态环淘汰后，非常晚的重复响应会被判为 `UnknownRequest`（同样不改状态，安全）。
8. **来源枚举追加 `OutOfProcessAdapter`（`L6ProposalSourceCategory = 8`、`StableProvenanceSource = 14`）。**
   利：进程外来源在 provenance 里可区分，不会把进程外模型伪装成脚本适配器；旧文件与旧码全部照旧可解码（additive）。弊：这是对持久枚举**词表**的追加（M48.1 边界写的是"不改稳定 DTO"）；默认路径永不产生该值，M48.1 不落盘任何 14 码，回滚 = 删枚举项，无需迁移。
9. **lane 内固定顺序：先过期 → 再收集并判定 → 最后视容量签发新请求。**
   利：同一 tick 内判定顺序确定，可逐位重放。弊：同 tick 内"刚签发就收到回答"不可能（回答最快下一 tick 到），这是刻意的单向流水。
10. **新增一条稳定条款 `SPEC-L6-07`**（进程外响应必须关联原请求、落在逻辑有效期内、模型版本一致，否则不得改变任何状态；重复响应幂等）。
    利：这是新的硬约束，应进 §9 稳定条款索引而不是只留在工单里。弊：条款数增加（本轮 1 条）。
11. **M48.2 不在本轮。** 真实模型接入需要外部宿主进程、账号/密钥、成本与隐私边界，以及"可重放部分与不可重放部分分离 + 独立 trace hash + 快照指纹与幂等校验"的双轨门禁；本轮不具备条件，只登记前置。

## 4. 交付物

| 交付物 | 位置 |
| --- | --- |
| 协议模块（类型、端口 trait、占位与脚本端口、有界账本、只读统计） | `crates/fasti-core/src/l6_outbound.rs` |
| 协调器接线（签发 / 过期 / 收集判定 / 来源戳） | `crates/fasti-core/src/l6_coordinator.rs` |
| 来源枚举追加 | `crates/fasti-core/src/l6_proposal.rs`、`crates/fasti-core/src/stable_provenance.rs` |
| Runtime 接线（`tick_with_outbound_model`、deferred lane、`map_source` 新分支） | `crates/fasti-core/src/runtime.rs` |
| 导出 | `crates/fasti-core/src/lib.rs` |
| 验收与静态边界测试 | `crates/fasti-core/tests/m48_outbound_tests.rs` |
| 工单与实施回写 | `prototype/m2/docs/M48-WORK-ORDERS.md` |
| 总纲 v0.57 + `SPEC-L6-07` | `docs/architecture-design-spec.md` |
| 注册表协议面小节 | `docs/component-registry.md` |
| 路线图 M48 收口行 | `prototype/m2/docs/M26-ROADMAP-2026-12-03.md` |
| 运维口径 | `prototype/m2/docs/MAINTENANCE-OPERATIONS.md` |
| 交接件 | `/home/user/Doubao/chats/3845398006262272/HANDOFF-2026-12-05-M48.1.md` |

## 5. 拆分工单

| 工单 | 内容 | 验收 |
| --- | --- | --- |
| M48.1.1 | 现状复核与工单冻结（本文件 §1–§8） | 现状表每条可回指源码行；守卫面清单完整 |
| M48.1.2 | 协议类型、端口 trait、占位与脚本端口、有界账本、只读统计 | 模块单测覆盖 ID 唯一、指纹绑定、窗口过期、幂等、有界、来源戳；模块内零禁用 token |
| M48.1.3 | 协调器与 Runtime 接线（含来源枚举追加） | 默认 `tick()` 行为与统计零变化；`tick_with_outbound_model` 走 deferred lane；`map_source` 穷尽匹配编译通过 |
| M48.1.4 | 验收与静态边界测试 | 九条验收（§6）逐条有测试；静态边界与端口/依赖/签名冻结断言通过 |
| M48.1.5 | 文档回写与矩阵复核 | 总纲 v0.57、`SPEC-L6-07`、注册表、路线图、手册；`traceability_matrix.py --check` 仍通过 |
| M48.1.6 | 门禁、分提交 push、远端 CI 核验、交接件 | fmt / check / test / ci-smoke / `git diff --check` / 矩阵检查全绿；远端 CI success；交接件交付 |

## 6. 全局验收（逐条必须有测试）

1. **请求唯一 ID**：同一账本内 `request_id` 严格递增且不复用；不同 `session_nonce` 的 ID 空间不相交。
2. **快照指纹绑定**：响应指纹与原请求不一致 → `FingerprintMismatch`，状态零变化。
3. **响应必须关联原请求**：未知 `request_id` → `UnknownRequest`，状态零变化。
4. **模型版本**：`expected_model_version != 0` 且响应版本不符 → `ModelVersionMismatch`，状态零变化。
5. **逻辑有效期**：超过窗口的请求先被标记为终态 `Expired`；此后到达的迟到响应不得入队、不得改熔断器、不得发审计事件、不得写稳定状态（文件字节不变）。
6. **重复响应幂等**：同一 `request_id` 的第二次响应 → `DuplicateIgnored`，候选不重复提交、计数不重复累计。
7. **模型进程崩溃不影响 L0–L5**：端口接受签发但永不回答（以及 `submit` 直接故障）两种情形下，事件仍被处理、队列照常排空、无 panic、无稳定状态写入，过期计数增长。
8. **输出仍经现有权限门控**：被接受的响应草稿仍进 `BoundedL6ProposalQueue`（32 上界、来源/提示版本/模型版本/输入指纹由 Runtime 覆写），未走既有提升门控前不得进入稳定状态。
9. **默认路径零漂移**：不传进程外端口时，`tick()` 行为、`l6_stats()` 与 M40 基线一致；ci-smoke `trace_hash` 不变；`L6ModelPort::evaluate` 签名与 `l6_model.rs` 内容不变。

## 7. 明确不做

- 不接真实模型、不引入网络 / SDK / 账号 / API key / 第三方依赖 / 线程 / 异步运行时。
- 不改 `L6ModelPort::evaluate` 同步签名，不改 `l6_model.rs`。
- 不改既有审计 payload 编码、不改 `.fasti` 行格式、不新增第四个主状态文件、不新增持久字段。
- 不新增端口（仍 10 个）、不改 placeholder 集合、不改组件计数与门槛口径。
- 不把语言通道（M41）改成进程外；M48.1 只覆盖模型通道。
- 不实现 M48.2，不产生任何真实模型输出，不宣称门槛 8。

## 8. 风险与回滚

| 风险 | 控制 | 回滚 |
| --- | --- | --- |
| 默认路径被无意改动导致 trace hash 漂移 | 进程外通道只在显式 `tick_with_outbound_model` 下启用；默认 `tick()` 分支不变；门禁跑 ci-smoke 比对 `trace_hash` |  revert 接线提交即可，默认路径无状态残留 |
| 新模块触碰守卫扫描（`async`/`http`/`String`/`sdk` 等） | 模块内注释与标识符一律避开禁用词；静态边界测试自查 | 改命名或删模块 |
| 来源枚举追加影响持久解码 | additive：旧码照旧解码；默认路径不产生新码；M48.1 不落盘新码 | 删枚举项与 `map_source` 分支（无迁移） |
| 过期/重复响应被误当作模型故障 | 判定与熔断解耦（§3.5/§3.6）；封闭枚举可归因 | 调整判定表 |
| 永不响应的适配器不触发熔断 | pending 有界 + 过期计数 + `submit` 失败驱动熔断 + 运维告警口径 | M48.2 宿主侧健康探测补齐 |
| 跨进程请求 ID 混淆 | `session_nonce` 由宿主握手提供；指纹绑定兜底 | M48.2 强制非零 nonce |

## 9. 实施回写（2026-12-05，M48.1.1–M48.1.6 全部完成）

### 9.1 实跑修正（相对 §3 拍板与 §4 交付物）

1. **新增两个只读/握手访问器**（§4 交付物表未列，实现时补上）：`Runtime::l6_outbound_terminal_disposition(request_id)`（查终态环里的结算处置，用于排障与验收）与 `Runtime::set_l6_outbound_session_nonce(nonce)`（§3.7 要求的宿主握手入口，M48.2 必须用非零 nonce）。协调器相应加 `pub(crate) outbound_ledger_mut()`。两者都不改判定、不改默认路径。
2. **发现并记录 `OPEN-M48-2A`（已核实，非缺陷）**：进程外响应必然比签发快照晚至少一个逻辑 tick，而 `L6ReadOnlySnapshot::fingerprint()` 含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`（`l6_model.rs` 的 `StableHash for RuntimeSnapshot` 写入 `time_ns`），因此**任何进程外候选都无法通过 `promote_memory_proposal` 的快照新鲜度门**——实测 `Err(SnapshotExpired)`、状态文件零变化、信封保持 `Pending`。M48.1 **不做**「入场时刻重绑定」：那会把信封指纹从「模型看到的就是这个状态」降级为「入场时刻的状态」，并需要新增审计字段、触碰既有审计 payload 编码（会威胁 ci-smoke trace hash 基线）。该问题登记为 **M48.2 的前置设计决策**，两个候选方案：① 入场时刻重绑定 + 双指纹审计；② 把窗口收紧到同一逻辑处理窗口内的同步往返。
3. **`l6_ticks` / `evaluations` 的口径说明**：deferred lane 复用 `prepare_call`，因此装了非占位进程外端口的 tick 会递增 `l6_ticks` 与 `evaluations`（表示「准备了一次调用」），而占位端口在 `prepare_call` 之前就返回。语义计数（`proposals_submitted` / 故障计数 / 熔断）在两种情况下都必须保持干净，`m48_outbound_tests.rs` 按此断言。
4. **内容校验口径与 §3.6 一致**：草稿数超过候选区容量（32）按**内容故障**处理（`InvalidRequest` + 熔断），不是逐条容量拒绝；候选区自身的 `CapacityRejected` 仍是既有降级路径。
5. **`admit` 判定顺序按 §3.5 固定**：协议版本 → 终态重复 → 未知 → 窗口 → 指纹 → 模型版本；只有 `Admitted` 结算请求，其余全部是观测，请求保持 outstanding。

### 9.2 九条验收对账（§6 → 测试）

| # | 验收 | 承载测试 | 读数 |
| --- | --- | --- | --- |
| 1 | 请求唯一 ID | `l6_outbound::tests::request_ids_are_unique_monotonic_and_nonce_scoped`；`m48_outbound_tests::request_ids_are_unique_bounded_and_scoped_by_the_session_nonce` | 4 tick 签发 3 个 ID，全部唯一；nonce=9 时 `id >> 32 == 9`；pending ≤ 2、过期 1、容量拒绝 1 |
| 2 | 快照指纹绑定 | `l6_outbound::tests::unknown_fingerprint_and_version_mismatches_are_observations`；`m48_outbound_tests::a_response_that_does_not_match_its_request_changes_nothing` | `fingerprint_mismatches = 1`，队列空、熔断 Closed、语义计数全 0 |
| 3 | 响应必须关联原请求 | 同上两处 | `unknown_responses = 1`，状态零变化，请求仍 outstanding |
| 4 | 模型版本 | 同上两处 | `model_version_mismatches = 1`；协议版本不符 → `protocol_unsupported_responses = 1` |
| 5 | 逻辑有效期 | `l6_outbound::tests::late_response_is_expired_and_never_applied`、`expire_settles_only_outstanding_requests`；`m48_outbound_tests::a_response_after_the_window_changes_nothing` | 先结算 `Expired`，迟到响应判 `DuplicateIgnored`；`l6_outbound_terminal_disposition(id) == Some(Expired)`；队列空、熔断 Closed、语义计数全 0 |
| 6 | 重复响应幂等 | `l6_outbound::tests::correlated_in_window_response_is_admitted_once`；`m48_outbound_tests::a_repeated_response_is_idempotent` | 同批 2 次重复 + 下一批 1 次重放 → `admitted = 1`、`duplicate = 3`、候选 2 条不重复 |
| 7 | 模型进程崩溃不影响 L0–L5 | `l6_outbound::tests::silent_and_failing_ports_model_a_dead_host`；`m48_outbound_tests::a_dead_host_never_blocks_the_deterministic_lanes`、`a_refusing_host_drives_the_circuit_and_queues_nothing` | 静默宿主：事件照常处理（`events_handled > 0`）、`RuntimeStats`/审计长度/三状态文件与占位基线逐字节相同、熔断保持 Closed；拒收宿主：`submit_faults = 3` → 熔断 Open、队列空 |
| 8 | 输出仍经现有权限门控 | `m48_outbound_tests::an_admitted_response_is_stamped_out_of_process_and_stays_a_candidate`、`an_admitted_candidate_cannot_be_promoted_from_a_stale_snapshot`、`a_bounded_response_is_admitted_once_and_never_overflows_the_queue` | 信封来源 = `OutOfProcessAdapter(8)`、`prompt_version`/`model_version`/指纹由 Runtime 覆写、处置 `Pending`；准入本身不写稳定状态（与基线逐字节相同）；提升被快照门拦下（`OPEN-M48-2A`）；33 条草稿 → 内容故障、队列空 |
| 9 | 默认路径零漂移 | `m48_outbound_tests::the_default_tick_path_is_unchanged`、`the_synchronous_lane_still_evaluates_in_the_same_call`；`l6_outbound::tests::placeholder_port_refuses_everything_and_answers_nothing` | 默认 `tick()` 的出站计数全零、`l6_stats()`/`RuntimeStats`/三状态文件与基线一致；同步 lane 仍在同一调用内求值；`l6_model.rs` 零改动（静态断言签名冻结） |

静态边界（额外）：`m48_outbound_tests::the_deferred_lane_stays_off_network_threads_and_writers`（模块生产区禁 `Publisher`/三个 StorePort/`MemoryHistory`/`GoalLedger`/`LearningLedger`/`SelfModel`/`OtherModel`/`SocialMirrorModel`/`ActionGate`/`WorldBoundary`/`String`/`score`/`async`/`await`/`tokio`/`reqwest`/`hyper`/`std::fs`/`std::thread`；全文件含测试区禁 `async fn`/`.await`/`tokio`/`reqwest`/`hyper`/`http(s)://`/`api_key`/`identity.fasti`/`growth.fasti`；子串禁 `.fasti`/`http`/`https`/`sdk`；禁 `impl L6ModelPort for`；同步 `evaluate` 签名与 `tick` 签名冻结）、`the_out_of_process_source_code_is_additive`（8 / 14 追加且未知码仍 `None`）、`the_port_surface_and_dependency_set_are_unchanged`（端口 10、placeholder `["SelfSocialPort","ModelPort"]`、`fasti-core` 依赖为空）、`the_ledger_bounds_are_published_constants`（只有 `Admitted` 的 `may_apply()` 为真）。

### 9.3 读数

- fasti-core lib：448 → **458 passed / 0 failed**（新增 `l6_outbound.rs` 模块单测 10 项）。
- 新增验收：`crates/fasti-core/tests/m48_outbound_tests.rs` **16 passed / 0 failed**。
- 门禁与远端 CI 读数见 §9.4 / §9.6。

### 9.4 门禁读数

本地门禁（`prototype/m2`，2026-12-05，全部一次通过）：

| 门禁 | 命令 | 读数 |
| --- | --- | --- |
| 格式 | `cargo fmt --all -- --check` | exit 0 |
| 编译 | `cargo check --workspace --all-targets` | 0 error（四个 crate 全绿） |
| 测试 | `cargo test --workspace --no-fail-fast -- --test-threads=1` | **813 passed / 0 failed / 0 ignored**（55 个 `test result` 块；M47 基线 787 + 本轮 26） |
| 冒烟 | `bash scripts/ci-smoke.sh` | `passed=true`；`trace_hash = 10618009838705198424` **未漂移**；`trace_hash_v2 = 5998511994638005331`、`trace_hash_version = 1` 未变 |
| 空白 | `git diff --check` | exit 0 |
| 矩阵 | `python3 scripts/traceability_matrix.py --check` | `passed=true rows=131 volumes=12/12 carried=4 partial=95 interface=1 not_carried=31`（与 M47 完全一致，本轮未改 12 卷与两份词典） |

本机无 `cargo-clippy`，任何文档不得写「本地 clippy 通过」。

### 9.5 遗留

1. **`OPEN-M48-2A`**：进程外候选的可提升资格（M48.2 前置决策，见 §9.1.2）。
2. `session_nonce` 默认 0；M48.2 必须由宿主握手提供非零值，否则跨进程请求 ID 会相撞。
3. 过期请求只靠 `expired_requests` 计数 + 运维告警，没有自动熔断兜底（刻意的，见 §3.5/§3.6）；M48.2 需补宿主侧健康探测。
4. `l6_ticks` / `evaluations` 在 deferred lane 下表示「准备了一次调用」，命名仍沿用同步口径；是否在 M48.2 拆分新计数由后续拍板。
5. 终态环只有 16 条，超出后旧记录被挤出，`l6_outbound_terminal_disposition` 查不到即为「已被遗忘」，不是异常。
6. M48.2（真实模型进程外适配器 + 双轨确定性门禁）不在本轮：需外部宿主进程、账号/密钥、成本与隐私边界，以及可重放/不可重放分离的独立 trace hash。

### 9.6 Git/CI 收口

提交（分三次，源码 / 验收 / 文档分离，便于单独回滚）：

| SHA | 内容 |
| --- | --- |
| `5fc910f` | M48.1.2/M48.1.3 协议模块、有界账本与 Runtime 接线 |
| `520e82c` | M48.1.4 验收与静态边界测试（16 项） |
| `4ba73ab` | M48.1.1/M48.1.5 工单冻结与实施回写、总纲 v0.57、注册表 §3.19、路线图、手册 §25 |

远端：`origin/main == HEAD == 4ba73ab`，工作树干净。

远端 CI：`4ba73ab` → run `47509828464`（`CI` / job `Linux PR deterministic gate`）**success**，
其中 `Check traceability matrix is up to date` 步骤通过。上一站：M47 收口 `8d809d7` → run `47506483617` success。
