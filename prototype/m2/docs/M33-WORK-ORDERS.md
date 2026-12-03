# M33 工单：资源恢复与自持边界

- 冻结时间：2026-12-04
- 开工基线：`c348141c68e4cf9c7cd74f91a955ce578f52a3f9`
- 主线位置：M32「目标—动作—学习语义对齐」完成后，进入阶段 B 的资源恢复与自持边界收口
- 主要落点：`sandbox.rs`、`somatic.rs`、`decision.rs`、`runtime.rs`、`fasti-autonomy` 验收驱动、运维与阶段文档

## 1. 现状重读结论（已核实）

### 1.1 Sandbox Resource 只会被消耗，没有内生恢复

【实读】`DeterministicSandbox` 是纯内存、无 I/O、无随机数的四区确定性沙箱：

- `Resource` 初始默认水位为 10,000 bp，组合根/自主驱动可通过 `with_levels(...)` 指定初始值；
- `AdvanceGoal` 在 Resource 水位不少于 1,000 bp 时消耗 1,000 bp、产出 2,500 bp 目标进度；资源不足时动作失败、给出负奖励且不消耗资源；
- `inject_event(SandboxEventKind::Resource, amount_bp, now_ns)` 能从外部向 Resource 区饱和注入；
- 当前没有 Rest/Practice 等新动作，也没有沙箱内部 Resource 恢复方法；
- `next_outcome_id`、`last_action_id` 只随四个世界动作推进，外部注入不会产生沙箱动作 outcome。

【已核实边界】运维手册和 M24/M25 文档均明确写明：Resource 长时间运行依赖外部 `inject_sandbox_event(Resource, ...))`，否则会耗尽并持续产生资源不足失败。

### 1.2 躯体能量只有外部慢路径恢复，睡眠还不恢复能量

【实读】`SomaticState` 默认能量为 100.0：

- 四个世界动作通过 `Runtime::commit_sandbox_outcome` 调用 `consume_energy(...)` 扣减 3%–10% 能量；
- `SomaticState::restore_energy(amount)` 已做有限值、非负数和 100.0 饱和校验；
- `Runtime::restore_energy(amount)` 是公开慢路径，写 `KIND_SOMATIC_CHANGED` 审计，注释明确“不由 L0/L1 调用”；
- `regulate_sleep_with_rate(...)` 当前只恢复疲劳、清空睡眠压力，并让 HPT 回归 home，不恢复 energy；
- Attention 触发 Sleep 时会调用 `regulate_sleep_if_needed()`；Decision 产出 `DecisionDisposition::Sleep` 时当前只累加 `decisions_slept`，没有调用躯体调节。

### 1.3 自主 soak 仍靠环境脚本每 5 秒补燃料

【实读】`fasti-autonomy` 的 `script_environment(now_ns)` 当前每 5 秒执行两件事：

1. `inject_sandbox_event(SandboxEventKind::Resource, 5_000)`；
2. `restore_energy(40.0)`。

同一脚本还会注入新证据、威胁和维护债；这些是环境输入，不等于燃料回补。现有 `external_energy_recovery_keeps_loop_active` 测试通过的前提就是外部定期补 Resource 和躯体能量。

### 1.4 重启策略已经有明确事实，但文档需随 M33 改写

【实读】Memory/Goal/Learning 有文件存储和 restore API；`DeterministicSandbox` 与 `SomaticState` 不进入文件快照：

- 沙箱是纯内存状态，`Session::new(...)` 重启后固定重建为 `DeterministicSandbox::with_levels(8_000, 0, 1_500, 500)`；
- 躯体热状态也随 Runtime 重建回到默认 energy=100、fatigue=0、sleep_pressure=0；
- Goal/Learning/Memory 可跨会话恢复，逻辑时钟会推进到重启前水位；
- 因此当前不能宣称沙箱或躯体具备断电级持久化。

M33 不扩大持久化承诺，只把“运行中自持”和“重启后重建”两个边界说清楚。

## 2. 冻结路线：用既有 Sleep 控制动作做有界内部恢复，不新增动作编号

【大白话】不新加“吃饭/充电/休息”动作编号。现在已经有 Sleep 这个控制动作，问题是它只会清疲劳、不会补能量。M33 把 Sleep 接成一个有代价的内部调节窗口：睡着时不干活、不推进目标、不产生沙箱学习样本，但能有界恢复一部分躯体能量和沙箱 Resource。外部环境仍然可以提供资源，不过默认 soak 不再靠脚本定时喂燃料来证明闭环活着。

### 2.1 冻结常量

- `SOMATIC_SLEEP_ENERGY_RECOVERY: f32 = 25.0`
  - 每次内部睡眠调节最多恢复 25 个百分点能量，受 100.0 上界饱和约束。
