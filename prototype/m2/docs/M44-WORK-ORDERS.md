# M44 工单：长期关系 soak（关系历史是否真的改变后续选择）

- 冻结时间：2026-12-05
- 开工 HEAD：`df6594f5849e96748271d8b3c784912c3661daaf`（M39.7 远端 CI 证据回写）
- 主线位置：阶段 F 首个里程碑；M39 持久化加固已收口；M36/M37 他者模型与社会镜映已收口；M45 运维与部署加固的**前置**
- 主要范围：关系衰减节奏显式化、跨会话关系恢复差异检测、决策关系引用按当前交互对象作用域化、多会话多他者对照验收、外部长期观察协议立项
- 范围纪律：本里程碑只交付可引用、可审计、可重放、可回滚的**工程可观测性与口径修正**；不接外部平台、不接真实社交反馈、不把「关系权重进了账本」包装成关系能力、依恋、信任、人格或门槛 7/8 成立

## 1. 大白话目标

M36 做了「记住某个他者做过什么」，M37 做了「别人对我的评价先记下来、不直接改我是谁」。但从来没人验证过一件事：**这段关系历史到底有没有改变过它之后的选择？**

现状实读给出的答案是「机制上有，但目前测不出来，而且有三个地方会让它失真」：

1. 关系权重是**证据条数的纯函数**，不是独立累积量；衰减只在内存里改权重、重启就满血恢复、反证（counter）和威胁值重启即丢。
2. 衰减节奏是「每次推进时间减 500 bp、超过 0.1 ms 就算陈旧」，而典型推进是 100 ms 一次——也就是**二十次推进权重归零**。长会话里关系权重几乎必然是 0。
3. 决策用的关系引用是**全局最近出现的那个他者**，不是当前正在交互的对象；而 `ci-smoke.sh` 与 `soak.sh` **完全不注入他者事件**，所以现有门禁里关系路径是空的。

所以 M44 不做「关系能力」，只做三件事：把口径修正到可测、把跨会话差异变成可审计、把「不同关系条件下选择是否不同」用受控对照测出来并可归因。

一句话：**M44 让「关系历史是否改变后续选择」从一句没人验证过的话，变成有对照、有归因、有边界的工程结论（可能是「在某某条件下可观测」，也可能是「不可观测」，两种都要有证据）。**

## 2. 现状实读（M44.1）

### 2.1 路线图与正本要求

1. 路线图 `M26-ROADMAP-2026-12-03.md:383-386` 定义 M44：「多会话、稳定他者模型、关系历史、参数漂移、适应性遗忘；验证关系历史是否真的改变后续选择」，验收三条：跨会话关系权重恢复；不同关系条件下候选估值/行动有可观测差异；无关系记忆泄漏到全局人格标签。
2. 路线图 `:50`（门槛 7）写明现状「🟡 部分：M36/M37 已有他者证据、关系权重、社会候选和回滚，但社会候选当前不改收益或安全门，外部社交端口仍占位」，并要求「M44 做长期关系验证」。
3. 路线图 `:51`（门槛 8）写明门槛 8「不能由代码里程碑、模型语气或指标单独宣称；属于外部纵向观察」，且「M44 前立项，M47 矩阵归档」。
4. 路线图 `:432` 写明「M44 依赖 M36/M37/M39 且必须另立外部长期观察协议」。
5. 路线图 `:281`（M39 后续边界）写明「M44 长期关系 soak 与 M45 运维部署加固另立工单」。
6. 路线图 `:435-445`（§12）要求每个里程碑回写：契约卡或端口定义、实现与测试、故障注入/边界/soak 证据、基准数值与资源上界、总纲段落与 changelog、README/运维手册必要段落、Git 提交与交接件、未实现边界清单。

### 2.2 当前代码证据（已核实）

1. **关系权重是证据计数的纯函数**：`crates/fasti-core/src/other_model.rs:519-524` `weight_bp(support, counter) = (support*500 − counter*500).clamp(0, 10_000)`；`record_behavior` 每次都重算 `state.relationship_weight_bp`（`:254-255`），`record_counter` 同理（`:322-323`）。**权重没有独立累积量，任何衰减都会被下一条证据覆盖。**
2. **衰减只在内存、且与推进幅度无关**：`advance(now_ns)`（`:438-455`）对 `age > OTHER_STALE_AFTER_NS`（`:10`，100 000 ns = 0.1 ms）的身份把假设置 `Stale`（`Countered` 除外）、置信度与关系权重各减 `OTHER_DECAY_STEP_BP`（`:11`，500 bp）；`advance` 由 `Runtime::advance_ns` **每次调用**触发（`runtime.rs:2866-2883`，`:2882`）。典型 tick 为 100 ms（`scripts/soak.sh` `SOAK_TICK_MS=100`），因此无新证据时**每 tick 减 500 bp、20 tick 归零**。
3. **跨会话重建会丢三类信息**：`rebuild`（`other_model.rs:339-436`，由 `runtime.rs:3620-3626` `rebuild_other_model` 调用）从 `MemoryKind::Relational` 记忆按 `relation_key` 分组重建，固定 `counter_count = 0`、`threat_bp = 0`、`support_count = evidence.len()`、`relationship_weight_bp = weight_bp(support_count, 0)`、`revision_version = continuity`。即**反证历史、威胁值、衰减结果全部不跨会话**，重启后权重按证据条数满血重算。更底层的事实是：**反证证据从未被持久化**——`record_other_counter`（`runtime.rs:822-869`）只更新内存 `other_model` 并推审计事件，**不写任何记忆记录**，其 `evidence_id` 是本地铸造的审计事件 id、威胁值固定 0；因此 counter 跨会话必丢，`rebuild` 恒 `counter_count = 0`（`other_model.rs:406`）只是这一事实的结果。
4. **关系记忆的生产写入存在且键一致**：`runtime.rs:4635-4645` 在 `world_meta.observer_role == Other` 且 `relation_key = event.payload.word(2) != 0` 时写一条 `MemoryKind::Relational`；`word(2)` 的编码（`world_boundary.rs:318-319`：低 16 位 role、高 16 位 observer_id）与 `other_relation_key`（`other_model.rs:132`）一致，因此重建能对上号。
5. **关系权重确实进决策，但只进两类动作**：`runtime.rs:3927` `other_model.latest_relationship()` → `DecisionContext.other_relationship`（`decision.rs:611`）；`decision.rs:893-897` **仅**对 `Observe | RequestConfirmation` 写 `ledgers.relationship_bp = relation_weight_bp`，其余动作保持基线（单测 `relationship_weight_only_applies_to_clarification_or_information_options`，`decision.rs:1641`，断言 `:1678-1681`：`Observe`/`RequestConfirmation` 取关系权重、`MitigateThreat`/`AdvanceGoal` 为 0）。
6. **关系账本参与候选筛选**：`relationship_bp` 计入 `total_benefit()`（`decision.rs:180-188`），而 `total_benefit() >= min_execute_bp` 决定计划是否可执行（`:1448-1453`），`dominates()` 逐账本比较含 `LedgerKind::Relationship`（`:190-207`、`:1454-1461`）。即**关系权重在原理上能改变可执行集合与前沿集合**，但从未被实测。
7. **关系引用是全局最近他者**：`latest_relationship()`（`other_model.rs:465-471`）取 `max_by_key((last_seen_ns, relation_key))`，**不区分当前交互对象**。决策上下文里没有「当前他者」这一维。
8. **社会镜映不跨会话、不改决策，但会改身份 scope**：`SocialMirrorModel::rebuild`（`social_mirror.rs:248-256`，单测 `:914`）清空 `propositions`/`recent_revisions`/`evicted_revision_ids`/`fault_counts`，只保留 `continuity_version`；`DecisionContext.self_mirror` 有单测证明**不改变候选与安全阈值**（`decision.rs:2223`）；但 `identity_decision_scope()` 在 `social_mirror.latest_context_ref().is_some()` 时返回 `SocialContext`（`runtime.rs:3947-3955`），身份提示 scope 随之变化（提示封顶 200 bp、仅四类谨慎动作）。`social_mirror.rs` 与 `self_model.rs` 互不引用（grep 无命中），**无直接写入自我模型的路径**。
9. **容量与截断偏置**：`MAX_OTHER_IDENTITIES = 16`（`:6`）、`MAX_EVIDENCE_REFS_PER_OTHER = 16`（`:8`）、`MAX_RECENT_EVIDENCE_REFS = 32`（`:9`）。`rebuild` 在满 16 时 `break`（`:381-383`），按 `BTreeMap` 升序遍历即**保留 `relation_key` 最小的 16 个、丢弃最近的他者**；live 路径满 16 时 `record_behavior` 直接返回 false（`:194-197`）。`support_count` 口径也不同：live 累加全部证据（`:246`），rebuild 用 `evidence.len()`（`:389`，受记忆容量与压缩影响）。
10. **关系路径不在任何门禁覆盖内**：`scripts/ci-smoke.sh` 与 `scripts/soak.sh` grep `Other|observer` **零命中**；autonomy loop 注入的是 **environment 信封**（`try_inject_world_event` → `WorldInputRequest::environment`，`runtime.rs:2825-2836`），因此 `record_other_world_event` 在 `meta.observer_role != Other` 时直接返回（`runtime.rs:3641`）、关系记忆写入分支（`:4635`）也不触发——M44.1 门禁实跑的 smoke 报告里 `other_model_faults=0` 是「**没有他者事件**」而不是「他者路径无故障」。可注入他者/反证/社会命题的 API 存在（`record_other_counter` `runtime.rs:822`、`record_social_mirror` `runtime.rs:892`），但生产 loop 与门禁脚本均未调用。测试侧：`crates/fasti-core/tests/m36_other_model_tests.rs` 有 10 个 `#[test]`（含 `file_restart_rebuilds_other_identity_from_relational_memory`，只覆盖 support 证据），`m37_social_mirror_tests.rs` 16 个，`m38_integration_tests.rs` 2 个。**没有任何测试断言「关系条件不同 → 估值或行动不同」。**

