# M32 工单：目标—动作—学习语义对齐

- 日期：2026-12-04
- 阶段：阶段 B｜身体—调节—行动闭环
- 上一里程碑：M31 内分泌慢变量反馈闭环
- 当前基线 HEAD：`485bf275febd6bed4b5454380daaca42725aa828`
- 主仓库：`/home/user/fasti-redesign-docs`
- Rust 工程：`/home/user/fasti-redesign-docs/prototype/m2`

## 1. 现场重读结论

### 1.1 路线图硬约束

【实读】`docs/M26-ROADMAP-2026-12-03.md` 的 M32 要求消除“目标种类没有对应动作/学习桶”的悬空状态，落点为 `goal.rs`、`decision.rs`、`sandbox.rs`、`learning.rs`。验收口径是：

1. 每个 Active 目标种类都有可执行动作路径。
2. 每个动作都映射到明确账本和学习情境键。
3. 候选不可执行时原因可审计，不静默阻塞后续不同动作。

### 1.2 开工前代码事实

【实读】`crates/fasti-core/src/goal.rs` 中 `GoalKind` 有 5 类：

- `Resource = 0`
- `Safety = 1`
- `Exploration = 2`
- `Maintenance = 3`
- `Capability = 4`

【实读】`crates/fasti-core/src/decision.rs` 中世界执行动作只有 4 类：

- `Observe = 0`
- `AdvanceGoal = 1`
- `MitigateThreat = 2`
- `Maintain = 3`

另外 `RequestConfirmation = 4`、`Wait = 5`、`Sleep = 6`、`AbandonGoal = 7` 是控制/终止类动作，不进入 `DeterministicSandbox` 的世界效果执行。

【实读】开工前 `DecisionEngine::generate` 对任意 Active 目标都先生成一个通用 `AdvanceGoal`；而全局 `MitigateThreat`、`Observe`、`Maintain` 候选的 `goal_id` 都是 `None`。这会造成：

- Safety 目标虽然有 `MitigateThreat` 动作，但该动作不绑定 Safety 目标，不能推进目标进度。
- Maintenance 目标虽然有 `Maintain` 动作，但该动作不绑定 Maintenance 目标，不能推进目标进度。
- Exploration 目标虽然有 `Observe` 动作，但该动作不绑定 Exploration 目标，不能推进目标进度。
- Capability 目标只能走通用 `AdvanceGoal`，缺少显式语义说明和主账本对齐。

【实读】`crates/fasti-core/src/sandbox.rs` 开工前只要求 `AdvanceGoal` 带 `goal_id/goal_kind`，没有校验动作种类和目标种类是否匹配。`Observe`、`MitigateThreat`、`Maintain` 即使携带目标，也不会产生 `goal_progress_delta_bp`。

【实读】`crates/fasti-core/src/learning.rs` 的 `pack_key` 已把 `ActionKind`、`Option<GoalKind>` 和威胁/不确定/能量/维护四区水位打包成情境 key，并支持 Exact、ActionGoal、ActionGlobal 三级回退。因此现有 8 个动作槽位本身已有学习分桶能力，M32 不需要新增动作编码或改变持久化 key 位宽。

## 2. 路线拍板：保留 5 类目标，复用并收紧现有 4 类世界动作

【大白话】这次不新加“动作编号”。新加编号会牵动动作数组、学习槽位、磁盘兼容和一串旧测试，风险大；现在手里已经有观察、推进、避险、维护四种干活动作，足够把五类目标接实。做法是让每种目标只能走匹配的干活动作，干成了就推进对应目标，学习账本按“动作 + 目标 + 当下身体/环境水位”分开记账。

### 2.1 目标到主动作映射

