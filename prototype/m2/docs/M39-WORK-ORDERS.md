# M39 工单：持久化、崩溃恢复与资源边界加固

- 冻结时间：2026-12-05
- 开工 HEAD：`b00f98a1cb38347a8e49bf3a5b513e0edbf1ff65`（M43.8 文档收口）
- 主线位置：M43 身份与价值所有权收口后；补齐阶段 D 遗留的持久化/崩溃/资源门槛加固；M44 长期关系 soak 与 M45 运维部署加固的**共同前置**
- 主要范围：学习候选 N 阻塞的显式处置、学习 journal 压缩失败可观测与上界、三个状态文件的真实进程崩溃阶段 drill 与恢复校验、单写者持久化边界与沙箱不持久化口径冻结、长稳 soak 资源上界复核
- 范围纪律：本里程碑只交付可引用、可审计、可重放、可回滚的工程持久化契约；不把崩溃恢复、重放一致或资源上界包装成断电级持久化、硬实时、真实记忆可靠性、人格、自我意识或门槛 8 证据

## 1. 大白话目标

M43 解决的是「这个想法从哪来、我是否认领、为什么认领、反对意见是什么、错了怎么退」。但 M43.5、M42c 都把流水写进**同一批状态文件**，而这批文件的崩溃语义从来没被系统验证过。M39 要解决的是更底层的问题：**进程在任何时点被杀掉之后，系统会不会重复学习、会不会重复完成目标、会不会卡在一个永远重试不下去的候选上、会不会悄悄把日志撑爆。**

本里程碑不做断电级持久化、不做跨文件事务、不做 WAL。它只把四件事做实：

1. **阻塞候选 N 必须可见、可重试或可处置**，不能靠「必须重试同一动作」这一条人工纪律兜底。
2. **压缩失败必须可观测、有上界**，不能靠「需运维监控」这句话兜底。
3. **三个状态文件必须有真实进程 SIGKILL 的崩溃阶段 drill**，不能只有进程内故障注入。
4. **沙箱/躯体不持久化必须从「现状」升级为「冻结口径」**，写清重启不连续是设计选择而不是缺陷。

一句话：**M39 让「崩溃后不双学、不双完成、不卡死、不撑爆」从文档承诺变成有 drill 证据的工程底线，而不是宣称系统已经可靠或已经连续。**

## 2. 现状实读（M39.1）

### 2.1 路线图与正本要求

1. 路线图 `M26-ROADMAP-2026-12-03.md:262-275` 定义 M39：目标「修补 M24/M25 已知工程缺口，形成可运维的单写者持久化边界」，体量 L。
2. 路线图列出五项主要工作：① 修复「学习追加后、目标提交前崩溃」的进度/学习水位差；② 处理阻塞候选 N，使后续不同动作可恢复；③ 学习 journal 压缩失败计数、告警和无界增长治理；④ 状态快照版本、恢复校验、崩溃阶段 drill；⑤ 明确沙箱状态是否持久化以及重启策略。
3. 路线图列出三条验收断言：崩溃续跑不重复增强学习、不重复完成目标；pending 任务和阻塞候选可见、可重试或可处置；长 soak 的 RSS、文件字节、队列和日志水位有上界。
4. 路线图 `:425` 明确「M44 依赖 M36/M37/M39 且必须另立外部长期观察协议；M45 依赖 M39」。
5. 路线图 `:436-445`（§12）要求每个里程碑回写：契约卡或端口定义、实现与测试、故障注入/边界/soak 证据、基准数值与资源上界、总纲段落与 changelog、README/运维手册必要段落、Git 提交与交接件、未实现边界清单。
6. 总纲 `:91`（M33）与 `:332`（M25）已写明 Sandbox/Somatic 为纯内存热状态、重启固定重建；本里程碑要把它从散落描述冻结为单一契约口径。

### 2.2 当前代码证据（已核实）