### 2.3 已确认缺口（按 M44 验收三条逐项核对）

| 验收条 | 现状 | 缺口 |
| --- | --- | --- |
| ① 跨会话关系权重恢复 | 机制存在（关系记忆 → `rebuild`） | 恢复值与重启前值**不逐位相等**：counter 丢失、threat 丢失、衰减不持久、容量截断、`support_count` 口径差异；且**没有任何检测或报告**说明差在哪 |
| ② 不同关系条件下候选估值/行动有可观测差异 | 机制存在（`relationship_bp` 进 `total_benefit`/`dominates`） | 无对照实验；衰减 20 tick 归零使长会话几乎必然测不到；关系引用全局取最近，差异**无法归因到具体他者**；smoke/soak 不注入他者事件 |
| ③ 无关系记忆泄漏到全局人格标签 | 无直接写入自我模型/身份注册表的路径 | 决策关系引用是**全局作用域**（不区分当前对象）；社会镜映跨会话清空会让身份 scope 在重启后从 `SocialContext` 跳回 `Unspecified`，这一跳变**无检测** |

## 3. 自主拍板的设计方案

### 3.1 先修口径再测，不先做 soak

拍板：M44 先做「衰减节奏显式化 + 跨会话差异检测 + 关系引用作用域化」，再做对照验收。理由：按现状直接跑长 soak 只会得到「权重为 0、差异不可观测」的假阴性。利：结论可信。弊：M44 的可见产出先是口径修正而不是 soak 数字。

### 3.2 衰减改为按陈旧周期计次，不按调用次数

拍板：`advance` 的衰减从「每次调用减一次」改为「每经过一个陈旧周期减一次」，周期长度作为新常量（拍板值，文档须标注为拍板非推导）。利：与推进幅度解耦，长会话可测。弊：改动 M36 已冻结行为，需回归 `other_model.rs:629` 等既有单测；参数为拍板值，需在文档写明。

### 3.3 跨会话差异只做检测与封闭原因码，不扩记忆 schema

拍板：M44.3 只做**只读检测 + 报告字段 + 封闭原因码**（counter 丢失 / threat 丢失 / 衰减不持久 / 容量截断 / 计数口径差），**不改** `memory.fasti` 行格式、不新增持久字段。理由：Memory V4 行格式刚在 M42a 冻结，扩字段需迁移与回滚测试，投入与风险都大于 M44 目标；且 M44 要的是「差异可解释」而不是「差异消失」。利：不碰持久化底座，可回滚。弊：验收①只能做到「可恢复且差异可解释」，做不到逐位相等——此限制必须写进 closure 与后续文档。

### 3.4 关系引用按当前交互对象作用域化，无对象时中性

拍板：决策上下文的关系引用只在「当前 tick 存在该他者事件」时提供，否则为 `None`（中性）。利：满足验收③的可归因要求，避免「张三的权重影响与李四的交互」。弊：关系对决策的影响窗口变窄，②的对照必须设计在有他者事件的 tick 上。

### 3.5 社会镜映跨会话 scope 跳变只做检测

拍板：M44.4 增加「重启前后身份 scope 跳变」的检测与报告字段，不做社会镜映持久化（另立工单）。理由：身份提示封顶 200 bp 且只作用于四类谨慎动作，风险可控；但跳变必须可见。利：诚实可见、不扩持久化。弊：社会镜映跨会话仍为空，门槛 7 的「关系历史」只能靠他者模型一侧承载。

### 3.6 对照验收不进 ci-smoke，独立脚本承载

拍板：M44.5 的他者事件注入**不进** `scripts/ci-smoke.sh`，以保持 ci-smoke trace hash `10618009838705198424` 不漂移；新增独立脚本承载关系对照，trace hash 单独记录。利：既有门禁基线不被污染，关系口径可独立重放。弊：关系路径仍不在 CI 主门禁内，需靠独立脚本 + 测试文件保证。

### 3.7 继续零新端口、零网络、零异步、零第三方依赖、零第四主状态文件

沿用 M39.7 已冻结边界。

### 3.8 外部长期观察协议只立项，不实现

拍板：M44.6 交付协议文档（观察项、记录口径、不可宣称事项），**不接入任何外部平台、不实现自动上报**。理由：路线图要求「M44 前立项」，而门槛 8 明确不能由代码单独宣称。利：满足立项要求且不越界。弊：协议本身不产生数据。

## 4. 冻结的 M44 契约方向

### 4.1 衰减节奏方向

`advance` 改为按陈旧周期计次衰减；周期长度与步长均为具名常量；衰减结果仍不跨会话（由 §4.2 检测）。既有「`Countered` 假设不置 `Stale`」语义保持不变。

### 4.2 跨会话差异检测方向

恢复后对每个 `relation_key` 产出封闭原因码集合，说明恢复值与重启前值差异来源；差异检测只读，不修复、不改写任何状态文件；结果进 autonomy 报告字段与 closure 文档。

### 4.3 关系引用作用域方向

决策上下文的关系引用必须可归因到具体 `relation_key`；无当前他者事件时为中性；不得因「存在某个历史他者」而改变估值。

### 4.4 对照验收方向

同一脚本、仅关系条件不同（他者身份 / 证据条数 / 反证条数），比较候选估值与最终行动；差异必须可观测且可归因；不要求「行动必然不同」，要求「差异与归因可审计」；同时以静态 + 动态双证确认关系数据未写入自我模型、身份注册表或任何全局标签。

## 5. 拆分工单

### M44.1 现状复核与工单冻结

读 M36/M37 代码与文档，逐条核实关系权重、衰减、重建、决策消费、容量与门禁覆盖，冻结本工单。纯文档，零代码改动。

### M44.2 关系衰减节奏显式化

按 §4.1 改 `advance` 语义并新增周期常量；补单测（无新证据时按周期衰减、有新证据时重算、`Countered` 不置 `Stale`）；回归 M36 既有测试。

### M44.3 跨会话关系恢复差异检测与封闭原因码

按 §4.2 只读检测恢复前后差异并给封闭原因码；进 autonomy 报告字段；不改记忆 schema、不新增持久字段。

### M44.4 决策关系引用作用域化与身份 scope 跳变检测

按 §4.3 改关系引用提供条件（当前 tick 有该他者事件才提供）；按 §3.5 增加重启前后身份 scope 跳变检测与报告字段。

### M44.5 多会话多他者对照验收

按 §4.4 做关系条件 A/B 对照（跨会话恢复 + 条件差异 + 归因），补静态与动态无泄漏边界测试，新增独立关系对照脚本（不进 ci-smoke）。

### M44.6 外部长期观察协议立项、文档矩阵与 Git/CI 收口

交付观察协议文档；回写总纲、组件注册表、README、路线图 M44 收口状态、运维手册必要段落与 M44 closure；全量门禁、分提交 push、远端 CI 核验、handoff。

## 6. 全局验收口径

1. 跨会话关系权重**可恢复**，且恢复值与重启前值的差异有封闭原因码与报告字段；不要求逐位相等（§3.3）。
2. 不同关系条件下，候选估值或最终行动存在**可观测且可归因到具体 `relation_key`** 的差异；若无差异，必须给出可复现的「不可观测」证据与原因（不得只写「未观察到」）。
3. 关系数据未写入自我模型、身份注册表或任何全局标签：静态边界测试 + 动态对照双证。
4. 决策关系引用在无当前他者事件时为中性，不因历史他者存在而改变估值。
5. 重启前后身份 scope 跳变可检测、可报告。
6. 衰减语义与推进幅度解耦，且既有 `Countered` 语义与 M36 单测不回归。
7. ci-smoke trace hash `10618009838705198424` 不漂移；关系对照脚本的 trace hash 单独记录并在 closure 中列明。
8. 门禁五条全绿：fmt、check `--all-targets`、workspace test、ci-smoke、`git diff --check`；远端 CI conclusion=success。
9. 本机无 `cargo-clippy`，任何文档不得写「本地 clippy 通过」。