- `SANDBOX_SLEEP_RESOURCE_RECOVERY_BP: u16 = 1_500`
  - 每次内部睡眠调节最多向 Resource 区补 1,500 bp，受 10,000 bp 上界饱和约束。
- Decision 中 Sleep 的调节价值只在 `energy_bp < 3_000`、疲劳阻断或睡眠压力阻断时给 1,500 bp maintenance value；正常工作时 Sleep 仍为 0 价值，不应抢占有效世界动作。

### 2.2 躯体调节

在 `SomaticState` 内把睡眠调节扩展为同一个确定性函数输出：

- 疲劳按现有 HPT rate 有界恢复；
- 睡眠压力清零的现有语义不变；
- energy 按固定 25.0 恢复并饱和；
- 非法 rate、NaN、负数等输入继续报错；
- 不新增体温、食欲、梦境、主观困意等字段。

### 2.3 Sandbox 内部恢复

在 `DeterministicSandbox` 新增独立的内部睡眠恢复方法，与外部 `inject_event` 分开：

- 只作用于 Resource 区；
- 固定补 1,500 bp，饱和到 10,000 bp；
- 返回确定性 evidence token；
- 不改变 `next_outcome_id`；
- 不改变 `last_action_id`；
- 不产生 `SandboxOutcome`；
- 不写 LearningLedger，不产生 ActionKind，也不进入 ActionGate/WorldBoundary 的世界动作队列。

Runtime 侧以候选沙箱 + GoalLedger 快照原子提交的方式镜像 Resource 水位，复用现有 `replace_goal_snapshot` 失败回滚纪律。提交失败时：真实沙箱和热账本不落地、记录 fault、睡眠的躯体恢复仍可完成、下一次睡眠可重试。

### 2.4 Decision 与 Attention 的 Sleep 收口

- Attention 因睡眠压力或连续无进展触发 Sleep 时，走统一内部恢复函数。
- Decision 选择 `ActionKind::Sleep` 时也调用同一个内部恢复函数，修复当前“决定睡眠但不调节躯体”的断链。
- Sleep 仍是控制/终止类动作，不进入沙箱 `execute`，不产生世界学习样本。
- Wait 不恢复能量或 Resource，避免“等待”冒充“睡眠调节”。
- M29 反射路径不改：高威胁反射仍受 ActionGate、沙箱二次门和 WorldBoundary 约束，睡眠窗口可以搁置注意候选但不删除安全反射。

### 2.5 自主验收驱动调整

- 默认 `fasti-autonomy` 环境脚本删除每 5 秒的 Resource 注入和 `restore_energy(40.0)`。
- 保留新证据、威胁、维护债等环境事件，因为它们负责提供世界变化，不是燃料兜底。
- 外部 `Runtime::restore_energy` 和 `Runtime::inject_sandbox_event(Resource, ...)` API 保留给真实环境适配器/运维慢路径，不从公开 API 移除。
- 现有 600 tick 自主测试改由内部 Sleep 恢复保证动作持续发生，并断言存在 Attention Sleep 审计/统计。

## 3. 成本、失败降级与工程边界

### 3.1 恢复不是无代价开挂

- Sleep 占用一个控制周期，在 100 ms 逻辑睡眠窗口内不发布世界动作；
- 不推进目标、不产生学习 bucket、不获得沙箱奖励；
- 恢复量固定且有上界，不能无限补满；
- 只有能量不足、疲劳/睡眠压力阻断或无进展停滞时才具备决策价值；
- 正常有有效动作时，Sleep 的价值为 0，不应抢占 Observe/Advance/Mitigate/Maintain。

### 3.2 失败可降级

- GoalStore 快照提交失败：内部 Resource 恢复不落地，保留原沙箱和驱动水位，记录 goal store fault，不 panic，不阻塞下一轮；
- 躯体恢复非法输入：沿用 `SomaticError`，不写非法状态；
- 沙箱未配置：只做躯体睡眠调节，不伪造 Resource 区事件；
- 存储故障下允许本周期降级为 Wait/后续重试，不允许重复写学习样本。

### 3.3 明确不做

- 不新增 ActionKind，不改 `ACTION_SLOTS=8`、LearningKey 位宽、journal DTO 或磁盘格式；
- 不把 Sleep 接入沙箱 `execute`，不制造世界动作 outcome；
- 不实现食物、代谢系统、消化系统、真实昼夜节律、电池硬件或电源管理；
- 不把 Resource/energy 说成功利快感、欲望满足或主观感受；
- 不把沙箱和躯体热状态持久化到文件，不承诺断电后 Resource/energy 可恢复；
- 不删除外部环境资源 API；外部资源输入仍是真实世界边界的一部分，只是默认 soak 不再靠定时补燃料通过验收。