1. **M39 从未开工**：`prototype/m2/docs/` 下无 `M39-WORK-ORDERS.md`；`git log --all` 无 M39 提交；路线图 M39 段无收口状态。`docs/component-registry.md:177` 仍停留在「下一里程碑：M39 持久化/崩溃/资源门槛加固」。
2. **三个状态文件**：`crates/fasti-autonomy/src/lib.rs:301-303` 使用 `memory.fasti` / `goals.fasti` / `learning.fasti`（目录 `fasti-autonomy-state`，`:57`）。M42c 成长流水与 M43 身份行（IV/IE/IC/IN/IT）都在同一个 `memory.fasti` 内。
3. **沙箱行动提交顺序**（`crates/fasti-core/src/runtime.rs:4755-4830`）：`learning.preview` → `append_learning_update`（`:4764`）→ `commit_outcome_ledger`（`:4782`，内含 `replace_goal_snapshot`）→ `learning.apply_with_rate`（`:4805`）→ 回写 sandbox（`:4817`）。
4. **水位差窗口确实存在**：`apply_with_rate` 失败时只记 `learning_store_failures` + 学习 fault 后 `return true`（`:4805-4812`），但此时**目标账本已提交、sandbox 未回写**。M24 基准文档 `benchmarks/2026-12-03-m24-sandbox-learning.md:53` 已承认「`learning.apply` 位于目标提交之后，若其失败则目标可能已提交（preview 已校验，正常路径不应触发）」——「正常路径不应触发」是判断，不是证据。
5. **阻塞候选 N 的原始记录**：`benchmarks/2026-12-03-m24-sandbox-learning.md:97`（第 9 条）写明：候选 N 已写入学习存储但目标提交失败时，后续动作必须携带完全相同的候选 N 才能通过逐项校验；目标被 abandon/切换或原动作已不可重试时，**N 可能持续阻塞不同动作**；当前处置原则是必须重试同一动作，无法重试时需显式恢复或人工处置；`prepared`/`abort` 记录留待后续里程碑。当前代码中 `prepared`/`abort` 概念**零命中**（`learning_store.rs`/`learning.rs`/`runtime.rs` grep 无结果）。
6. **学习 journal 压缩语义**（`crates/fasti-core/src/learning_store.rs`）：header `FASTI-LEARNING-V1`（`:28`）、阈值 `COMPACT_JOURNAL_LINES = 1_024`（`:31`）、`fail_compact` 为 `#[cfg(test)]` 故障注入（`:96`、`:193-196`）、append 后 best-effort 压缩（`:226-241`，注释明确「失败时保留高水位 journal_lines，下次追加再次尝试，不在此处返回 Err（否则重试会重复写 U 行导致回放 Corrupted）」）。**无失败计数、无告警、无硬上界**；`journal_lines` 在持续失败下只增不减。README M24 行已写明「持续压缩失败时 journal 可能增长，需运维监控」。
7. **未知行前缀 fail-closed**：`learning_store.rs:459` 对非 `E`/`U` 前缀直接 `PortError::Corrupted`。因此任何新增行类型都会让旧二进制对新文件 fail-closed（与 M43.5 写出的文件对 M42c 二进制 fail-closed 同向）。
8. **恢复校验现状**：learning header 带 4 字段水位并校验 `next_outcome_id == last_outcome_id + 1`（`:418-434`）；goal header `FASTI-GOALS-V1`（`goal_store.rs:14`）、历史容量 256（`:15`）、加载时 compact（`:346`）、测试 `file_store_recovers_and_compacts`（`:603`）；memory DTO 经 M34 V3、M42a V4 迁移。三者都**没有 schema 版本号字段**（版本即 header 字符串），也**没有跨文件水位一致性校验**。
9. **崩溃 drill 现状**：真实子进程 SIGKILL 只存在于 `crates/fasti-core/tests/crash_recovery_tests.rs`（227 行，6 个测试：accept 后、commit 后、completion 后、压缩前、压缩后），覆盖的是**维护任务 journal**（M12/M13/M14），不覆盖三个状态文件。M42c 收口明确「不实现 compact/淘汰、跨文件事务」。
10. **沙箱不持久化现状**：总纲 `:91`、`:332` 与测试 `crates/fasti-core/tests/m24_runtime_tests.rs:263`（`learning_restores_across_sessions_while_sandbox_restarts_from_one`）三处一致，但无单一冻结条款。
11. **M38 收口形态**：`M38-WORK-ORDERS.md` 已有 §9–§11 收口记录（含 §11.4 Git 与 CI 证据），但路线图 M38 标题未标「已完成」、无 `M38-CLOSURE` 文件。属文档形态缺口，不阻塞 M39。

### 2.3 已确认缺口（按路线图五项逐项核对）

| 路线图项 | 当前状态 | 判定 |
| --- | --- | --- |
| ① 学习追加后、目标提交前崩溃的水位差 | 提交顺序已定且有失败记账；但「目标已提交、学习未 apply、sandbox 未回写」窗口无对账、无 drill、无恢复路径 | **未完成**（部分机制已存在） |
| ② 阻塞候选 N | M24 文档记录为已知风险，代码无 prepared/abort，靠「必须重试同一动作」纪律 | **未开始** |
| ③ 压缩失败计数/告警/无界增长 | best-effort 重试已有；计数、告警、硬上界全无 | **未完成** |
| ④ 快照版本/恢复校验/崩溃阶段 drill | 单文件恢复校验部分存在；真实进程 drill 只覆盖维护 journal | **未完成** |
| ⑤ 沙箱是否持久化与重启策略 | 行为已实现且三处描述一致；缺冻结条款与 drill 佐证 | **待冻结**（非未实现） |

## 3. 自主拍板的设计方案

### 3.1 不新增第四个主状态文件，处置记录写进同一 `learning.fasti`

M39.2 的 prepared/abort 记录写进现有 `learning.fasti`，复用同一原子替换、撕裂截断与损坏 fail-closed 语义。利：不触碰「不新增第四个主状态文件」冻结边界，`memory.fasti` 的 M42c/M43 语义完全不变。弊：`learning_store.rs:459` 对未知前缀 fail-closed，因此新行类型会让旧二进制对新文件 fail-closed，且必须明确 V1 文件被新二进制读取的兼容方向。**开工前必须先核实并拍板**：默认方案是新增行前缀 + 保持 `FASTI-LEARNING-V1` header + 旧行语义不变；若核实后发现 header 必须升版，则按 M43.5 同款口径处理（新文件对旧二进制 fail-closed，不提供向前兼容升级路径），并在 closure 显式标注。

### 3.2 不做跨文件事务，改为「可检测 + 可重放 + 可处置」

沿用 M42c 边界，不引入 WAL、两阶段提交或新日志文件。三个文件各自保留水位与恢复校验，跨文件不一致通过 prepared/abort 记录与崩溃 drill 显式暴露，并提供只读可见性与显式处置入口。利：不引入新机制复杂度，不新增文件与写者。弊：极端崩溃下需要显式处置（恢复 API 或人工），不能自动达到完全一致——这一点必须写进验收口径，不能含糊。

### 3.3 压缩失败优先「可观测」，硬上界作为第二道且 fail-closed

M39.3 先加失败计数、统计/审计透出与运维可见性；再设硬上界。触发硬上界时**拒绝新追加并记 fault**，不静默丢弃、不无限增长。理由：学习账本是决策依据，静默丢弃会让「可重放」失真；拒绝追加让动作可重试且故障可见，符合既有 fail-closed 纪律。弊：极端磁盘故障下闭环会停而不是继续学——这是「可审计优先于继续运行」的有意取舍。