## 7. 明确不做

- 不接外部平台、真实社交反馈、真实人类观察数据；不做自动上报。
- 不扩 `memory.fasti` 行格式、不新增持久字段、不新增第四个主状态文件（§3.3）。
- 不做社会镜映持久化（另立工单）。
- 不把关系权重、关系账本或对照差异包装成信任、依恋、亲密关系、人格、情感或门槛 7/8 成立的证据。
- 不宣称门槛 8；不把「关系历史改变选择」的工程结论升格为「关系历史已经改变选择」的普遍结论。
- 不改 `ci-smoke.sh` 既有轨迹（§3.6）。
- 不做群体统计到个体标签的映射（沿用 M36 §3.3）；不做多方评价平均、多数人裁决或权威权重自动覆盖（沿用 M37 §3.3）。
- 不做动态长期目标权重、身份数值审计（M43 遗留，另立工单）。
- M39 遗留缺口（`goals.fasti`/`learning.fasti` 无 schema 版本号字段、压缩失败无外部告警通道）**不在 M44 实施**，归 M45 运维与部署加固。

## 8. 风险与回滚

| 风险 | 缓解 | 回滚 |
| --- | --- | --- |
| 改衰减语义导致 M36 既有行为与测试回归 | M44.2 先补单测再改；`Countered` 语义不动 | 单提交 revert；纯内存逻辑，无持久化副作用 |
| 关系引用作用域化使关系影响窗口变窄，②测不到差异 | 对照设计在有他者事件的 tick 上；允许「不可观测」结论但必须有证据 | 单提交 revert；恢复全局最近他者语义 |
| 差异检测误报/漏报 | 封闭原因码 + 单测覆盖五类原因 | 关闭报告字段，不影响主流程 |
| 关系对照脚本引入新门禁面 | 不进 ci-smoke；独立脚本 + 独立 trace hash | 删除脚本与测试文件 |
| 结论被误读为关系能力/门槛 7 成立 | closure 与文档矩阵固定写「工程可观测性结论，非关系能力证据」 | 文档 revert |

## 9. M44.1 基线证据

- 开工 HEAD `df6594f5849e96748271d8b3c784912c3661daaf`，`origin/main` 同 SHA，工作区干净。
- 远端 CI：`df6594f` → run `47479602372` success；`a0c7017` → `47479179102` success；`234fcff` → `47478989901` success。
- 本地门禁基线（M39.7 实跑）：workspace **705 passed / 0 failed / 0 ignored**（48 个 `test result: ok` 块）、fasti-core lib **407 passed**、fmt clean、check clean 0 warning、ci-smoke `passed=true` trace hash `10618009838705198424`、`git diff --check` clean。
- 工具链：Rust 1.100.1（`export PATH=/home/user/.cargo/bin:$PATH`）；**本机无 cargo-clippy 组件**。
- M44.1 本轮门禁实跑（纯文档改动，数值与 M39.7 一致）：`cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning；`cargo test --workspace --no-fail-fast -- --test-threads=1` **705 passed / 0 failed / 0 ignored**（48 个 `test result: ok` 块），fasti-core lib 407 passed；`bash scripts/ci-smoke.sh` `passed=true`、trace hash `10618009838705198424` 未漂移；`git diff --check` 通过。日志：`/tmp/m441_gates.log`、`/tmp/m441_fmt.log`、`/tmp/m441_check.log`、`/tmp/m441_test_full.log`、`/tmp/m441_smoke.log`。
- M44.1 远端 CI：本工单提交 `d81b71b` → CI run `47480659816`（`CI`，`.github/workflows/ci.yml`）conclusion=success，`headSha` 与本地完整 SHA 一致。本工单为纯文档改动，未触发 Release Gate。
- M44.1 证据回写提交 `7c17435` → CI run `47481053875`：**attempt 1 失败、attempt 2 成功**。
  - attempt 1 失败定位：`Linux PR deterministic gate` 的 `Run deterministic workspace tests` 步骤，失败用例 `tick_benchmarks_remain_within_l2_l3_budgets`，断言 `report.regulation_tick.p99_ns < 100_000_000`（`crates/fasti-autonomy/tests/autonomy_tests.rs:213`）。
  - 与本轮改动无因果关系：该提交 `git show --stat` 仅 1 行 markdown（`prototype/m2/docs/M44-WORK-ORDERS.md`）；本轮本地全量门禁 705 passed（含 `autonomy_tests` 9 项）全绿。
  - 该断言是 wall-clock 预算，M39 收口记录已把它列为遗留（CI wall-clock 抖动只记录未硬化）。
  - attempt 2（`gh run rerun 47481053875`）conclusion=success。
- 拍板（因上述失败而新增）：**「CI wall-clock p99 抖动硬化」独立小工单排在 M44.2 之前执行**，不并入 M44 关系口径。理由：它现在会阻塞任意一轮（含纯文档提交）的远端 CI 核验，继续拖会让每轮门禁都依赖重跑。利：先止血。弊：M44.2 顺延一轮。

## 10. 子工单拍板记录（随实现回写）

（待 M44.2 起逐轮回写；格式沿用 M39 §10：拍板项 + 利弊 + 门禁数值 + 证据位置。）

### 10.1 M44.2 关系衰减节奏显式化

**改动**：`crates/fasti-core/src/other_model.rs` 的 `advance` 由「每次调用减一步」改为「按完整陈旧周期计次」，并在 `crates/fasti-core/src/lib.rs` 再导出新增常量。

**拍板项**

1. **周期长度 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s）是拍板值，不是推导值**。依据：与 autonomy 进度窗口同量级；关系权重 10 000 bp 需 20 个周期（20 分钟无新证据）归零，置信度下限 1 000 bp 需 2 个周期触底。
   - 利：衰减只取决于逻辑时钟刻度，与 `advance` 调用频率解耦；可重放、可审计（同一 `now_ns` 序列必得同一结果）。
   - 弊：数值是人为选定的，没有外部实证支撑；若后续要按真实交互节奏标定，需另立工单重推导，不在本轮暗改。
2. **用 per-identity `decay_periods_applied: u64` 做幂等**，只补齐新增周期（`delta = age / PERIOD − applied`），避免同一段时长被重复扣减。
   - 利：把「推进频率」从语义里彻底移除；`advance` 任意次调用结果一致。
   - 弊：多一个内存字段；不持久化（与「衰减不跨会话」一致），重启后按证据计数重算。
3. **不足一个完整周期只置 `Stale`、不动数值**。`age > OTHER_STALE_AFTER_NS` 的状态标记语义与 `Countered` 不被覆盖的语义**完全不变**，只把数值衰减改为周期计次。
4. **新证据到达（`record_behavior` / `record_counter`）时 `decay_periods_applied` 清零**，与「权重按证据计数重算」同步；`rebuild` 初始化为 0，衰减不跨会话。
5. **溢出防护**：`u32::try_from(delta).unwrap_or(u32::MAX)` → `saturating_mul(500)` → `.min(u16::MAX as u32) as u16`，极端大周期数不会 panic、不会回绕。
6. **不改历史工单**：M36 工单 §「固定步长衰减」与 README 的旧口径留到 M44.6 文档矩阵统一对齐；M36 工单「后续如微调必须沿用逻辑时钟刻度」的要求本轮仍然满足（仍基于 ns 逻辑时钟、确定性、有界、无 wall-clock 依赖）。

**门禁实跑**（提交 `6fad796` 之前，本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**710 passed / 0 failed / 0 ignored**（48 个 `test result: ok` 块），fasti-core lib **412 passed**（基线 705 / 407，净增 5 项新单测）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` **未漂移**（本轮无他者事件注入，衰减语义变更不触及 trace 基线）。
- `git diff --check` 通过。日志：`/tmp/m442_gates.log`、`/tmp/m442_fmt.log`、`/tmp/m442_check.log`、`/tmp/m442_test_full.log`、`/tmp/m442_smoke.log`。

**新增/更新单测（`other_model.rs` 模块内，共 11 项）**

