# M30 工单：躯体状态消费者接线或裁剪

- 日期：2026-12-03
- 阶段：阶段 B｜躯体内感受闭环
- 上一里程碑：M29 NeuralPlane 订阅隔离、反射弧和四类调质
- 当前基线 HEAD：`671b5ccf9f518bc39d315d36d808b8139303dd76`
- 主仓库：`/home/user/fasti-redesign-docs`
- Rust 工程：`/home/user/fasti-redesign-docs/prototype/m2`

## 1. 现场重读结论

### 1.1 架构正本的硬约束

【实读】`docs/architecture-design-spec.md` 第 3.4 节要求第一版只保留能真实观测、并能改变行为的躯体变量：能量/资源稀缺、可验证热状态、损伤与完整性、疲劳、睡眠压力/维护债、行动图式、当前动作/感觉输入/反射状态。每个变量必须写清数据来源、更新规则、下游行为消费者和失效降级方式；没有下游消费者的变量不得进入第一版。

### 1.2 M30 开工前代码事实

【实读】`crates/fasti-core/src/somatic.rs` 在 M30 开工前维护：

- `energy`：Runtime 沙箱动作会消耗，`DecisionEngine` 能量门槛会读取，已有真实来源和消费者。
- `integrity`：默认 1.0，仅能通过端口改值；Runtime、Attention、Decision、Learning、Maintenance 均无消费者。
- `fatigue`：默认 0，仅能通过端口改值；无来源、无消费者。
- `sleep_pressure`：默认 0，有 `add_sleep_pressure` 方法但无 Runtime 调用，也无消费者。
- `thermal`：默认 0，仅能通过端口改值；无真实温度传感器、无资源代理、无消费者。
- M29 新增的 `current_action`、`reflex_state`、`reflex_updated_ns` 已有反射来源，并通过快照和审计暴露；本工单不拆 M29 反射语义。

【实读】Attention 已有 `Sleep`  disposition 和 `sleep_until_ns`，但触发条件只来自连续无进展见证，不读取疲劳或睡眠压力。Decision 的 `PlanState` 只有能量，不含疲劳、睡眠压力或完整性；沙箱失败只记故障和统计，不会回写躯体完整性。

## 2. 路线拍板：混合方案，接线优先、热状态降级为接口位

【大白话】M30 不为了“字段好看”硬造身体感。能量已经有用，保留；完整性、疲劳、睡眠压力能从当前程序里的失败、动作负载、无进展和维护债推导出来，就接上真实行为；热状态现在没有传感器也没有可验证代理，先从活动状态面拿掉，只留一个明确报错的接口位，不能编一个假体温。

### 2.1 保留并接线的字段

1. **能量 Energy**
   - 来源：沙箱动作能耗、维护恢复。
   - 消费者：维持现有 DecisionEngine 能量门槛。
   - M30 不改变 M21–M28 已冻结语义。

2. **完整性 Integrity**
   - 来源：沙箱执行错误、返回 `success=false` 的动作结果，按固定步长扣减；成功 Maintain 按固定步长修复。
   - 消费者：DecisionEngine 在完整性偏低时拒绝高风险候选，并提升 Maintain 的维护账本权重。
   - 失效降级：低完整性只影响高层决策，不阻断 M29 保护反射和 ActionGate 最终安全门。

3. **疲劳 Fatigue**
   - 来源：每次成功动作按固定基础负载加实际能耗增量累积，范围 `[0,100]`。
   - 消费者：Attention 对候选显著性施加有界疲劳折减；疲劳达到阈值时抑制高层 AdvanceGoal。
   - 恢复：内部调节睡眠时按固定步长下降，不接外部伪造恢复。

4. **睡眠压力 Sleep Pressure**
   - 来源：空 ProgressWitness/无进展见证、高维护债 tick。
   - 消费者：达到阈值后 Attention 进入固定睡眠窗，新候选 Shelve；达到阈值时抑制高层 AdvanceGoal。
   - 恢复：触发睡眠调节后清零，并同步恢复一部分疲劳。

