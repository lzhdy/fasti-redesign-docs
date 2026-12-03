# M28 工单：MotivationPort 依据审计与目标提议下沉

- 日期：2026-12-03
- 前置基线：`85feddc5939d2b0e045503017294f9bb00b5fc5e`
- 对应正本：`docs/architecture-design-spec.md:119`、`:169`、`:305-310`
- 主目标：把 autonomy harness 中的目标提议规则下沉到 `fasti-core` 的动机端口/规划器，让每个目标提议和行动结果修订都有明确来源、依据字段和审计因果链。

## 0. 主线校准

【实读】项目最终目标是创造一个“人”，M28 服务的是主动性和持久目标门槛，而不是让脚本、定时器或外部消息直接操纵目标。阶段完成后，系统应能解释“为什么此刻产生这个目标、依据是哪组内部状态/外部转译后的驱动、行动反馈又怎样修订目标”。

本里程碑不接大模型、自然语言、关系历史、自我模型或真实外部适配器；记忆证据和关系证据只保留后续接口位，不在 M28 假实现。

## 1. M28.1 现状重读结论

### 已有基础

1. `motivation.rs:1-41` 只有有界压力和自我打断阈值，没有目标提议、依据快照或压力释放端口。
2. `goal.rs:31-37` 的 `GoalOrigin` 包含 `InternalDrive`、`WorldEvent`、`ActionOutcome`、`Maintenance`，没有 User 变体；但 `ActionOutcome` 尚未由真实行动反馈触发新目标。
3. `goal.rs:149-161` 的 `GoalDraft` 已有 `reason_code` 与 `evidence` 字段，`goal.rs:245-298` 每次提议都会生成 `GoalTransition`，具备审计承载位。
4. `port_contracts.rs:283-296` 的 `MotivationPort` 只有 `pressure` 和 `propose_interrupt`，M26 明确把目标依据快照与 `update_goal` 留到 M28。
5. `fasti-autonomy/src/lib.rs:465-535` 在验收 harness 内直接读取沙箱四区并拼装 `GoalDraft`；其中资源不足和兜底轮转都标为 `InternalDrive`，兜底目标没有真实内部驱动依据。
6. `runtime.rs:2005-2082` 已在行动反馈后原子更新驱动、目标进度和完成状态，但修订规则没有经过 MotivationPort，也不会产生 `GoalOrigin::ActionOutcome` 后续目标。

### 要纠正的偏差

1. 兜底轮转探索不得标记为 `InternalDrive`。
2. `InternalDrive` 目标必须引用具体驱动水位和非零依据。
3. 定时器只允许周期性调用检查入口，不能自己制造目标；目标只能由动机规划器依据状态生成。
4. `ActionOutcome` 必须由真实沙箱行动反馈触发，不能继续作为空挂枚举。
5. 世界事件可以经世界边界和内部评价影响驱动，但不能绕过动机端口直接写目标。

## 2. M28.2 契约与实体设计

### 2.1 来源枚举

在 `GoalOrigin` 追加：

- `IdleExploration = 4`：无明确驱动压力时的非内生空闲探索/验收脚本兜底来源。

保留既有编码：`InternalDrive=0`、`WorldEvent=1`、`ActionOutcome=2`、`Maintenance=3`，避免破坏既有目标文件编码。

### 2.2 动机依据

新增确定性数值结构，不使用自然语言：

- `MotivationTrigger`：`DrivePressure`、`WorldSignal`、`ActionOutcome`、`MaintenanceDebt`、`IdleExploration`。
- `MotivationEvidenceSnapshot`：记录 Resource、Threat、Uncertainty、Maintenance 四区水位、触发类型和原因码。
- `MotivationProposal`：包含 `GoalDraft` 与依据快照。
- 四区水位通过 4 个 16-bit 字段编码到 `GoalDraft.evidence: u64`；行动反馈后续目标直接引用非零 `SandboxOutcome.evidence`，并可经审计父事件回链行动上下文。

原因码固定为端口常量，禁止调用方临时传入无语义数字。

### 2.3 目标提议规则

新增纯确定性 `MotivationPlanner`，阈值沿用 M25 已验收的 3,000 bp，避免行为无谓漂移：

1. Threat ≥ 3,000：Safety，来源 `WorldEvent`，优先级 9,000。
2. Maintenance ≥ 3,000：Maintenance，来源 `Maintenance`，优先级 8,000。
3. Uncertainty ≥ 3,000：Exploration，来源 `WorldEvent`，优先级 7,000。
4. Resource < 3,000：Resource，来源 `InternalDrive`，优先级 8,500。
5. 以上均不满足：按既有轮转产生 Exploration/Capability/Resource，但来源改为 `IdleExploration`，优先级 6,000，不得计入内部驱动目标。