### 3.4 沙箱/躯体不持久化冻结为正式契约

重启固定从初始水位重建。理由：沙箱是环境代理而非个体记忆，持久化它会把环境状态误当内部状态，且会让「重启不双学」的验证复杂化。弊：重启前后行为不连续，必须在总纲、组件注册表、运维手册三处写明「重启不连续是设计选择，不是缺陷」，并由 M39.4 drill 佐证。

### 3.5 崩溃 drill 沿用既有真实子进程模式

沿用 `crash_recovery_tests.rs` 的 `Child` + SIGKILL 模式，子进程只通过公开 API 驱动，不直写状态文件，不新增线程/异步/网络。

### 3.6 资源上界复核沿用 M38.6 soak 脚本

复用 `scripts/soak.sh`（1800 秒 realtime + 18,000 tick 无睡眠确定性重放）与既有 manifest/SHA-256 证据链，不新增长稳平台。

### 3.7 继续零新端口、零网络、零异步、零第三方依赖

端口总数保持 10，Event Payload 保持 `[u64;4]`，`fasti-core` 依赖保持为空。

## 4. 冻结的 M39 契约方向

### 4.1 候选 N 处置记录方向

- 记录类型只保存纯数值：outcome_id、目标 ID、动作 kind code、目标 kind code、四区水位、reward_bp、success、处置状态 code、原因 code、父事件/证据引用、时间戳。
- 处置状态至少区分「已准备未提交」「已中止」「已提交」「需人工处置」，且中止不得删除原候选行。
- 可见性：Runtime 提供只读查询，不新增写门；写门仍只有既有权威路径。
- 零自然语言原文：只保存 token、指纹、字节长度、枚举 code、证据 ID、版本号。

### 4.2 压缩可观测方向

- 压缩失败计数、连续失败次数、最近失败原因 code 需可从只读统计/报告读取。
- 硬上界为显式常量，触发即拒绝追加并记 fault；上界值与理由写入 closure。
- 不改变「压缩失败不回滚本次追加」的既有语义（否则重试会重复写 U 行导致回放 Corrupted）。

### 4.3 崩溃阶段 drill 方向

至少覆盖三类时点，每类都要有「不双学、不双完成」断言：

1. 学习候选行已落盘、目标未提交（候选 N 窗口）；
2. 目标已提交、学习 apply 未完成（水位差窗口）；
3. 三文件写入过程中撕裂（torn tail）与损坏（fail-closed）。

### 4.4 单写者边界方向

- 三个状态文件仍由 Runtime 组合根单写者持有；L6、语言解释器、外部 adapter、leaf module、测试脚本不得直写。
- 不新增 Publisher 权限，不新增第四个主状态文件。

## 5. 拆分工单

### M39.1 现状复核与工单冻结

- 核实路线图五项的真实剩余量，写入本工单；不改生产代码。
- 交付：本文件；开工 HEAD 与基线证据见 §9。

### M39.2 学习候选 N 阻塞的显式处置

- 先读 `learning_store.rs` 行格式与加载器未知前缀行为，按 §3.1 拍板并记录。
- 实现 prepared/abort 纯数值记录、只读可见性与显式处置入口；中止不删原行。
- 测试：候选 N 阻塞后不同动作可恢复；中止后可继续；重放一致；旧文件兼容方向有断言。

### M39.3 学习 journal 压缩失败计数、告警与硬上界

- 加失败计数、连续失败与原因 code 的只读透出；加硬上界常量与 fail-closed 拒绝。
- 测试：持续压缩失败下计数递增且 journal 有上界；恢复后压缩成功清零；拒绝路径记 fault 且不双写 U 行。

### M39.4 三状态文件真实进程崩溃阶段 drill 与恢复校验

- 按 §4.3 三类时点补真实子进程 SIGKILL drill；补跨文件水位不一致的只读检测。
- 测试：不双学、不双完成、撕裂可恢复、损坏 fail-closed、重放 trace 一致。

### M39.5 单写者持久化边界与沙箱不持久化口径冻结

- 在总纲、组件注册表、运维手册三处写明沙箱/躯体不持久化与重启重建口径；写明三文件无跨文件事务、跨文件不一致需显式处置。
- 不改行为，只冻结口径并补静态边界测试（无直写、无第四个状态文件）。

### M39.6 长稳 soak 资源上界复核

- 复用 `scripts/soak.sh`，复核 RSS、状态文件字节、队列、审计环、学习 journal 水位上界；归档 manifest 与 SHA-256。

### M39.7 文档矩阵、全量门禁、Git/CI 与 handoff 收口

- 回写总纲 changelog、组件注册表、README、路线图 M39 收口状态、M39 closure record 与主交付目录 handoff。

## 6. 全局验收口径