### 2.2 降级的字段

1. **热状态 Thermal**
   - 不从活动 `SomaticState` 和 `SomaticSnapshot` 维护伪数值。
   - `SomaticField::Thermal` 枚举保留为未来适配器接口位，但写入必须返回明确的 `UnsupportedField` 错误，经 SomaticPort 映射为 `PortError::Unavailable`。
   - 等未来存在真实传感器或可验证 CPU/设备热代理，再另开工单接数据来源、降频消费者和失效降级。

## 3. 冻结工程设计

### 3.1 常量和状态

新增常量集中在 `somatic.rs`：

- `SOMATIC_FATIGUE_ACTION_BASE = 1.0`
- `SOMATIC_FATIGUE_ENERGY_NUMERATOR = 0.5`
- `SOMATIC_FATIGUE_ACTION_CAP = 20.0`
- `SOMATIC_DAMAGE_STEP = 0.1`
- `SOMATIC_REPAIR_STEP = 0.1`
- `SOMATIC_SLEEP_PRESSURE_STEP = 10.0`
- `SOMATIC_MAINTENANCE_PRESSURE_STEP = 5.0`
- `SOMATIC_SLEEP_TRIGGER = 80.0`
- `SOMATIC_FATIGUE_RECOVERY = 25.0`
- `SOMATIC_FATIGUE_GOAL_BLOCK = 70.0`
- `SOMATIC_INTEGRITY_MAINTAIN_TRIGGER = 0.8`
- `SOMATIC_INTEGRITY_RISK_BLOCK = 0.8`
- `SOMATIC_HIGH_RISK_THRESHOLD = 0.2`

所有浮点输入继续拒绝 `NaN`、无穷值和负数；所有状态饱和截断，不允许越界。

### 3.2 SomaticState API

新增或调整：

- `regulation_snapshot() -> SomaticRegulationSnapshot`：输出 `fatigue_bp`、`sleep_pressure_bp`、`integrity_bp` 三个 `[0,10000] bp` 纯数值。
- `record_action_load(energy_cost_bp: u16)`：按固定公式累积疲劳。
- `record_damage(amount: f32)`：降低完整性。
- `repair_integrity(amount: f32)`：恢复完整性。
- `regulate_sleep()`：清零睡眠压力、恢复固定疲劳步长。
- `request_change(Thermal, _)`：返回 `SomaticError::UnsupportedField`。
- 删除快照中的 `thermal` 字段；保留 `SomaticField::Thermal` 作为不可用接口位。

### 3.3 Attention 消费者

新增纯数值 `InteroceptiveLoad`，不让 attention 直接依赖 somatic 模块：

- Runtime 负责把 Somatic 快照映射为 bp 后同步给 Attention。
- 疲劳对候选显著性做有界折减，最大折减 2500 bp，只影响录取/排队/抢占排序，不改写原始 Appraisal。
- 睡眠压力达到 8000 bp 时，Attention 设置既有 `sleep_until_ns` 睡眠窗；期间新候选返回 `Shelve / Sleeping`。
- 连续无进展的既有睡眠机制保留；M30 后它和睡眠压力汇合到同一睡眠调节出口。

### 3.4 Decision 消费者

`PlanState` 新增：

- `fatigue_bp: u16`
- `sleep_pressure_bp: u16`
- `integrity_bp: u16`

规则：

- 疲劳 ≥7000 bp 或睡眠压力 ≥8000 bp 时，高层 `AdvanceGoal` 不可用；外部直接传入候选也必须被 `SomaticProtection` 拒绝。
- 完整性 ≤8000 bp 且风险 ≥0.2 的候选被 `SomaticProtection` 拒绝。
- 完整性 ≤8000 bp 或维护压力 ≥2000 bp 时可生成 Maintain；低完整性给 Maintain 增加有界账本权重。
- MitigateThreat 的高层路径仍受规则约束；M29 高威胁反射在 DecisionEngine 之前发生，不受本高层门控影响。
- StateEffect 不直接写疲劳、睡眠压力或完整性，维持 SomaticState 单一写者。