| 用例 | 断言要点 |
| --- | --- |
| `stale_identity_decays_without_dropping_evidence_references`（更新） | 推进整一个周期后：Stale、置信度 1 000、权重 0、证据引用仍 1 条 |
| `advance_below_one_decay_period_marks_stale_without_decaying`（新） | 只越过陈旧阈值：置 Stale，置信度 1 500 / 权重 500 不动 |
| `repeated_advance_within_same_period_does_not_double_decay`（新） | 同周期重复推进不重复扣减；跨到第 3 周期只补 2 步 |
| `new_evidence_resets_decay_progress`（新） | 新证据后权重满血重算、周期计数清零；重算后整一周期只扣一步 |
| `countered_hypothesis_keeps_status_but_still_decays`（新） | `Countered` 状态不被 `Stale` 覆盖，置信度仍按周期衰减 |
| `rebuild_restores_full_weight_and_resets_decay_progress`（新） | 重建给满权重、衰减进度为 0；重建后整一周期只扣一步 |

**远端 CI 证据**

- 代码提交 `6fad796434b841e8fdb394b0a4c99b21a6c31a5f` → CI run `47484110166`（`CI`，`.github/workflows/ci.yml`）conclusion=**success**，job `Linux PR deterministic gate` success，`headSha` 与本地完整 SHA 一致。
- 本轮未触发 Release Gate（`release-gate.yml` 为 `workflow_dispatch` + `schedule`）。

**回滚**：单提交 revert（`6fad796`）；纯内存逻辑、无持久化副作用，revert 后 M36 既有语义与 705 基线立即恢复。

### 10.2 M44.3 跨会话关系恢复差异检测与封闭原因码

**改动**：新增只读模块 `crates/fasti-core/src/other_recovery.rs`；`other_model.rs` 增 `relationship_refs()`；`runtime.rs` 在 `rebuild_other_model` 后接线并暴露 `other_recovery_report()`；`RuntimeStats` / `AutonomyReport` 增 5 个报告字段；`lib.rs` 再导出；新增集成测试 `crates/fasti-core/tests/m44_other_recovery_tests.rs`。

**核心口径（必须与结论一起引用）**：关系状态不跨会话，**重启前的值不可得**，因此本轮交付的不是数值 diff，而是**差异来源的封闭归因**：对每个持久 `relation_key` 给出原因码位掩码 + 恢复值数值。检测**只读**：纯函数、零 I/O、不改任何输入、不新增写门、不发审计事件、不改写任何状态文件、不扩记忆 schema、**不修复**。

**封闭原因码（6 个，位掩码）**

| 码 | 类型 | 含义 |
| --- | --- | --- |
| `OTHER_RECOVERY_SUPPORT_ONLY` | 结构性 | 恢复值只由持久支持证据重算；反证从未持久化（`rebuild` 固定 `counter_count = 0`） |
| `OTHER_RECOVERY_DECAY_NOT_PERSISTED` | 结构性 | 衰减不跨会话，重建给满权重且 `decay_periods_applied = 0` |
| `OTHER_RECOVERY_THREAT_NOT_PERSISTED` | 结构性 | 威胁值不持久化，重建固定 `threat_bp = 0` |
| `OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP` | 条件性 | 该 key 因 `MAX_OTHER_IDENTITIES` 未被恢复 |
| `OTHER_RECOVERY_EVIDENCE_ABOVE_CAP` | 条件性 | 恢复的证据条数超过运行期上限 `MAX_EVIDENCE_REFS_PER_OTHER`（`record_behavior` 会裁剪，`rebuild` 不裁剪） |
| `OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY` | 条件性 | 重建后本会话又记录了反证，只在内存、不可跨会话恢复 |

**拍板项**

1. **只做归因，不做数值 diff**。理由：重启前值不可得，强行「比对」只能是伪精确。利：结论可核验、不越界。弊：无法回答「重启前权重到底是多少」，验收①只能声明「可恢复且差异可解释」（与 §3.3 一致）。
2. **报告落 `RuntimeStats` + `AutonomyReport`，但不改 `passed` 判定、不动 ci-smoke 轨迹**。利：门禁基线零风险（trace hash 实测未漂移）。弊：恢复差异不会让门禁变红，只能被报告与 closure 读取——这是刻意的，本轮不引入新门禁面。
3. **快照语义 vs 累积语义**：`other_recovery_rebuilds` 累积；`restored` / `evicted` / `invalid_records` / `reason_union` 是「最近一次恢复」快照（跨会话由最后一个会话覆盖）。利：与「最近一次恢复」这一事实对齐，不会把多次重启累加成误导性总数。弊：历史恢复明细不留存（需长期留存得另立工单）。
4. **新增 `restored_without_persisted_records` 字段显式记账**「恢复引用里没有持久记录的身份」，接线点应恒为 0。利：避免静默忽略。弊：多一个恒零字段。
5. **不修复检出的差异**（尤其 `EVIDENCE_ABOVE_CAP`：`rebuild` 未按运行期上限裁剪证据）。利：本轮改动面最小、可单提交回滚。弊：差异仍在，只是不再不可见；是否修需另立工单。
6. **口径守卫单测**：`invalid_count_matches_rebuild_contract` 断言本模块判据与 `rebuild` 返回的 invalid 逐条一致，防止两处口径漂移。

**本轮实证发现（可复现）**

- 会话内被身份容量拒绝的他者，**其关系记忆仍会落盘**（`runtime.rs` 的关系记忆写入按 `observer_role == Other` 落盘，不受 `record_behavior` 接受门控）。因此持久 key 集合可以超过 `MAX_OTHER_IDENTITIES`，重启后 `rebuild` 只保留 `relation_key` 最小的 16 个 → `IDENTITY_EVICTED_BY_CAP` **端到端可达**（集成测试 `identity_rejected_in_session_is_reported_as_evicted_after_restart` 固定：17 个持久 key、恢复 16、被淘汰 1、被淘汰的是 key 最大者）。
- `EVIDENCE_ABOVE_CAP` 同样可达：单个他者的事件数超过 16 时，`rebuild` 不裁剪证据引用，恢复值会高于运行期保留值。