1. 崩溃续跑不重复增强学习、不重复完成目标（含候选 N 窗口与水位差窗口）。
2. pending 任务与阻塞候选可见、可重试或可处置；中止不删除历史。
3. 长 soak 的 RSS、文件字节、队列和日志水位有上界；压缩持续失败时 journal 不无界增长。
4. 三个状态文件的恢复校验、撕裂恢复与损坏 fail-closed 有真实进程 drill 证据。
5. 沙箱/躯体不持久化与单写者边界在总纲、注册表、运维手册三处口径一致，并有静态边界测试。
6. 端口总数仍为 10、Payload 仍为 `[u64;4]`、`fasti-core` 依赖仍为空；无网络、异步、线程、HTTP、SDK、账号、第三方依赖、Publisher 权限或第四个主状态文件。
7. 门禁：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`、`cargo test --workspace`、`bash scripts/ci-smoke.sh`、`git diff --check`；远端 CI conclusion=success。
8. **trace hash 纪律**：M39.2/M39.3 若改变提交顺序或新增行类型，ci-smoke trace hash 可能变化；变化必须在 closure 里给出因果说明并保留旧 hash 供对照，不得当作回归掩盖，也不得无声漂移。
9. 本机无 `cargo-clippy` 组件，任何文档都不得写「本地 clippy 通过」。

## 7. 明确不做

- 不做跨文件事务、WAL、两阶段提交或新日志文件。
- 不新增第四个主状态文件；不新增 `identity.fasti` 或 `prepared.fasti`。
- 不持久化沙箱/躯体热状态。
- 不做断电级持久化、真实磁盘故障注入平台或硬件掉电模拟。
- 不新增网络、异步、线程、HTTP、SDK、账号、第三方依赖或 Publisher 权限。
- 不实现 Growth compact/淘汰；不开放生产 loop 自动成长候选写入。
- 不改 Goal/Learning DTO 的既有语义（Goal/Learning 保持 V1）。
- 不宣称硬实时、断电级可靠、真实记忆可靠性、人格、自我意识、灵魂、人格权、主观体验、身份形而上学连续性、生物机制或门槛 8。

## 8. 风险与回滚

1. **行格式扩展使旧二进制 fail-closed**：与 M43.5 同向，可接受但必须显式标注；回滚为 revert 对应提交。
2. **M39.2 改提交顺序可能改变 ci-smoke trace hash**：按 §6.8 记录因果，不掩盖；若无法解释则视为回归并回滚。
3. **硬上界可能在极端磁盘故障下停止闭环**：属有意取舍；上界值与理由必须写入 closure，且拒绝路径必须记 fault 而非静默丢弃。
4. **真实子进程 drill 在 CI 上受 wall-clock 抖动影响**：非本轮改动导致的抖动如实记录后同 SHA 重跑，不得改代码掩盖。
5. **每个子工单独立提交、可原子回滚**；不得跨子工单混改生产代码。
6. **不覆盖他人文件、不强推、不改写历史**；push 被拒或认证失败时停止写操作并如实记录。

## 9. M39.1 基线证据

- 开工 HEAD：`b00f98a1cb38347a8e49bf3a5b513e0edbf1ff65`（M43.8 文档收口，local == origin/main）
- 远端 CI：run `47428919351` conclusion=success
- 测试基线：workspace **653 passed / 0 failed / 0 ignored**；fasti-core lib **381 passed**
- ci-smoke：`passed=true`，trace hash `10618009838705198424`（自 M43.1 起未变）
- 本地门禁：fmt clean、`cargo check --workspace --all-targets` clean、`git diff --check` clean
- 工具链：Rust 1.100.1（`export PATH=/home/user/.cargo/bin:$PATH`）；本机无 `cargo-clippy`
- 本工单为文档冻结，零生产代码改动，测试数量与 trace hash 不应变化

## 10. 子工单拍板记录（随实现回写）

### 10.1 M39.2 行格式拍板（§3.1 要求）

开工前核实结论：`parse_file` 的 header 解析只做 `strip_prefix(LEARNING_HEADER)` + 4 字段快照形态校验，
行前缀是独立 `match` 分发；未知前缀一律 `PortError::Corrupted`（`learning_store.rs` 的 `_ =>` 分支）。
据此拍板：

1. **新增行前缀 `C`，保持 `FASTI-LEARNING-V1` header 不变**。不升 header、不改 `LearningSnapshot` DTO
   （§7「不改 Goal/Learning DTO 的既有语义」），不新增文件；原子替换 / 撕裂截断 / 损坏 fail-closed 全部复用。
2. **兼容方向**：旧文件 → 新二进制行为完全不变（已测 `legacy_file_without_dispositions_loads_unchanged`）；
   **新文件 → 旧二进制 fail-closed**（`unknown_prefix_still_fails_closed`），无向前兼容升级路径，与 M43.5 同向。
3. **旧行语义不变**：`E` / `U` 行格式与重放语义零改动；`C` 行跨压缩保留，中止只追加不删原 `U` 行。

### 10.2 M39.3 压缩可观测与硬上界拍板（§3.3、§4.2 要求）

1. **可观测性只走只读透出，不新增行类型**。新增 `LearningCompactionHealth`（`journal_lines` /
   `compaction_failures` / `consecutive_compaction_failures` / `last_failure_code` / `at_hard_bound`，
   全纯数值）与 `LearningStorePort::learning_compaction_health`（带默认实现），Runtime 侧
   `learning_compaction_health()` 只读透出。利：不改文件格式、不新增旧二进制不兼容面、正常路径零额外写入，
   ci-smoke trace hash 保持 `10618009838705198424`。弊：失败计数是**本实例的**，不跨重启（重启后
   `journal_lines` 按文件实际 `U` 行数重算，上界本身仍然生效）。
2. **硬上界常量与理由**：`MAX_LEARNING_JOURNAL_LINES = 4 * COMPACT_JOURNAL_LINES = 4_096`。
   正常稳态 journal 不超过阈值 1_024；4 倍为瞬时磁盘故障（只读挂载、空间不足、权限抖动）留出
   3_072 次连续压缩重试机会，同时把 `learning.fasti` 的追加历史上界钉在约 4_096 行（数百 KB 量级）。
   触发即**拒绝追加并记 fault**，不静默丢弃：学习账本是决策依据，静默丢弃会让「可重放」失真。
3. **上界不是死锁**：达界时先给一次压缩恢复机会，仍达界才拒绝；磁盘恢复后下一次追加即可压缩成功并继续。
   幂等回放（重复编号）不受上界影响——它不写任何行。
4. **不改变「压缩失败不回滚本次追加」的既有语义**：失败只累加计数、保留高水位，下次追加再次尝试
   （回滚会让重试重复写 `U` 行导致回放 `Corrupted`）。
5. **上界按文件实际 `U` 行数判定**，重启不能绕过（`the_hard_bound_survives_a_reopen`）。
6. **未纳入本轮**：压缩失败告警未接入 autonomy 报告（属 M39.6/M39.7 的运维可见性收口）。

### 10.3 M39.4 崩溃 drill 构造方式与跨文件水位只读检测拍板（§4.3 要求）

开工前逐行核实的提交顺序（`runtime.rs` `handle_sandbox_action`）：preview →
`learning_store.append_learning_update`（写 `learning.fasti` 的 `U` 行）→ `commit_outcome_ledger`
（内部 `goal_store.replace_goal_snapshot`，原子替换 `goals.fasti`）→ `learning.apply_with_rate`
（纯内存，不落盘）→ 回写 sandbox（纯内存）。因此「候选 N 窗口」= 崩在第 2 步后；「水位差窗口」=
崩在第 3 步后。据此拍板：

1. **drill 用真实子进程 + SIGKILL，不注入假错误**。子进程 `m39_crash_drill_child` 由测试以 `--exact`
   调起，用 `FreezeLearningStore` / `FreezeGoalStore` 包装真实文件存储，在
   `append_learning_update` / `replace_goal_snapshot` **成功后**装填 `Arc<AtomicBool>` 并冻结后续写入，
   写 ready 文件后由父进程 `Child::kill()`（SIGKILL）。未走到崩溃点即 panic——测试不允许「假装崩过」。
2. **跨文件匹配用三元组，不用证据 ID**。学习 `U` 行 15 字段不含 `evidence` 与 `goal_id`（只有 `C`
   处置行含 `evidence`），按证据 ID 匹配不可行。可证明的因果链是：`LogicalClock::now_ns` 是
   `const fn` 只读字段、时钟只由 `advance_ns` 推进、`make_event` 不推进时间 → 同一次动作内学习行
   `time_ns` 与目标迁移 `time_ns` 必然相等；`commit_outcome_ledger` 用
   `outcome.action_kind.code()` 作为进度/完成迁移的 `reason_code`。故匹配键为
   `(time_ns, action_kind.code() as reason_code, Progressed|Completed)`。
3. **只校验 `success && expects_goal_transition` 的行**。`expects_goal_transition` 覆盖
   `AdvanceGoal` 的任意受支持目标种类 + `Observe`↔Exploration / `MitigateThreat`↔Safety /
   `Maintain`↔Maintenance。「成功 + 绑定目标 ⇒ 必有迁移」的全称规则会误报：`Observe` 作用于非
   Exploration 目标时成功但 `goal_progress_delta_bp == 0`（`sandbox.rs` 有断言），因此不校验。
   `progress_delta_bp = 0` 当 `success == false`（`motivation.rs` `revise_goal_from_outcome`），失败行同理不校验。
4. **判定规则**：排除已有 `Aborted` 处置记录的行；目标侧无迁移且历史未截断
   （`next_transition_id <= 1 + retained`）→ 判孤儿；行时间早于保留窗口最旧迁移 → 计
   `unverifiable_rows`；否则要求存在匹配的 `Progressed|Completed` 迁移，缺失即判孤儿。
5. **只检测不修复、纯函数、无 I/O**。`cross_file.rs` 的 `evaluate_cross_file_watermarks` 是纯函数；
   `Runtime::cross_file_watermark_report` 只读缓存快照 + journal 行 + 处置记录 + 目标快照，
   **不写状态、不发审计事件、不改统计**——故 ci-smoke trace hash 保持 `10618009838705198424`。
   `FileLearningStore::learning_journal_rows` 只读重读文件、只取到最后一个 `\n` 的完整行前缀、
   **不截断不改写**；trait 方法带默认实现（内存端口返回空 → 少查几行而非误报）。
6. **利弊**：利——不改文件格式、不新增写门、不新增旧二进制不兼容面、零额外写入；跨文件不一致从此
   「可被只读检出」而非静默漂移。弊——孤儿行**永久可见**，需显式重写快照或人工处置；journal 压缩后
   `U` 行消失 → `checked_rows` 减少，无法校验；目标迁移历史截断窗口外的行计为 `unverifiable_rows`。
7. **本轮明确未成立项（不得在后续文档中升格）**：
   - 撕裂尾行由子进程写半行后被 SIGKILL 构造，磁盘状态与真实撕裂一致，但**不是**中断真实 write
     系统调用所得；
   - `goals.fasti` 生产写入走原子替换，撕裂尾行只可能来自外部损坏；
   - 无跨文件事务；检测**只检测不修复**；内存端口不保留 journal 明细；
   - 路线图缺口第 4 项中的 **schema 版本号字段仍未做**，留后续工单。
8. **门禁数值（权威记录）**：workspace **696 passed / 0 failed / 0 ignored**（47 个 `test result: ok`
   块，较 M39.3 的 679 增 17 = 6 个 drill 集成测试 + 11 个 `cross_file` 模块单元测试）；
   fasti-core lib **407 passed**（396 + 11）；ci-smoke `passed=true`，trace hash `10618009838705198424`
   未漂移；`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`、`git diff --check`
   全 clean。本机无 `cargo-clippy` 组件，任何文档不得写「本地 clippy 通过」。

### 10.4 M39.5 口径冻结与静态边界测试拍板（§3.4、§4.4、§5 M39.5 要求）

开工前核实（均读源码，不是推测）：

1. 状态文件名字面量只出现在组合根 `crates/fasti-autonomy/src/lib.rs:301-303`（三个主状态文件）
   与 `:914-916`（`bench-*` 同族名）；核心库与维护进程不命名状态文件。
   `learning_store.rs:50` 与 `language_control.rs:5` 的 `.fasti` 提及是注释行。
2. 生产区写文件 API 只出现在 7 个文件：三个存储模块（`ports.rs`、`goal_store.rs`、
   `learning_store.rs`）、`fasti-autonomy/src/lib.rs`（只有 `create_dir_all` 与
   `remove_dir_all`，不写任何文件内容）、`fasti-bench/src/main.rs`（只在
   `std::env::temp_dir()` 写 `.txt` / `.tasks` 合成夹具）、`fasti-maintenance/src/supervisor.rs`
   与 `bin/fasti-maintenancectl.rs`（只写 PID、状态与日志文件）。
3. 六个 `impl … StorePort for` 全部落在三个存储模块内（`ports.rs:338/1739/1965`、
   `goal_store.rs:57/204`、`learning_store.rs:249/501`）。
4. `runtime.rs` 生产区没有任何写文件 API、也不命名状态文件；`sandbox.rs` 与 `somatic.rs` 同样为零。
5. `cross_file_watermark_report` 签名为 `(&mut self) -> Result<CrossFileWatermarkReport, PortError>`，
   实现只读缓存快照、journal 行、处置记录与目标快照，不写状态、不发审计事件、不改统计。

据此拍板：

1. **用静态扫描而不是行为测试锁边界**。M39.5 的目标是「口径冻结 + 可复核」，行为面已由 M39.4
   drill 与 m24 跨会话测试覆盖；静态测试能在不构造 Runtime、不写状态文件、不发事件的前提下复核
   「谁被允许命名状态文件、谁被允许写文件」，因此 ci-smoke trace hash 不变。弊：只覆盖
   「字面量命名 × 写文件 API」的交叉，**不覆盖运行时动态拼接的路径**（例如从配置读入的状态文件名）；
   该缺口在工单、注册表与运维手册三处显式写明，由部署侧单写者约束承担。
2. **扫描口径写死在测试文件头，并附自检测试**。口径：只扫 `crates/*/src/**/*.rs`；跳过整行注释、
   文件名以 `_tests.rs` 结尾的测试模块、`#[cfg(test)]` 区域（按花括号深度跟踪，含无花括号的单条
   item）。`scanner_separates_production_from_cfg_test_regions` 用三个已知锚点反向验证扫描器
   （`runtime.rs` 的 `m42c-runtime-growth-{}.fasti` 夹具、`ports.rs` 的
   `impl MemoryStorePort for FileMemoryStore` 与 `FaultingStore`、`ports.rs` 的
   `register_synthetic_prior_for_test` 不得进生产区）。弊：扫描器是启发式（字符串与花括号跟踪），
   将来若出现跨行块注释或字符字面量花括号需同步维护；自检测试让这类漂移立刻变红。