### 3.5 Runtime 接线

- 在 Attention submit/maintain/witness 前同步内感受负载。
- 无进展见证增加睡眠压力；高维护债 tick 增加小额睡眠压力。
- Attention 进入 Sleep 时调用 `regulate_sleep()`，并发 `KIND_SOMATIC_CHANGED` 与既有 `KIND_ATTENTION_SLEEP` 审计。
- 沙箱执行错误或失败结果回写固定完整性损伤；成功动作回写疲劳；成功 Maintain 回写完整性修复。
- 所有躯体变化继续走 `KIND_SOMATIC_CHANGED` 审计，外部观察者不能直接写 Runtime 内部 SomaticState。

## 4. 非目标边界

1. 不接真实体温、CPU 温度传感器、电池硬件或操作系统指标；Thermal 只保留显式不可用接口位。
2. 不模拟疼痛、困意、情绪感受或主观身体体验；疲劳/睡眠压力只是工程阈值。
3. 不改变 M29 四类神经调质、反射弧和 NeuralPlane 静态依赖。
4. 不绕过 ActionGate、沙箱、WorldBoundary、GoalLedger 单写者和学习账本。
5. 不把 Decision 变成 SomaticState 的写者；高层只读内感受快照。
6. 不引入线程、异步 worker、网络、自然语言、真实硬件或磁盘新格式。
7. 不做生物物理级激素/代谢仿真，不宣称躯体意识或具身自我已经实现。

## 5. 验收测试

### 5.1 Somatic 单元测试

- Thermal 写入返回 `UnsupportedField`，快照不含 thermal。
- 动作疲劳累积饱和、非有限/负数输入被拒绝。
- 损伤和修复均有界且可审计。
- 睡眠调节清零压力并恢复固定疲劳步长。
- regulation 快照严格映射到 `[0,10000] bp`。

### 5.2 Attention 测试

- 高疲劳会降低有效录取显著性，使原本临界录取的候选降级排队。
- 高睡眠压力触发睡眠窗，睡眠窗内候选 Shelve。
- 相同输入和相同内感受负载产生相同 AttentionDecision 序列。

### 5.3 Decision 测试

- 高疲劳/高睡眠压力拒绝 AdvanceGoal，返回 `SomaticProtection`。
- 低完整性拒绝高风险候选。
- 低完整性使 Maintain 成为可选中的安全维护候选。
- M29 反射路径不经过该高层门控。

### 5.4 Runtime 集成测试

- 失败沙箱动作降低完整性，成功 Maintain 修复完整性。
- 成功动作累积疲劳，无进展见证累积睡眠压力并触发睡眠恢复。
- 高睡眠压力下普通高层目标被 Shelve/抑制，但高威胁反射仍能入动作总线并过 ActionGate/沙箱。
- 双 Runtime 相同输入产生相同躯体快照、Attention/Decision 审计序列和输出。
- Thermal 通过 Runtime/SomaticPort 写入失败且不产生伪状态。

### 5.5 全量验证

必须通过：

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace -- --nocapture
cargo build --workspace --all-targets
```

## 6. 收口记录

- 代码提交：`a0a3851b0209814460cfcbacb6e809f7cc9f47be`（`M30: wire somatic consumers and disable thermal state`）。
- 文档提交：`49dc95358bb5632929602810610ad7758551503b`（`M30: document somatic interoception closure`）。
- 本地验证：Rust 1.100.1 下 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace -- --nocapture`、`cargo build --workspace --all-targets` 全部通过。
- 远端 CI：run `47137422284` success，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47137422284>；唯一注解为 `actions/checkout@v4` Node.js 20 deprecation warning，不影响成功。
- 最终测试数量：292 项通过、0 失败、0 跳过（159 fasti-core unit + 108 fasti-core integration + 6 fasti-autonomy + 19 fasti-maintenance）。
- 工作区状态：M30 已完整收口并通过远端 CI；后续按路线图进入 M31 内分泌慢变量反馈闭环。