**门禁实跑**（提交 `8f6d062` 之前，本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**722 passed / 0 failed / 0 ignored**（49 个 `test result: ok` 块），fasti-core lib **421 passed**（M44.2 基线 710 / 412，净增 9 项模块单测 + 3 项集成测试）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` **未漂移**；新字段实读 `other_recovery_rebuilds=143`、`restored=0`、`evicted=0`、`invalid_records=0`、`reason_union=0`（smoke 不注入他者事件，符合预期）。
- `git diff --check` 通过。日志：`/tmp/m443_gates.log`、`/tmp/m443_fmt.log`、`/tmp/m443_check.log`、`/tmp/m443_test_full.log`、`/tmp/m443_smoke.log`。

**新增测试**

| 位置 | 用例 | 断言要点 |
| --- | --- | --- |
| `other_recovery.rs` | `empty_input_yields_empty_report` | 空输入全零 |
| `other_recovery.rs` | `restored_identity_carries_three_structural_reasons` | 三个结构性码全置位、恢复值正确 |
| `other_recovery.rs` | `identity_missing_after_rebuild_is_reported_as_evicted` | 未恢复 key 记 `IDENTITY_EVICTED_BY_CAP`、entries 升序 |
| `other_recovery.rs` | `evidence_above_runtime_cap_is_flagged` | 超上限置位、恰等于上限不置位 |
| `other_recovery.rs` | `in_memory_counter_is_flagged_as_session_local` | 内存反证置位 |
| `other_recovery.rs` | `invalid_relational_records_are_counted_without_creating_entries` | 4 类无效记录计数、不产生 entry |
| `other_recovery.rs` | `restored_identity_without_persisted_record_is_accounted` | 显式记账本会话新增身份 |
| `other_recovery.rs` | `evaluation_is_pure_and_repeatable` | 幂等 + 输入未被修改 |
| `other_recovery.rs` | `invalid_count_matches_rebuild_contract` | 与 `rebuild` 的 invalid 口径逐条一致 |
| `m44_other_recovery_tests.rs` | `restart_reports_structural_recovery_reasons_for_restored_identity` | 真实重启后报告内容与 stats 一致 |
| `m44_other_recovery_tests.rs` | `identity_rejected_in_session_is_reported_as_evicted_after_restart` | 17 持久 key → 恢复 16 + 淘汰 1 |
| `m44_other_recovery_tests.rs` | `recovery_report_is_read_only_and_does_not_touch_state_files` | 重复读取一致、状态文件字节不变 |

**远端 CI 证据**

- 代码提交 `8f6d062` → CI run `47485348385`（`CI`，`.github/workflows/ci.yml`）conclusion=**success**。本轮未触发 Release Gate。
- 证据回写提交 `6ac9f4d` → CI run `47485524844`：**attempt 1 失败、attempt 2（`gh run rerun`）成功**。
  - attempt 1 失败定位：job `Linux PR deterministic gate` 的 `Run deterministic workspace tests` 步骤，失败用例 `tick_benchmarks_remain_within_l2_l3_budgets`（`crates/fasti-autonomy/tests/autonomy_tests.rs:259`），断言 `regulation p99 < 100_000_000 ns`。
  - 三次独立尝试实测（失败信息原文）：attempt 1 regulation p50=4 845 287 / p99=172 422 632 / max=216 363 108 ns；attempt 2 p50=4 990 756 / p99=203 582 221 / max=314 886 190 ns；attempt 3 p50=4 949 650 / p99=155 842 102 / max=275 172 453 ns。cognitive 三次 p99 均在 52–53 µs（预算 50 ms，余量约 940×）。
  - 与本轮改动无因果关系：失败提交 `git show --stat` 仅 1 个 markdown 文件；**同一份代码**在 run `47485348385`（含全部 722 项测试，含该用例）conclusion=success；本地全量门禁 722 passed 全绿。判定为共享 runner 的 wall-clock 抖动（与 M44.1 期间 CI run `47481053875` 同一失败模式）。
  - 静态核实：`rebuild_other_model` 的三处调用点都在记忆写入 / 提升回滚 / `restore_memory` 路径，**不在 regulation tick 的每 tick 热路径**；且 bench 场景无他者事件，恢复报告为空切片遍历。

**遗留（已跟进，见 `docs/CI-WALLCLOCK-FOLLOWUP-2026-12-05.md`）**

三次独立重试在共享 runner 整体变慢时仍可能全部越界（本次 p99 为预算的 1.6–2.0×）。已实施（提交 `2abfa68`）：尝试次数 3 → 5、未达标尝试后插入 2 s 冷却；预算数值、断言语义与 `count == BENCH_ITERATIONS` 防截断断言全部未动，生产代码 / `run_benchmarks` / workflow 未改。**未实施**（需另立工单）：把 wall-clock 预算用例从 PR 确定性门禁移到 `Linux full verify gate`——`ci.yml` 只有 `linux-pr-gate` 一个 job，而 `release-gate.yml` 是 `workflow_dispatch` + `schedule`，不在 push/PR 上跑，等于把 wall-clock 回归发现延迟到每日一次，属门禁覆盖面实质收缩。

**回滚**：单提交 revert（`8f6d062`）；报告字段与只读模块可整体移除，不影响任何写入路径与持久化格式。

### 10.3 M44.4 决策关系引用作用域化与身份 scope 跳变检测

**改动**

| 文件 | 内容 |
| --- | --- |
| `crates/fasti-core/src/identity_scope_jump.rs`（新） | 纯函数只读模块：5 个封闭原因码、`IdentityScopeJump` 报告、`evaluate_identity_scope_jump(before, after, stable_values, suppressed_values)`、6 项模块单测 |
| `crates/fasti-core/src/runtime.rs` | `decision_context` 增 `current_other_relation_key` 参数并改用 `scoped_other_relationship`；新增只读访问器 `scoped_other_relationship` / `identity_scope_jump_report` 与私有计数 `identity_scope_value_counts`；`rebuild_social_mirror` 边界加跳变评估；`RuntimeStats` 增 3 字段；`world_meta` 加 `.as_ref()`（逻辑未改）；新增 4 项单测 |
| `crates/fasti-core/src/other_model.rs` | 删除 `latest_relationship()`（全局最近他者投影），留注释说明按 §4.3 删除 |
| `crates/fasti-core/src/lib.rs` | `pub mod identity_scope_jump;` + 再导出 |
| `crates/fasti-autonomy/src/lib.rs` | `AutonomyReport` 增 3 字段 + `to_json` + `Totals`（前两项 `+=`、原因码 `\|=`）+ 报告构造；**`passed` 判定未动** |
| `crates/fasti-core/tests/m44_scope_tests.rs`（新） | 4 项集成测试 |

**核心口径（必须与结论一起引用）**

决策身份 scope 是**派生量**：沙箱已配置 → `SandboxDomain`；社会镜映存在 Accepted / PartialAccepted 命题 → `SocialContext`；否则 `Unspecified`。这两个事实**都不落盘**（社会镜映 `rebuild` 清空全部命题；沙箱按 M39.5 冻结口径不持久化），因此**重启前的 scope 本身不可得**。本轮交付的不是跨进程数值 diff，而是三件可核验物：① 重建边界处 before/after 的真实跳变观测（两端同进程可得）；② 封闭原因码；③ 跳变后果的可核验计数。检测**只读**：纯函数、零 I/O、不改任何输入、不新增写门、不发审计事件、不改写任何状态文件、不扩记忆 schema、**不修复**、不改 `passed` 判定。

**封闭原因码（5 个，位掩码）**

| 码 | 类型 | 含义 |
| --- | --- | --- |
| `IDENTITY_SCOPE_MIRROR_NOT_PERSISTED` | 结构性（恒置） | 社会镜映不落盘，重建即清空全部命题，跨进程边界的重启前 scope 不可得 |
| `IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED` | 结构性（恒置） | 沙箱配置不持久化（M39.5 冻结口径），跨进程的 `SandboxDomain` 不可得 |
| `IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED` | 条件性 | before == `SocialContext` 且 after != `SocialContext`：本次跳变由镜映重建清空造成 |
| `IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED` | 条件性 | 边界前后「是否处于 `SandboxDomain`」不同：沙箱配置在边界两侧不同 |
| `IDENTITY_SCOPE_VALUES_SUPPRESSED` | 条件性 | 存在稳定认领价值因 `current_scope != after` 而必然中性 |

**拍板项**

1. **只做边界观测 + 封闭归因 + 后果计数，不做跨进程 scope 数值 diff**。理由同 M44.3：重启前值不可得，强行比对只能是伪精确。利：结论可核验、不越界。弊：无法回答「重启前 scope 是什么」；跨进程边界只能报结构性原因码（集成测试固定 `jumps == 0`）。
2. **计数放在 `runtime.rs`，模块只做纯分类**。M43 静态边界测试 `identity_write_gates_stay_crate_private_and_appear_in_no_other_module` 禁止白名单以外的任何模块**出现** `IdentityOwnershipRegistry` 字样（即使只读借用）。本轮实测：首版模块直接借用注册表 → 该测试红（`identity_scope_jump.rs must not hold an identity write handle: IdentityOwnershipRegistry`）。改为 `Runtime::identity_scope_value_counts` 只读统计后传入 `stable_values` / `suppressed_values`，模块不持有任何身份注册表句柄。利：M43 冻结边界零改动（未放宽任何断言）。弊：计数逻辑的单元覆盖从模块移到 runtime 单测（`rebuild_boundary_counts_stable_values_suppressed_by_the_new_scope`，用真实 `StablyClaimed` 记录）。
3. **报告落 `RuntimeStats` + `AutonomyReport`，不改 `passed` 判定、不动 ci-smoke 轨迹**。理由与 M44.3 相同：门禁基线零风险。实测 ci-smoke 新字段 `identity_scope_boundaries=143` / `jumps=0` / `reason_union=3`（= 两个结构性码），trace hash `10618009838705198424` 未漂移。
4. **删除 `OtherModel::latest_relationship()` 而不是留空实现**。它是无使用者的「全局最近他者」投影，正是 §4.3 要禁止的路径；留着等于留一个可被误接回的口子。历史全量视图仍用既有 `relationship_refs()`。利：结构上不可回归。弊：任何未来想「取最近他者」的代码必须显式选择作用域。
5. **未知 / 缺省 `relation_key` 一律中性**（`None`），不做「找不到就退回全局最近他者」。利：符合 §4.3「不得因存在某个历史他者而改变估值」。弊：跨他者的历史关系在决策中完全不可见，只能靠 M44.5 的对照脚本观察。
6. **不做社会镜映持久化**（§3.5 已冻结，另立工单）。利：不扩持久化底座。弊：社会镜映跨会话仍为空，门槛 7 的「关系历史」只能靠他者模型一侧承载。

**门禁实跑**（提交 `eade751` 之前，本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**736 passed / 0 failed / 0 ignored**（50 个 `test result: ok` 块），fasti-core lib **431 passed**（M44.3 基线 722 / 421，净增 6 项模块单测 + 4 项 runtime 单测 + 4 项集成测试）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` **未漂移**；新字段实读 `identity_scope_boundaries=143`、`identity_scope_jumps=0`、`identity_scope_reason_union=3`（smoke 配置了沙箱且不注入他者事件，边界前后 scope 均为 `SandboxDomain`，符合预期）。
- `git diff --check` 通过。日志：`/tmp/m444b_test_full.log`、`/tmp/m444b_smoke.log`（首轮含失败的全量日志 `/tmp/m444_test_full.log` 保留作 M43 边界冲突证据）。

**新增测试**