3. **白名单而不是黑名单**。写文件 API 的允许文件是 7 个具名文件（出处见上）；组合根进一步收紧为
   「只允许 `create_dir` 与 `fs::remove_dir`」。任何新文件出现写文件 API 都会红，必须先在工单给出处
   再放行。弊：新增合规写者（例如未来的运维 CLI）需要显式改白名单并说明边界，这是有意的摩擦。
4. **禁止名单覆盖 14 个具体第四状态文件名**（`identity.fasti`、`prepared.fasti`、`sandbox.fasti`、
   `somatic.fasti`、`body.fasti`、`growth.fasti`、`self.fasti`、`other.fasti`、`stable.fasti`、
   `narrative.fasti`、`provenance.fasti`、`journal.fasti`、`wal.fasti`、`shadow.fasti`），并额外断言
   「全仓具体 `.fasti` 文件名恰为冻结的 6 个（3 主 + 3 bench）」——测试夹具必须用 `format!` 占位符
   命名（含 `{`），因此不会掩盖真实文件名。
5. **文档三处口径 + 两条稳定条款**。总纲新增 §5.13 与 `SPEC-PERSIST-01`（沙箱/躯体不持久化、重启
   固定重建是设计选择）、`SPEC-PERSIST-02`（三文件单写者、无跨文件事务、不一致只读检测加显式处置），
   并登记进 §9 稳定条款索引；`docs/component-registry.md` 在 §3.2 SomaticState 与 §3.8 Maintenance
   各加一条「持久化口径（M39.5 冻结）」；`prototype/m2/docs/MAINTENANCE-OPERATIONS.md` 新增 §15
   （单写者边界、无跨文件事务与显式处置、沙箱不持久化、未成立项）。