| GoalKind | 主动作 | 大白话 | 备用/控制路径 |
|---|---|---|---|
| Resource | `AdvanceGoal` | 花资源推进资源目标 | 资源不足时产出 Resource 子目标，Wait/Sleep 兜底 |
| Safety | `MitigateThreat` | 真正处理威胁，而不是拿通用推进糊弄 | M29 反射可绑定 Active Safety 目标；Request/Abandon 可控 |
| Exploration | `Observe` | 通过观察降低不确定度 | 空闲且无不确定度时允许 `AdvanceGoal` 做有界探索练习 |
| Maintenance | `Maintain` | 处理维护债和完整性修复 | 睡眠/疲劳条件不满足时 Wait/Sleep 兜底 |
| Capability | `AdvanceGoal` | 把通用推进定义成能力练习动作 | 学习主账本切到 Capability |

### 2.2 为什么不新增 PracticeCapability 动作

- 利：不改变 `ActionKind` 编码、`ACTION_SLOTS=8`、学习 key 4bit action 字段、journal/DTO 和旧事件格式；能用较小改动先消灭悬空目标。
- 弊：Capability 练习暂时复用 `AdvanceGoal` 外壳，还不是独立技能训练系统。
- 边界：M32 只声明“能力练习是一种有资源成本、有目标进度、有 Capability 学习桶的 AdvanceGoal”；不宣称已有技能树、迁移学习或真实能力成长模型。后续需要更细动作时，再单独做编码迁移和存储兼容。

## 3. 冻结工程设计

### 3.1 Decision 语义表

在 `ActionKind` 上集中定义目标兼容关系：

- `Observe` 允许 `None` 或 `GoalKind::Exploration`。
- `AdvanceGoal` 只允许 `GoalKind::Resource`、`GoalKind::Exploration`、`GoalKind::Capability`。
- `MitigateThreat` 允许 `None` 或 `GoalKind::Safety`。
- `Maintain` 允许 `None` 或 `GoalKind::Maintenance`。
- `RequestConfirmation` 和 `AbandonGoal` 是目标控制动作，可绑定 Active 目标，但不进入沙箱世界效果。
- `Wait`、`Sleep` 不绑定目标，不进入沙箱学习反馈。

`GoalContext` 增加 `kind: GoalKind`，Runtime 选择最高优先级 Active 目标时同步带入目标种类。

新增 `DeniedReason::UnsupportedGoalAction`。若候选携带的目标和动作不匹配，高层决策明确拒绝并写审计；沙箱二次门再用同一张语义表兜底，防止绕过 Decision 的旧事件或重放事件落地。

### 3.2 候选生成规则

- Resource/Capability：满足能量和躯体门条件时生成 `AdvanceGoal(goal_id)`。
- Safety：威胁条件满足时生成 `MitigateThreat(Some(safety_goal_id))`，不再给 Safety 生成通用 `AdvanceGoal`。
- Maintenance：维护条件满足时生成 `Maintain(Some(maintenance_goal_id))`，不再给 Maintenance 生成通用 `AdvanceGoal`。
- Exploration：不确定度达到观察阈值时生成 `Observe(Some(exploration_goal_id))`；空闲低不确定度场景生成 `AdvanceGoal(Some(exploration_goal_id))` 作为探索练习。
- 无目标的全局 Observe/Mitigate/Maintain 保留，用于没有对应 Active 目标时的世界调节。
- Wait/Sleep 始终保留为安全兜底；它们不是目标推进动作，不伪装成世界学习样本。

### 3.3 Sandbox 效果与目标进度

- 先校验动作是否受沙箱支持，再校验动作—目标兼容关系；不匹配返回 `SandboxError::InvalidGoal`，且不改变任何 zone、outcome 编号或 last action。
- `AdvanceGoal` 保持资源不足失败语义：资源够则消耗 1000 bp 资源、产生 2500 bp 目标进度；资源不足则失败、不消耗资源。
- `Observe + Exploration`：按实际不确定度下降给进度；当不确定度清零时追加有界收口 credit。当前 Observe 单次最多降低 2500 bp，因此清零时最多形成 4500 bp 进度；默认 5000 bp target 的剩余部分由低不确定度空闲 `AdvanceGoal(Exploration)` 练习承接。
- `MitigateThreat + Safety`：按实际威胁下降给进度；当威胁清零时追加有界收口 credit；单次最大威胁下降 3000 bp，因此清零时可形成 5000 bp 进度。
- `Maintain + Maintenance`：按实际维护债下降给进度；当维护债清零时追加有界收口 credit；单次最大维护债下降 3000 bp，因此清零时可形成 5000 bp 进度。
- 收口 credit 是确定性工程账本参数，不是情绪奖励或人格成长值。