| 位置 | 用例 | 断言要点 |
| --- | --- | --- |
| `identity_scope_jump.rs` | `reason_codes_are_distinct_single_bits_and_slots_match` | 5 码单比特、互不重叠、槽位数一致 |
| `identity_scope_jump.rs` | `unchanged_scope_reports_structural_reasons_only` | 无跳变只报两个结构性码 |
| `identity_scope_jump.rs` | `mirror_rebuild_clearing_social_context_is_attributed` | SocialContext→非 SocialContext 归因镜映清空 |
| `identity_scope_jump.rs` | `sandbox_configuration_change_is_attributed_in_both_directions` | 沙箱配置变化双向归因 |
| `identity_scope_jump.rs` | `suppressed_counts_drive_the_suppression_reason` | 抑制计数驱动 `VALUES_SUPPRESSED`；0 抑制不置位 |
| `identity_scope_jump.rs` | `evaluation_is_pure_and_repeatable` | 幂等 |
| `runtime.rs` | `decision_context_is_neutral_without_a_current_other_event` | 无当前他者事件 → 关系中性 |
| `runtime.rs` | `decision_context_scopes_the_relationship_to_the_current_other` | 按当前他者作用域化；未知 key 中性 |
| `runtime.rs` | `mirror_rebuild_boundary_reports_the_identity_scope_jump` | 重建边界报 SocialContext→Unspecified 跳变 |
| `runtime.rs` | `rebuild_boundary_counts_stable_values_suppressed_by_the_new_scope` | 真实 `StablyClaimed` 记录的稳定/抑制计数 |
| `m44_scope_tests.rs` | `relationship_reference_is_neutral_without_a_current_other_event` | 集成：无当前他者事件中性 |
| `m44_scope_tests.rs` | `relationship_reference_never_leaks_across_others` | 集成：跨他者不串用 |
| `m44_scope_tests.rs` | `rebuild_boundary_reports_identity_scope_jump_from_social_context` | 活会话 `restore_memory()` 边界报跳变 |
| `m44_scope_tests.rs` | `fresh_process_boundary_reports_structural_reasons_without_claiming_a_jump` | 新进程边界只报结构性码、`jumps == 0`、状态文件字节不变 |

**远端 CI 证据**

- 代码提交 `eade75128e199ca1622c50137287d78cf584396c` → CI run `47488346863`（`CI`，`.github/workflows/ci.yml`），结论见 M44.4 handoff（`/home/user/Doubao/chats/3845398006262272/M44-HANDOFF-2026-12-05-M44.4.md`）。本轮未触发 Release Gate。

**遗留**