6. **本轮不动总纲版本号与变更记录**。总纲当前 v0.50（M43 收口）；M39.7 的文档矩阵负责版本号、
   changelog、路线图 M39 收口状态与 closure record，本轮只加条款与索引行，避免跨子工单混改同一区块。
   `docs/MAINTENANCE-OPERATIONS.md` 原 `:235` 仍写 `FASTI-MEMORY-V3` 检查点头（与 Memory V4 不符），
   属 M39.7 文档矩阵范围，本轮不改。
7. **零生产代码改动**。本轮只新增一个测试文件与三处文档；`fasti-core` 依赖、端口总数、Payload、
   Goal/Learning DTO、文件格式与写门全部未动。
8. **本轮明确未成立项（不得在后续文档中升格）**：静态扫描不覆盖动态拼接路径；扫描器为启发式；
   `fasti-bench` 仍在 temp 目录写合成夹具（不命名状态文件，属白名单内的有意例外）；三个文件仍无
   schema 版本号字段；无跨文件事务；跨文件检测只检测不修复；压缩失败告警仍未接入 autonomy 报告。
9. **门禁数值（权威记录）**：workspace **704 passed / 0 failed / 0 ignored**（48 个 `test result: ok`
   块，较 M39.4 的 696 增 8 = 新增 `m39_boundary_tests` 8 项）；fasti-core lib **407 passed**（零
   生产改动，与 M39.4 一致）；ci-smoke `passed=true`，trace hash `10618009838705198424` 未漂移；
   `cargo fmt --all -- --check`、`cargo check --workspace --all-targets`、`git diff --check` 全 clean。
   本机无 `cargo-clippy` 组件，任何文档不得写「本地 clippy 通过」。