### 3.4 Learning 与 ValueLedger

- 学习情境 key 格式不变，仍由 `ActionKind + Option<GoalKind> + 四区水位` 组成。
- Capability 练习的 `AdvanceGoal` 候选把学习调整主账本切到 `LedgerKind::Capability`；Resource/Exploration 的 `AdvanceGoal` 仍以 Goal 为主账本。
- Observe/RequestConfirmation 主账本是 Information；MitigateThreat/AdvanceGoal 主账本默认是 Goal；Maintain 主账本是 Maintenance。
- Wait/Sleep/Abandon/RequestConfirmation 不写沙箱学习反馈：Wait/Sleep 是节律兜底，Request 是外部确认请求，Abandon 是目标状态转移；它们分别由决策/目标审计承接。

### 3.5 Runtime 与 M29 反射边界

- 所有携带 `goal_id` 的世界动作都必须指向存在且 Active 的目标，不再只限制 `AdvanceGoal`。
- Runtime 在进入 ActionGate/沙箱前先拒绝非世界动作编码，避免 Wait/Sleep/Request/Abandon 事件伪装成世界执行。
- M29 高威胁反射仍绕过高层 Attention/Decision，但 ActionGate、沙箱二次门、WorldBoundary 不放松。
- 若反射发生时已有 Active Safety 目标，反射发出的 `MitigateThreat` 事件携带该 Safety 目标 ID，使反射结果能推进同一安全目标；没有 Safety 目标时保持 `goal_id=0` 的旧行为。
- WorldBoundary、GoalLedger 单一写者、逻辑时钟、审计重放、内分泌和躯体保护规则不变。

### 3.6 Safety 目标的内分泌窄豁免

【实施拍板】M32 全量测试暴露：Active Safety 目标已经存在且 HPA 偏高时，目标绑定的 `MitigateThreat` 会被 M31 `EndocrineProtection` 高层门挡住，导致“明确安全问题只能靠专用修复动作处理，却被保守参数彻底堵死”。

收口规则：

- 只有 `ActionKind::MitigateThreat` 可以触发该豁免。
- 该动作必须绑定当前 Active Safety 目标；无目标 `MitigateThreat` 仍按 M31 内分泌风险门处理。
- 豁免只发生在高层 Decision 的 EndocrineProtection 检查处。
- ActionGate、Runtime 沙箱二次门、WorldBoundary、SomaticProtection 和 GoalLedger Active 校验均不放松。

【大白话】HPA 让人更谨慎是对的，但不能让“处理眼前明确安全目标”的正路完全走不通。这个口子只认带 Safety 目标身份证的避险动作，不给普通冒险动作开口子。

## 4. 非目标边界

1. 不新增 ActionKind 编号，不改 `ACTION_SLOTS`、LearningKey 位宽、journal DTO 或磁盘格式。
2. 不实现技能树、能力迁移、真实训练课程、好奇心模型或开放式探索策略。
3. 不把 Exploration 解释成主观好奇心，不把 Capability 解释成人格成长；二者都只是有界工程目标和学习分桶。
4. 不放松 ActionGate、WorldBoundary、SomaticProtection 或沙箱二次门；EndocrineProtection 仅允许“绑定当前 Active Safety 目标的 MitigateThreat”窄豁免，其余高层风险门规则不变。
5. 不改变 M29 反射阈值、M30 躯体阈值、M31 内分泌参数来源和唯一写者。
6. 不让 Wait/Sleep/Request/Abandon 伪装成沙箱世界动作。
7. 不引入网络、线程、异步 worker、自然语言、真实硬件或随机数。

## 5. 验收测试

### 5.1 Decision 单元