`GoalLedger::propose` 增加校验：`InternalDrive` 提议的 evidence 不得为 0；否则返回显式 `GoalError::InvalidEvidence`，且热状态不变。

### 2.4 MotivationPort 扩展

`MotivationPort` 在现有 `pressure`、`propose_interrupt` 外补齐：

- `release_pressure(amount) -> Result<f32, PortError>`：有界释放压力，非法负数/非有限值返回 `InvalidInput`。
- `plan_goal(request) -> Option<MotivationProposal>`：纯规划，不访问存储、网络或 Runtime。
- `revise_goal_from_outcome(request) -> MotivationRevision`：把真实行动反馈转成目标进度、完成或后续目标请求。

Runtime 增加公开组合根方法，供 autonomy harness 调用；harness 不再自行拼 `GoalDraft`。

## 3. M28.3 ActionOutcome 目标修订链路

### 3.1 既有目标修订

行动成功且 `goal_progress_delta_bp > 0` 时，MotivationPort 产出进度修订；达到 target 时产出完成修订。Runtime 仍在同一个 `GoalLedger` 副本和同一个 `replace_goal_snapshot` 事务中提交，保留 M24 的原子性和失败回滚纪律。

### 3.2 ActionOutcome 后续目标

当 `AdvanceGoal` 因资源不足返回 `success=false`，且当前没有未终止 Resource 目标时：

1. MotivationPort 生成 Resource 后续目标；
2. `origin = GoalOrigin::ActionOutcome`；
3. `parent_goal_id = Some(原目标 id)`；
4. evidence 引用该次 `SandboxOutcome.evidence`；
5. 在同一账本副本内依次提交 Proposed、Activated 过渡；
6. 若容量不足或目标状态不允许，则返回显式错误并保持现有存储失败处理，不静默吞掉。

该规则只接通现有沙箱已经存在的失败反馈，不新增真实 I/O，也不保证 M32 的探索/能力专属动作语义。

## 4. 测试口径

### fasti-core 单元测试

1. 动机压力释放有界，非法输入返回错误。
2. 四类驱动阈值和空闲轮转的提议来源、目标类型、优先级、原因码、依据快照正确。
3. `InternalDrive + evidence=0` 被拒绝。
4. 四区依据编码/解码保持确定性和边界值。
5. 资源不足失败行动生成 `ActionOutcome` Resource 后续目标；成功行动不伪造后续目标。
6. 已有未终止 Resource 目标时不重复提议。

### 集成/契约测试

1. Runtime 动机提议入口生成 GoalTransition 和审计事件；定时器测试只调用入口，不直接构造目标。
2. autonomy harness 改为调用 MotivationPort/Runtime 规划入口，不再保留本地目标规则。
3. 契约端口状态从 Partial 升级为 Implemented 或仍按证据严格标记；不得把记忆/关系证据夸大为已实现。
4. M21–M27 既有持久化、恢复、二次门控、WorldBoundary 和过载测试不回退。
5. 全量 `cargo fmt --all -- --check`、Rust 1.75 与稳定工具链 `cargo test --workspace` 通过。

### 回归与 soak

1. 先跑 workspace 全量测试。
2. 再跑 fasti-autonomy 既有 soak/短验收；trace hash 因来源枚举和修订链路变化允许改变，但相同脚本重复运行必须一致。
3. 核对报告中不存在来源为 `InternalDrive` 的零依据目标，且能看到至少一个真实 `ActionOutcome` 来源目标；若脚本未触发，补专门集成测试，不改 soak 脚本人为制造。

## 5. 文档与收口

1. 更新 `docs/architecture-design-spec.md` 到 v0.32，记录 M28 边界和未实现项。
2. 更新 `docs/component-registry.md` 的 Motivation/端口计数和 `file:line` 证据。
3. 更新根 README、M2 README、M27 下一里程碑入口和本工单状态。
4. 新增/更新测试输出与交接件，明确【实读】证据行号、结论和下一步。
5. Git 提交按代码、测试、文档分开或按实际工位提交；推送后以远端 Rust 1.75 CI 为准。

## 6. 明确不做

1. 不接自然语言、大模型、网络、HTTP、IPC、硬件、认证或加密。
2. 不实现他者心智、关系历史、声誉、自我模型或社会镜像。
3. 不把记忆证据、关系证据或持久价值账本伪装成已完成；当前只消费 DriveState/沙箱水位/行动反馈。
4. 不新增 M32 的探索/能力专属动作和学习桶。
5. 不改变 ActionGate 双重门控、WorldBoundary 协议或文件存储单写者边界。

## 7. 收口记录（2026-12-03）

### 7.1 代码落地

- `crates/fasti-core/src/goal.rs`
  - `GoalOrigin` 追加 `IdleExploration = 4`，保留既有 0–3 编码。
  - 新增 `GoalError::InvalidEvidence`，`GoalLedger::propose` 拒绝 `InternalDrive + evidence=0`。