- 社会镜映持久化未做（§3.5 冻结，另立工单）。
- 跨进程 scope 数值 diff 不可得，只给封闭原因码 + 抑制计数（拍板 1）。
- M44.3 检出的 `EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 差异仍未修（是否修需另立工单）。
- `decide_with_options()` 路径仍不应用关系权重（只有 `decide()` → `generate()` 会），本轮未改。

**回滚**：单提交 revert（`eade751`）；`latest_relationship()` 需随 revert 一并恢复（无其他使用者，恢复无副作用）；报告字段与只读模块可整体移除，不影响任何写入路径与持久化格式。

### 10.4 M44.5 多会话多他者对照验收

**改动**

| 文件 | 内容 |
| --- | --- |
| `crates/fasti-core/tests/m44_contrast_tests.rs`（新） | 6 项集成测试：四条件估值可归因、非谨慎类不受关系影响 + 无他者中性、关系侧写入不触碰自我模型/身份/标签、关系句柄不越出白名单模块、跨会话恢复后对照仍可归因、两次运行观测逐位一致 |
| `crates/fasti-bench/src/bin/relationship-contrast.rs`（新） | 独立对照二进制：固定基线 `DecisionContext` + runtime 作用域化关系引用；四条件 + 中性 + 真实重启恢复 + 六个 `no_leak_*` + `final_action_kind_differs` + `audit_events` + FNV-1a 64 `contrast_trace_hash` + `passed`；JSON 输出 |
| `scripts/m44-relationship-contrast.sh`（新，`+x`） | 独立入口：release 构建 → 两个独立状态目录各跑一次 → 断言 `passed` / 两次哈希一致 / 权重 `[1500,500,0,500]` / 非谨慎类关系账本全 0 / 中性关系账本 0 / 恢复 `counter_count == 0` / `recovery_reason_union & 1` / 六个 `no_leak_*` 全 true；支持 `--expect <hash>` |
| `crates/fasti-bench/Cargo.toml` | 新增 `default-run = "fasti-bench"`（见拍板 5） |

**对照设计（同一脚本、仅关系条件不同）**

| 条件 | observer | 支持 / 反证 | `relation_key` | 关系权重 bp | 谨慎类候选 `total_benefit` | 谨慎类关系账本 | 非谨慎类关系账本 | 所选计划关系账本 | disposition / 首步 kind / 置信度 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A | 23 | 3 / 0 | 1507330 | 1500 | 4800 | 1500 | 0 | 1500 | 0 (Execute) / 0 (Observe) / 10000 |
| B | 24 | 3 / 2 | 1572866 | 500 | 3800 | 500 | 0 | 500 | 同上 |
| C | 25 | 2 / 2 | 1638402 | 0 | 3300 | 0 | 0 | 0 | 同上 |
| D | 26 | 1 / 0 | 1703938 | 500 | 3800 | 500 | 0 | 500 | 同上 |
| 中性 | — | — | 0 | 0 | 3300 | 0 | 0 | 0 | 同上 |

条件 B 与 D 权重相同（500）但 `relation_key` 不同：用于证明归因走 key，不走数值。

**§6 验收② 的可复现结论（必须与结论一起引用）**

- 差异**可观测且可归因到具体 `relation_key`**：谨慎类候选 `total_benefit` 为 `[4800, 3800, 3300, 3800]`、谨慎类关系账本为 `[1500, 500, 0, 500]`、所选计划的关系账本逐条等于该 key 的权重；非谨慎类候选关系账本恒为 0。
- 最终行动**种类**在四个条件下**未变**：实测 `disposition_code=0`、`first_kind_code=0 (Observe)`、`outcome_confidence_bp=10000` 全部相同，`final_action_kind_differs=false`。工单 §4.4 不要求「行动必然不同」，要求「差异与归因可审计」，因此这不是缺口。
- 「不可观测」的可复现证据与原因（§6② 要求，不得只写「未观察到」）：证据是两次独立运行（两个独立状态目录）`contrast_trace_hash=3837772919514919279` 逐位一致、`audit_events=117`、`final_action_kind_differs=false`；原因是关系账本**只**进入谨慎类候选（`Observe` / `RequestConfirmation`）的 `total_benefit`（决策侧唯一消费点：`decision.rs` `generate()` 中 `if matches!(kind, Observe | RequestConfirmation) { … ledgers.relationship_bp = relationship.relation_weight_bp }`，且 `relationship_bp` 计入 `ValueLedgers::total_benefit()`），在本轮固定基线上下文下**不足以翻转** disposition 判定。本轮**不声称**「关系权重永远不影响行动种类」——只声称在给定基线下不翻转，且差异在候选估值与所选计划的关系账本上可观测、可归因。
- 跨会话：真实重启后（同一状态文件、新 `Runtime`）恢复权重为 `[1500, 1500, 1000, 500]`，`recovery_reason_union=7`（`SUPPORT_ONLY(1) | DECAY_NOT_PERSISTED(2) | THREAT_NOT_PERSISTED(4)`），`persisted_relation_keys=4` / `restored_identities=4` / `evicted=0` / `invalid_records=0`；有反证的条件 B / C 恢复后权重更高（500→1500、0→1000），归因「反证不跨会话」，与 M44.3 封闭原因码一致。

**静态 + 动态无泄漏双证**

- 静态（两层，避免假阳性）：
  - 关系权重 / 引用句柄（`OtherRelationshipRef`、`relation_weight_bp`、`other_relation_key`、`relationship_refs`、`relationship_ref(`、`OtherIdentityState`）只允许出现在白名单模块 `other_model.rs / other_recovery.rs / runtime.rs / decision.rs / lib.rs / social_mirror.rs`；
  - 标签侧模块（`self_model.rs / identity_ownership.rs / identity_narrative.rs / growth_registry.rs / goal.rs / goal_store.rs / learning.rs / l6_coordinator.rs / l6_proposal.rs / language_control.rs / language_interpreter.rs / language_session.rs`）的**非测试前缀**（截到第一个 `#[cfg(test)]`）不得出现 `other_model`；唯一例外 `l6_model.rs`（M40 冻结的只读 `OtherModelSnapshot` 投影），并额外断言其非测试前缀不含任何关系权重 / 引用句柄；
  - 实测无假阳性：`self_model.rs:448`、`l6_coordinator.rs:451`、`language_interpreter.rs:638` 的 `other_model` 命中都在 `#[cfg(test)]` 之后；`l6_proposal.rs:120` 的 `relation_key` 属于 `L6ProposalPayload::Memory` 提案载荷，不是关系权重句柄。
- 动态：先建立他者身份 → 取基线 → 只做关系侧写入（`record_other_counter` ×2）→ 断言 `self_model_snapshot()` / `identity_registry()` / `identity_narratives()` / `identity_migrations()` / `growth_registry()` / `goal_snapshot()` / 六个 scope 下的 `identity_decision_hint()` 全部逐位不变；同时断言关系权重确实变了（`counter_count == 2`、`relation_weight_bp == 500`），证明「未变」不是写入没生效。
- 成长只读视图的边界（实测发现）：`growth_view()` **整体相等会失败**——`evidence_refs` 中 `source_code=3 (GROWTH_VIEW_OTHER_REF)` 条目的 `evidence_id` 从 31 前进到 48（`ref_id = relation_key` 不变）。判定：这是「最新证据是谁」的**证据索引指针**，不是关系权重、也不是标签写入。断言改为字段级：标签侧字段（`registry_len / registry_event_len / registry_sample_len / learning_entries / procedural_memory_records / other_identities / social_propositions / provenance_events`）逐位不变、`evidence_refs` 条数不变、每条 `source_code` 与 `ref_id` 不变、非 `OTHER_REF` 条目逐位不变。

**拍板项**

1. **对照层面选「同一固定 `DecisionContext` + runtime 作用域化引用」**，`other_relationship` 由公开访问器 `scoped_other_relationship(Some(key))` 提供（与 runtime 内部接线同一入口）。理由：tick 路径的决策只暴露 `last_decision_code` / `last_decision_explored`，不暴露候选估值，`decision_context` 是私有的。利：对照可重放、可审计、字段级可比。弊：**不覆盖 tick 端到端估值**（该接线由 M44.4 的 runtime 单测 `decision_context_scopes_the_relationship_to_the_current_other` 覆盖），必须写进文档。
2. **四个条件里放一组「同权重不同 key」（B / D）**。利：直接证明归因走 `relation_key` 而非数值巧合。弊：条件数多一格。
3. **最终行动种类不要求不同，只记录 + 归因断言**：断言「所选计划的关系账本 ≤ 该 key 权重」且「若所选计划首步是谨慎类动作，其关系账本必须等于该 key 权重」。利：符合 §4.4 口径且不制造假失败。弊：不给「关系必然改变行动」这种更强结论（本轮也不需要）。
4. **静态无泄漏分两层白名单**（句柄层 + 标签侧模块层）。利：避免把 `l6_proposal.rs` 的提案载荷 `relation_key` 误判成关系权重句柄。弊：白名单需随新模块手工维护。
5. **`crates/fasti-bench/Cargo.toml` 加 `default-run = "fasti-bench"`**。实测：新增第二个 bin 后 `cargo run -p fasti-bench -- --mode sandbox` 报 `could not determine which binary to run`（`available binaries: fasti-bench, relationship-contrast`），ci-smoke 直接红。选择 manifest 最小改动，**`scripts/ci-smoke.sh` 一行未改**；备选（把 bin 挪到别的 crate）会扩大改动面，未采用。利：门禁基线零风险。弊：`fasti-bench` 包的 `cargo run` 语义被固定。
6. **状态文件路径由脚本以 `--state-file` 传入，bin 内不出现任何 `.fasti` 字面量、不调用任何写文件 API**。实测：首版 bin 内 `std::fs::create_dir_all` + `state_dir.join("memory.fasti")` 打红 `m39_boundary_tests` 两项（`file_writes_stay_inside_the_authorized_writers`：`relationship-contrast.rs:304 uses ["create_dir"]`；`state_file_names_appear_only_in_the_composition_root`：`memory.fasti` 只能由组合根 `crates/fasti-autonomy/src/lib.rs` 命名）。改为「脚本 `mkdir -p` + 命名路径、bin 只经 `FileMemoryStore` 存储端口」后 8 项全绿。**M39.5 冻结边界零改动（未放宽任何断言）**。利：单写者 / 唯一命名者边界保持。弊：bin 的入口前置条件（状态目录须已存在）需在文档写明——若直接运行 bin 而父目录不存在，产出 `passed=false` 且恢复侧全零（不会伪称通过）。
7. **独立 `contrast_trace_hash` 用 FNV-1a 64 链式哈希**（`FNV_OFFSET_BASIS=0xcbf29ce484222325`、`FNV_PRIME=0x100000001b3`），覆盖两会话的 audit 事件（`id / time_ns / source / target / kind / payload` 4 字 / `parents` / `parent_len`）与全部观测元组。理由：与 ci-smoke 的 `DefaultHasher` 口径不同且**工具链无关**，可长期复验。弊：两个哈希口径不可互相比较，必须分别记录。
8. **脚本不进 `ci-smoke.sh`、也不进 `.github/workflows/ci.yml`**（§3.6 只要求不进 ci-smoke；本轮同样不引入新门禁面，与 M44.3 / M44.4 拍板一致）。利：门禁面不扩大、trace hash 不漂移。弊：关系对照的回归只能靠 `cargo test`（集成测试 6 项）+ 手工 / 后续工单跑脚本发现。

**门禁实跑**（提交 `3293175` 之前，本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**742 passed / 0 failed / 0 ignored**（52 个 `test result` 块），fasti-core lib **431 passed**（M44.4 基线 736 / 431，净增 `m44_contrast_tests` 6 项；新增 `src/bin/relationship-contrast.rs` 的 unittests 块为 0 项，属 cargo 对 bin target 的默认行为）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` **未漂移**（`identity_scope_boundaries=143 / jumps=0 / reason_union=3` 与 M44.4 一致）。
- `bash scripts/m44-relationship-contrast.sh`：`RELATIONSHIP CONTRAST: conditions=4 restored=4 audit_events=117 final_action_kind_differs=False contrast_trace_hash=3837772919514919279 OK`（两次独立运行哈希一致）。
- `git diff --check` 通过。日志：`/tmp/m445b_test_full.log`（全绿）、`/tmp/m445_test_full.log`（首轮含 M39 边界失败的证据）、`/tmp/m445b_smoke.log`、`/tmp/m445_run_final.json`。

**新增测试**

| 位置 | 用例 | 断言要点 |
| --- | --- | --- |
| `m44_contrast_tests.rs` | `relationship_conditions_change_candidate_valuation_attributably` | 四条件谨慎类 `total_benefit` / 关系账本 / 所选计划关系账本按 key 可归因；非谨慎类关系账本恒 0 |
| `m44_contrast_tests.rs` | `relationship_weight_stays_off_non_cautious_options_and_neutral_without_other` | 非谨慎类不受关系影响；无他者时关系账本 0 |
| `m44_contrast_tests.rs` | `relationship_only_writes_leave_self_model_identity_and_labels_untouched` | 关系侧写入后自我模型 / 身份注册表 / 自传链 / 迁移 / 成长注册表 / 目标 / 六 scope 身份提示逐位不变，且关系权重确实变化 |
| `m44_contrast_tests.rs` | `relationship_handles_stay_out_of_self_identity_and_label_modules` | 两层静态白名单；`l6_model.rs` 例外且不含关系句柄 |
| `m44_contrast_tests.rs` | `cross_session_restore_keeps_the_contrast_attributable` | 真实重启后恢复值与封闭原因码；对照仍可归因 |
| `m44_contrast_tests.rs` | `contrast_observations_are_deterministic_across_two_runs` | 两次运行观测逐位一致 |

**远端 CI 证据**

- 代码提交 `329317577a87ee91b5c3ae5b05e0b1494e4cc0c1` → CI run `47490878713`（`CI`，`.github/workflows/ci.yml`），job `Linux PR deterministic gate` conclusion=**success**。本轮未触发 Release Gate。
- 本节回写提交与其 CI 证据见 M44.5 handoff（`/home/user/Doubao/chats/3845398006262272/M44-HANDOFF-2026-12-05-M44.5.md`）。

**遗留**

- 对照不在 tick 端到端层面做（拍板 1）：tick 路径不暴露候选估值，接线由 M44.4 runtime 单测覆盖。
- `growth_view()` 的 `GROWTH_VIEW_OTHER_REF` 证据指针会前进；本轮按「证据索引指针、非标签写入」处置并做字段级断言，是否把该指针排除在「标签不变」口径之外由后续工单决定。
- M44.3 检出的 `EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 差异仍未修（是否修需另立工单）。
- `decide_with_options()` 路径仍不应用关系权重（只有 `decide()` → `generate()` 会），本轮未改。
- 关系对照脚本不进任何 CI 工作流（拍板 8）。
- bin 的入口前置条件（状态目录须已存在）只在文档写明，未在 bin 内加只读守卫。
- 社会镜映持久化未做（§3.5 冻结，另立工单）。
- 关系权重不是信任 / 依恋 / 亲密度度量；不证明人格、自我意识、灵魂、人格权、主观体验或门槛 8。

**回滚**：单提交 revert（`3293175`）；`default-run` 与两个新文件可整体移除，不影响任何写入路径、持久化格式与 ci-smoke 轨迹。

### 10.5 M44.6 外部长期观察协议立项、文档矩阵与 Git/CI 收口

**改动**（纯文档，零代码改动）

| 文件 | 内容 |
| --- | --- |
| `docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`（新） | 外部长期观察协议**立项**：A 类系统侧只读读数（6 项）与 B 类人类侧判断（5 项）、六条记录口径、不可宣称事项、明确不做、立项状态与下一步前置 |
| `docs/M44-CLOSURE-2026-12-05.md`（新） | M44 收口记录：六个自主拍板、交付范围、测试与门禁证据、路线图三条 + 工单九条验收映射、静态边界复核、未成立事项、主线意义、回滚方案、下一步 |
| `docs/M44-WORK-ORDERS.md` | 本节（§10.5） |
| `docs/architecture-design-spec.md`（仓库根 `docs/`） | v0.51 → **v0.52**：状态段改写为 M44；新增 §5.14 长期关系可观测性边界与 `SPEC-REL-01` 至 `SPEC-REL-04`、`SPEC-OBS-01` 五条稳定条款；M44 实现状态与证据边界两段；§7 门槛段补 M44；§9 索引与 §10 变更记录 |
| `docs/component-registry.md`（仓库根 `docs/`） | 前置基线与对应正本更新；§2 基线计数改 M44 口径并加 M44 收口段；新增 §3.17 长期关系可观测性面；门槛 6/7/8 行与 §5.1/§5.2/§5.3 更新 |
| `prototype/m2/README.md` | 源码树补 `other_recovery.rs` / `identity_scope_jump.rs` / M44 三项集成测试 / `relationship-contrast` bin / `m44-relationship-contrast.sh`；M36 段衰减口径句更新为 M44.2 新口径并标注来源（原 `:632`，改后 `:635`）；新增 `## M44 长期关系可观测性冻结（2026-12-05）` 段 |
| `prototype/m2/docs/M26-ROADMAP-2026-12-03.md` | 门槛 6/7/8 行补 M44；§9 M44 小节补收口状态与验收结论；依赖行更新（外部长期观察协议已立项未实现、M47 归档） |
| `prototype/m2/docs/MAINTENANCE-OPERATIONS.md` | 新增 §17 M44 长期关系可观测性运维口径（独立脚本入口与断言、报告字段、排查顺序、未成立项） |
| `prototype/m2/docs/M36-WORK-ORDERS.md` | §7.1 衰减口径加 M44.2 指针（**不改历史结论**） |

**拍板项**

1. **外部长期观察协议只立项不实现**（§3.8）。交付协议文档（观察项、记录口径、不可宣称事项），不接任何外部平台、不实现自动上报、不采集真实人类观察数据。利：满足路线图「M44 前立项、M47 矩阵归档」且不越界。弊：协议本身不产生数据，门槛 8 仍无任何结论。
2. **协议把观察项拆成 A/B 两类并写死「不得互相替代」**。A 类是系统侧只读读数（只作情境记录、不作判定），B 类是只能由外部观察者记录的人类侧判断；M44.5 的 `contrast_trace_hash`、关系权重、关系账本、对照差异**一律不得**作为观察项「已通过」证据，也不得作为门槛 7/8 证据。利：防止工程指标冒充门槛 8。弊：协议短期内无法给出任何结论。
3. **B 类必须同时记录反例**（B3/B4）。只记正面证据的观察记录在归档时标注「不完整」。利：与 M43「冲突与异议不得删除或平均」同源的证据纪律。弊：观察记录成本上升。
4. **总纲新增五条稳定条款而不是只加一段叙述**。`SPEC-REL-01`（周期衰减，参数为具名拍板常量、衰减不跨会话）、`SPEC-REL-02`（关系引用按当前交互对象作用域化、无对象中性）、`SPEC-REL-03`（跨会话差异只读检测 + 封闭原因码、不扩 schema、不修复）、`SPEC-REL-04`（关系数据不得写入自我模型/身份注册表/全局标签；关系对照独立于 ci-smoke、独立 trace hash 单独记录）、`SPEC-OBS-01`（外部长期观察协议只立项不实现；门槛 8 只能由外部纵向观察回答）。利：跨卷、路线图与工单可按 ID 引用，不随行号漂移。弊：条款数增加，需在 §9 索引同步维护。
5. **文档矩阵一次提交**（协议 + closure + 总纲 + 注册表 + README + 路线图 + 运维手册 + M36 指针），与 M43.8 同做法。利：文档口径一次对齐、可原子回滚。弊：单提交体积较大（纯文档，无代码风险）。
6. **M36 工单只加指针不改历史结论**。M36 §7.1「时间衰减步长 `OTHER_DECAY_STEP_BP=500` 与陈旧阈值 `OTHER_STALE_AFTER_NS=100_000` 保持确定性、有界、可重放；后续如微调必须沿用逻辑时钟刻度」是 M36 冻结口径，本轮在其后追加一行 M44.2 口径更新指针。利：历史工单可审计、不被改写。弊：读者需跳到 M44 工单 §10.1 才看到新口径。
7. **README 的 M36 段直接更新为新口径并标注 M44.2**（README 是活文档）。利：避免读者按旧口径理解衰减。弊：与 M36 工单原文产生字面差异（已在 M36 工单加指针说明来源）。
8. **不把关系对照脚本写进运维手册的「验证命令」必跑清单**。§17 只写「按需运行 + 不在 CI 内 + 断言口径 + 排查顺序」。利：不引入新门禁面。弊：关系路径回归仍依赖人工按需执行。

**门禁实跑**（本轮纯文档改动，提交前本地全绿）

- `cargo fmt --all -- --check` 通过；`cargo check --workspace --all-targets` 通过、0 warning。
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**742 passed / 0 failed / 0 ignored**（52 个 `test result` 块），fasti-core lib **431 passed**（与 M44.5 代码收口一致，纯文档改动无测试变化）。
- `bash scripts/ci-smoke.sh`：`passed=true`、trace hash `10618009838705198424` **未漂移**。
- `bash scripts/m44-relationship-contrast.sh`：`contrast_trace_hash=3837772919514919279`（两次一致）。
- `git diff --check` 通过。本机无 `cargo-clippy` 组件，未跑 clippy。

**远端 CI 证据**

| 提交 | 内容 | CI run | conclusion |
| --- | --- | --- | --- |
| `162b870` | M44.6 文档矩阵（协议 + closure + 本节 + 总纲 v0.52 + 注册表 §3.17 + README + 路线图 + 运维手册 §17 + M36 指针） | `47493003967` | success（job `Linux PR deterministic gate`） |

- 本节的 CI 证据回写提交（只回填本表与 `docs/M44-CLOSURE-2026-12-05.md` §3.4 的远端 run，并更正协议 A3/A4 的报告字段名为代码实际字段）其远端 run 记录在交接件 `/home/user/Doubao/chats/3845398006262272/M44-HANDOFF-2026-12-05-M44.6.md`，不在本表内自引用。本轮未触发 Release Gate。

**遗留**

- 外部长期观察协议**未实现**、无观察数据、门槛 8 无结论；真正执行需另立工单并先解决零原文、单写者、隐私伪名化、留存与撤回、评审与归档五项前置。
- M44.3 检出的 `EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 仍未修（是否修需另立工单）。
- `decide_with_options()` 路径仍不应用关系权重，本轮未改。
- `growth_view()` 的 `GROWTH_VIEW_OTHER_REF` 证据指针口径待后续工单决定。
- 关系对照脚本不进任何 CI 工作流；独立对照 bin 的入口前置条件（状态目录须已存在）未加只读守卫。
- wall-clock 门禁分层（PR 门禁 vs 每日 Release Gate）**未拍板**；Release Gate 的 `verify.sh` bench 断言同样会被抖动打红。
- 社会镜映持久化未做（§3.5 冻结，另立工单）。
- M39 遗留缺口（`goals.fasti` / `learning.fasti` 无 schema 版本号字段、压缩失败无外部告警通道、跨文件水位差窗口只检测不对账）归 M45。
- 关系权重不是信任 / 依恋 / 亲密度度量；不证明人格、自我意识、灵魂、人格权、主观体验或门槛 8。

**回滚**：文档 revert（协议、closure、本节、总纲 §5.14 与五条条款、注册表 §3.17、README M44 段与 M36 段口径更新、路线图、运维手册 §17、M36 工单指针），不影响任何代码行为、持久化格式与门禁判定。