- 5 类 Active 目标都能生成至少一个匹配的可执行世界动作或明确控制路径。
- Safety 不再生成 `AdvanceGoal`，Maintenance 不再生成 `AdvanceGoal`。
- Exploration 优先 Observe，空闲低不确定度时才使用 AdvanceGoal 探索练习。
- 动作和目标不匹配时返回 `DeniedReason::UnsupportedGoalAction`。
- Capability 练习的学习调整进入 Capability 主账本。

### 5.2 Sandbox 单元

- 合法动作—目标配对成功并产生确定性 zone/goal progress 效果。
- 非法配对返回 `InvalidGoal`，不消耗资源、不推进 outcome id、不改 last action。
- Safety/Maintenance 在对应 zone 清零时通过 3000 bp 实际下降 + 2000 bp 收口 credit 达到 5000 bp target；Exploration 的 Observe 单次形成 4500 bp，剩余进度由低不确定度 Advance 练习承接。
- 资源不足失败仍不消耗资源，学习反馈保留失败样本。

### 5.3 Runtime 集成与重放

- Resource、Safety、Maintenance、Exploration、Capability 各跑通一条 Active 目标到动作、反馈、学习桶和目标完成/推进的链路。
- M29 反射存在 Active Safety 目标时携带该目标 ID；无 Safety 目标时保持旧事件兼容。
- 非世界动作在 Runtime 入口拒绝；非法动作—目标配对在沙箱二次门返回 `InvalidGoal`，不改变状态且不写学习账本。
- 双 Runtime 使用相同脚本得到相同目标状态、沙箱 zone、学习 key/快照和审计序列。

### 5.4 专项测试落点

- `crates/fasti-core/src/decision.rs`：5 类目标映射、Capability 主账本、非法配对拒绝、Safety 内分泌窄豁免。
- `crates/fasti-core/src/sandbox.rs`：非法配对无副作用、Safety/Maintenance/Exploration 目标进度。
- `crates/fasti-core/src/learning.rs`：M32 五个动作—目标语义配对拥有独立学习 bucket。
- `crates/fasti-core/tests/m32_semantic_alignment_tests.rs`：五类目标端到端闭环、M29 反射绑定 Safety 目标、双 Runtime 重放。

### 5.5 全量验证

必须通过：

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace --no-fail-fast -- --test-threads=1
cargo build --workspace --all-targets
```

## 6. 收口记录

### 6.1 代码与测试

- M32.2/M32.3 代码提交：`59111cfb7c259574342269f10557eb7091f0361c`（`M32: align goals actions and learning buckets`）。
- 本地验证：`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 全部通过。
- 测试总数：319 passed / 0 failed / 0 ignored。
  - fasti-core unit：173
  - fasti-core integration：121
  - fasti-autonomy：6
  - fasti-maintenance：19
  - doc-tests：0
- M32 新增测试：7 个单元测试（Decision 4 个、Sandbox 2 个、Learning 1 个）+ 4 个 M32 集成测试。
- 代码提交远端 CI：run `47160902267`，结论 success，URL：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47160902267`。

### 6.2 文档与边界

- 已回写 M32 工单、M26 路线图、架构总纲、组件注册表、根 README 和 M2 README。
- 文档明确：不新增 ActionKind/LearningKey/DTO；Exploration 不是主观好奇心；Capability 不是技能树、迁移学习或人格成长；Safety 内分泌豁免仅限绑定 Active Safety 目标的 MitigateThreat。
- 文档提交：`a7f2f397ceccbbcbcc7580fbebf9dc3a2e3e036d`（`M32: document semantic alignment closure`）。
- 文档提交远端 CI：run `47161750616`，结论 success，URL：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47161750616`。

### 6.3 最终收口纪律

- Git 收口分为代码提交、文档提交和最终 CI 记录提交；最终记录提交只补证据，不再改工程代码。
- 最终记录提交的 commit hash、远端 CI run 和交接件路径写入 M32 handoff，作为下一个里程碑 M33 的开工基线。