- `crates/fasti-core/src/motivation.rs`
  - 新增 `MotivationTrigger`、`MotivationEvidenceSnapshot`、`MotivationGoalRequest`、`MotivationProposal`、`MotivationOutcomeRequest`、`MotivationGoalRevision` 和纯确定性 `MotivationPlanner`。
  - 新增四区 u64 编码/解码、压力释放、阈值规划、成功进度修订和资源失败后续目标规则。
- `crates/fasti-core/src/port_contracts.rs`
  - MotivationPort 补齐 `release_pressure`、`plan_goal`、`revise_goal_from_outcome`，当前确定性契约状态升为 Implemented。
- `crates/fasti-core/src/runtime.rs`
  - 新增 `propose_motivation_goal` 组合根和压力释放审计事件。
  - ActionOutcome 修订接入 `commit_outcome_ledger`，后续目标 Proposed/Activated 与驱动/进度更新在同一个 GoalLedger 副本和 `replace_goal_snapshot` 事务内提交。
- `crates/fasti-autonomy/src/lib.rs`
  - 删除 harness 本地目标规则，改为提交 `MotivationGoalRequest`。
  - 报告新增 `idle_exploration_goals`、`internal_drive_goals` 来源统计。
- `crates/fasti-core/tests/m28_motivation_tests.rs`
  - 新增 5 项集成测试，覆盖动机依据、非内生空闲来源、真实 ActionOutcome 后续目标/去重、容量错误审计和文件存储 code=4 恢复。

### 7.2 本地验证

```bash
cargo fmt --all -- --check
cargo test --workspace -- --nocapture
rustup run 1.75 cargo fmt --all -- --check
rustup run 1.75 cargo test --workspace -- --nocapture
```

结果：当前稳定工具链与 Rust 1.75 均通过；workspace 共 **267 项测试通过，0 失败、0 跳过**。

拆解：

- fasti-core unit：145 项。
- fasti-core integration：97 项，其中 M28 新增集成测试 5 项。
- fasti-autonomy：6 项。
- fasti-maintenance：19 项。

### 7.3 边界复核

1. 定时器仍只调用 Runtime/Motivation 组合根，不直接构造目标。
2. `IdleExploration` 不计入 `InternalDrive`；内部驱动提议必须有非零四区依据。
3. ActionOutcome 后续目标只来自真实沙箱 `AdvanceGoal` 失败反馈，成功行动不伪造后续目标。
4. 已有未终止 Resource 目标时不重复提议；容量错误沿 `GoalLedger::propose` 的既有 `GoalError::Capacity` 返回，并由 Runtime 记录 `KIND_AUDIT_FAULT`，沙箱结果不提交、后续目标不落地，不静默吞掉。
5. 未接自然语言、大模型、网络、记忆/关系证据、持久价值账本、自我模型或 M32 能力专属动作。

### 7.4 Git 与远端 CI

- M28 代码/测试/文档收口提交：`26f2db447ed664dc056ca2fe373f9e5182da34c2`（`feat(M28): move motivation goal planning into core`）。
- 远端 GitHub Actions 代码收口验证 run：`47114113861`，结论 `success`。
- CI 地址：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47114113861>。
- CI 环境执行 `cargo fmt --all -- --check` 与 `cargo test --workspace -- --nocapture`；`actions/checkout@v4` 的 Node.js 20 deprecation 仅为 warning，不在 M28 修复范围内。

## 8. 后续工具链策略调整（2026-12-03）

M28 收口后复核确认：当前是新程序，仓库材料没有外部老环境或低版本 Rust 用户兼容承诺；Rust 1.75 是 M26 首版 CI 选择的历史固定基线，而不是长期业务约束。因此工具链策略调整为：

1. workspace `rust-version` 从 `1.75` 升到 `1.100.1`。
2. 新增 `prototype/m2/rust-toolchain.toml`，固定 channel `1.100.1`、minimal profile 和 rustfmt 组件。
3. GitHub Actions CI 改用 Rust 1.100.1。
4. M26/M27/M28 文档中 Rust 1.75 的历史 run 和兼容修复保留为当时事实，不再代表当前 MSRV。

本地 Rust 1.100.1 复验命令：

```bash
rustc --version
cargo --version
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace -- --nocapture
```

复验结果：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`；workspace 267 项测试全部通过，0 失败、0 跳过，M1–M28 既有功能未发现新版本回归。

Git/CI 收口：

- 工具链迁移提交：`cac6173fc202a89102466101e5b2e8cfb46cf960`（`build: pin Rust 1.100.1 toolchain`）。
- Rust 1.100.1 远端 CI run：`47117973607`，结论 `success`。
- CI 地址：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47117973607>。
- 唯一注解仍为 `actions/checkout@v4` Node.js 20 deprecation warning，不影响成功结论。