### 10.5 M39.6 资源上界复核与压缩健康接入拍板（§5 M39.6、§6.3 要求）

开工前核实（均读源码，不是推测）：

1. `AutonomyDriver::finish` 的 `passed` 已对队列、输出、审计环、目标、记忆、学习条目设容量上界，
   但 `max_rss_kb` 与 `max_state_bytes` **只采样上报、无任何上界**。
2. `scripts/soak.sh` 的 python 段只断言 `passed` 与 realtime/deterministic 语义字段一致，
   **未显式复核任何资源上界**；RSS 与状态字节仅写进 manifest 的 `realtime_summary`。
3. M39.3 的 `LearningCompactionHealth` **完全未进 autonomy 报告**；§10.2 第 6 条已把
   「压缩失败告警接入 autonomy 报告」留给 M39.6/M39.7。
4. `FileLearningStore::attempt_compaction` 在每次追加后、`journal_lines >= COMPACT_JOURNAL_LINES`
   （1 024）时压缩并清零，因此采样点 journal 水位正常应 ≤ 1 024，超过即压缩失败。
5. `Runtime::learning_compaction_health(&self)` 只读；`fasti-autonomy` 仅依赖 `fasti-core`，
   接入不需要新依赖、新端口或新写门。

据此拍板：

1. **上界由报告自描述（`bound_*` 字段），脚本只做显式复核**。利：避免 Rust 常量与 shell 脚本
   双份数值漂移，归档 manifest 直接引用同一组数。弊：报告 JSON 增加 12 个字段。
2. **上界取值**：`MAX_RSS_KB = 64 MiB`（实测 4 820 KiB，≈13.6×）、`MAX_STATE_BYTES = 4 MiB`
   （实测 250 460 B，≈16.7×）；学习 journal 上界取 `COMPACT_JOURNAL_LINES = 1 024` 而非硬上界
   4 096——采样水位超过 1 024 就等于压缩失败，属必须暴露的故障。利：把「无界增长」变成可判定的红。
   弊：余量是拍板值不是推导值，容量配置调整后需同步复核。
3. **上界进 `passed`**，不只写进 soak 脚本：任何 autonomy 运行（含 ci-smoke 与全部 autonomy 测试）
   受同一组上界约束。弊：`passed` 变严格；实测 705 项测试与 ci-smoke 全绿。
4. **压缩健康进报告**：`max_learning_journal_lines`（跨重启取最大）、`max_compaction_failures`
   （各会话最大值，不跨重启）、`learning_at_hard_bound`（任一会话达界），并进 soak 的语义一致性比对。
5. **零生产语义改动**：只调只读方法，不写状态、不发审计事件、不改提交顺序。实证：ci-smoke
   trace hash 仍为 `10618009838705198424`；1800 秒口径 trace hash 仍为 `2679075127728463834`
   （与 M38.6 soak 同口径），改动前后一致。
6. **本轮明确未成立项（不得在后续文档中升格）**：1800 秒口径 soak 未触发压缩路径（journal 峰值
   866 < 1 024），压缩成功/失败/硬上界路径仍只由 M39.3 单测与 `m39_compaction_tests` 覆盖；
   上界余量为拍板值；`max_compaction_failures` 不跨重启；1800 秒是单次采样而非长稳结论；
   压缩失败仍无外部告警通道；三个状态文件仍无 schema 版本号字段。
7. **门禁数值（权威记录）**：workspace **705 passed / 0 failed / 0 ignored**（48 个
   `test result: ok` 块，较 M39.5 的 704 增 1 = 新增
   `resource_bounds_are_self_describing_and_respected`）；ci-smoke `passed=true`，trace hash
   `10618009838705198424` 未漂移；`cargo fmt --all -- --check`、
   `cargo check --workspace --all-targets`、`git diff --check` 全 clean。远端 CI run
   `47473525302`（headSha `abbb534`）conclusion=success。本机无 `cargo-clippy` 组件，
   任何文档不得写「本地 clippy 通过」。
8. **证据位置**：`prototype/m2/benchmarks/2026-12-05-m39.6-soak-bounds.md`（上界表、实测、
   未成立项）、`benchmarks/2026-12-05-m39.6-soak-18000-ticks.json`（全量报告）、
   `benchmarks/2026-12-05-m39.6-short-soak-manifest.json`（120 秒 manifest，含
   `resource_bounds` / `compaction_health` / 逐文件 SHA-256）。
   远端 Release Gate run `47473655974`（headSha `abbb534`）conclusion=success，artifact
   `fasti-soak-abbb5341483d7027f962ab03d3b5c9034bfd350a`（110 323 字节），manifest SHA-256
   `a7fdb535f48b4faca775173e45cc72a6ffcaa6d8dd91e299680b835b52e10d3a`；远端 realtime 与
   deterministic 的三个状态文件 SHA-256 一致，且与本地 Linux 运行逐字节相同。

### 10.6 M39.7 文档矩阵与收口拍板（§5 M39.7、§6 验收要求）

开工前核实（均读文件或源码，不是推测）：

1. 总纲版本号 v0.50、§9 索引标题与 §10 变更记录最后一行均为 M43；M39.5 按 §10.4 第 6 条只加条款、
   不动版本号与变更记录。
2. `docs/component-registry.md` §3.8 末行仍写「下一里程碑：M39 持久化/崩溃/资源门槛加固」；
   注册表已有 §3.10（M38 跨切面）与 §3.11–§3.15（跨切面契约段）可作同构参照。