## 4. 拆分工单

### M33.1 资源能量恢复现状重读与工单设计

- 核对沙箱、躯体、Decision/Attention Sleep、autonomy 脚本和重启策略；
- 冻结本工单；
- 验收：本文件入库，路线和常量冻结，未改生产代码。

### M33.2 资源恢复与自持机制接线

- `somatic.rs`：睡眠调节增加有界 energy 恢复；
- `sandbox.rs`：增加内部睡眠 Resource 恢复方法和 evidence；
- `decision.rs`：低能量/躯体阻断时让 Sleep 具备可仲裁的调节价值；
- `runtime.rs`：Attention/Decision Sleep 统一走内部恢复，原子镜像 Resource，补齐审计和故障降级；
- `fasti-autonomy`：移除默认周期性燃料回补。

### M33.3 契约集成与长稳重放测试

至少覆盖：

1. 睡眠恢复能量有界、饱和、确定性，疲劳/睡眠压力旧语义不回退；
2. 沙箱内部 Resource 恢复不推进 outcome id/last action，不产生学习样本；
3. 低能量 + 低 Resource 时无需外部 `restore_energy`/Resource 注入，Sleep 后能重新执行世界动作；
4. Decision Sleep 与 Attention Sleep 走同一恢复纪律；
5. GoalStore 失败时 Resource 恢复回滚、fault 可审计、下一周期可重试；
6. 无沙箱 Runtime 的睡眠只恢复躯体、不伪造沙箱事件；
7. 600 tick autonomy soak 在无外部燃料回补下仍保持动作和学习更新非零、0 丢失、0 存储故障；
8. 双 Runtime 相同脚本的 snapshot/audit/trace 重放一致。

### M33.4 文档回写、验证与 Git 收口

- 回写 M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单；
- 跑完整验证：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 推送远端并确认 GitHub Actions success；
- 沉淀 M33 handoff，明确最终 HEAD、CI、测试数、证据路径和 M34 开工指针。

## 5. 验收断言对照

1. **长时间 soak 不因能量/资源耗尽停滞**：默认 autonomy 脚本移除周期性燃料回补，内部 Sleep 有界恢复能量和 Resource，600 tick 确定性测试保持动作/学习非零。
2. **恢复动作有成本、边界和审计；失败可降级**：Sleep 牺牲一个控制周期、不产生世界学习；恢复量固定饱和；躯体和沙箱分别写审计；存储失败回滚并记录 fault。
3. **沙箱是否持久化、何时恢复初始水位有明确策略文档**：沙箱/躯体保持纯内存，不新增文件 DTO；重启由组合根固定重建，Memory/Goal/Learning 仍按既有文件存储恢复。

## 6. 收口记录

### 6.1 已完成实现与本地验证

- 工单冻结提交：`4b7e41d`（`M33: freeze resource recovery work order`），远端 GitHub Actions run `47163768293` success。
- 代码提交：`45426971c7e71fdd90b6d370479e1e23b1728338`（`M33: add bounded sleep resource recovery`）。
- 代码 CI：GitHub Actions run `47167043385` success。
- 本地验证：`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 全部通过。
- 测试结果：327 passed / 0 failed / 0 ignored，拆分为 176 fasti-core unit、126 fasti-core integration、6 fasti-autonomy、19 fasti-maintenance、0 doc-tests。
- 相较 M32 净增 8 项测试：3 项单元测试、5 项 M33 集成测试；autonomy 原外部燃料测试已改为无外部燃料注入的内部 Sleep 长稳测试。

### 6.2 验收断言结论

1. 600 tick autonomy soak 在无周期性 Resource/energy 外部注入下通过，且 `attention_sleeps > 0`，动作与学习持续发生。
2. Sleep 恢复固定有界、分别写躯体/沙箱审计；内部 Resource 恢复不产生 `SandboxOutcome`、不推进 action id、不写 LearningLedger；GoalStore 失败时 candidate 回滚、fault 可审计并可由后续 Sleep 重试。
3. Sandbox/Somatic 继续保持纯内存热状态，不新增文件 DTO；重启后固定重建。外部 Resource/energy API 保留给真实环境适配器和运维慢路径。

### 6.3 文档与最终 CI

- 文档回写提交：`207d072fa2307190b8348d97902d58e8cfb31d8d`（`M33: document resource recovery closure`）。
- 文档 CI：GitHub Actions run `47168256569` success。
- 最终 HEAD 与最终 CI 复核记录由随后的 CI 记录提交补齐。