3. `prototype/m2/docs/MAINTENANCE-OPERATIONS.md` 有四处过期表述：§13.3「prepared/abort 记录留待后续
   里程碑」、§13.4「压缩失败被吞掉且当前没有 compaction failure 计数……需由外部运维监控日志大小」、
   §13.5「当前检查点头为 `FASTI-MEMORY-V3,<last_task_id>`」、§15.2 末句「压缩失败告警尚未接入 autonomy
   报告」；§14.2 的报告字段与 `passed` 条件未含 M39.6 上界。
4. 路线图 M39 段无收口状态、M38 标题未标「已完成」；顶部入库补注止于 M41（v0.46）；依赖树只标了 M43。
5. `prototype/m2/README.md` 文件树未列 `cross_file.rs`，`learning_store.rs`、`fasti-autonomy/src/lib.rs`、
   tests 与 docs 四行未含 M39。
6. 写文档前逐条读源码：`ports.rs` 头部解析与写出均为
   `FASTI-MEMORY-V4,{last_task_id},{schema_version},{next_provenance_seq}`（schema 必须等于
   `STABLE_PROVENANCE_SCHEMA_VERSION`、next_seq 非 0，否则 `Corrupted`），正文按前缀分派
   `P,`/`M,`/R/G/S/IV/IE/IC/IN/IT；`learning_store.rs` 常量 `COMPACT_JOURNAL_LINES = 1_024`、
   `MAX_LEARNING_JOURNAL_LINES = 4 * COMPACT_JOURNAL_LINES`、`MAX_LEARNING_DISPOSITIONS = 64`，
   `LearningCompactionHealth` 五字段，`C,` 行 16 字段（含前缀）；
   `fasti-autonomy/src/lib.rs` 的 `MAX_RSS_KB = 64 * 1_024`、`MAX_STATE_BYTES = 4 * 1_024 * 1_024`、
   9 个 `bound_*` 与 3 个采样字段。

据此拍板：

1. **总纲版本号 v0.50 → v0.51**：M39 在 M43 之后执行，版本号按执行顺序递增；§9 索引标题同步、§10
   变更记录新增 v0.51 行、新增「M39 实现状态（v0.51，工程约束）」段、§7 门槛段补一句 M39 对门槛 6
   可审计性的贡献与不推进门槛 8。利：版本号与执行顺序一致，避免「M39 却记在 v0.50」的错位。弊：版本号
   不再与里程碑编号同序，读者需看变更记录。
2. **注册表新增 §3.16「M39 持久化、崩溃恢复与资源边界加固（跨切面工程契约，不计入脑角色端口计数）」**，
   并把 §3.8 的「下一里程碑」改为「M39 已完成（见 §3.16）；下一步 M44/M45」。利：与 §3.10、§3.11–§3.15
   同构，跨切面能力不污染脑角色计数。弊：注册表段落继续变长。
3. **运维手册按源码改正四处过期表述并新增 §16**：§13.3 候选处置已落地、§13.4 压缩健康与硬上界、
   §13.5 Memory 当前 V4 头与行分派、§15.2 末句改为「已接入 autonomy 报告」；§14.2 增加 M39.6 字段与
   `passed` 条件；新增 §16「M39.6 资源上界与压缩健康运维口径」。利：消除「M39.5/M39.6 之后文档仍写
   旧事实」的漂移。弊：改动历史小节标题（§13.5），旧引用需按新标题定位——已 grep 核实本仓无其他文件
   引用该标题。
4. **路线图补 M39 收口状态并顺带标 M38 已完成**：M39 段补工单、收口状态、验收对照与后续边界并标
   「已完成，2026-12-05」；顶部新增 v0.51 入库补注；依赖树 M39 标「已收口」；M38 标题补「已完成，
   2026-12-04」（M38.1–M38.7 完成证据已在同文件与 v0.44 补注中）。利：路线图状态与实际一致。弊：M38
   仍无独立 closure 文件，本轮不追溯补写（不伪造收口记录）。
5. **README 新增 M39 冻结段并同步文件树**：三段式（【实读】/【工程约束】/【脑事实禁区】），文件树补
   `cross_file.rs` 并更新 `learning_store.rs`、`fasti-autonomy/src/lib.rs`、tests、docs 四行。
   利：README 与代码树一致。弊：README 继续增长（本轮 +25 行）。
6. **零生产代码改动**：本轮只改 5 个文档文件并新增 1 个收口记录；测试数量、trace hash 与状态文件字节
   均不变。
7. **本轮明确未成立项（不得在后续文档中升格）**：跨文件检测只检测不修复；三个状态文件仍无 schema
   版本号字段；压缩失败计数不跨重启且仍无外部告警通道；1800 秒 soak 未触发压缩路径；资源上界余量为
   拍板值；M38 仍无 closure 文件；本机无 `cargo-clippy`，任何文档不得写「本地 clippy 通过」。
8. **门禁数值（权威记录）**：workspace **705 passed / 0 failed / 0 ignored**（48 个 `test result: ok`
   块，与 M39.6 一致）；fasti-core lib **407 passed**；`cargo fmt --all -- --check` clean；
   `cargo check --workspace --all-targets` clean、0 warning；ci-smoke `passed=true`、trace hash
   `10618009838705198424` 未漂移；`git diff --check` clean。
9. **证据位置**：收口记录 `prototype/m2/docs/M39-CLOSURE-2026-12-05.md`（含 §6 九条验收逐条对照、
   测试基线演进与测试资产分布）；M39.6 上界证据 `benchmarks/2026-12-05-m39.6-soak-bounds.md`；
   远端 artifact manifest SHA-256 `a7fdb535f48b4faca775173e45cc72a6ffcaa6d8dd91e299680b835b52e10d3a`
   （run `47473655974`）。
