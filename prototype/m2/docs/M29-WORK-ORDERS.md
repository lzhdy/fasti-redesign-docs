# M29 NeuralPlane 订阅隔离、反射弧与四类调质工单

- 开工日期：2026-12-03
- 开工基线：`e2329e513a4e7b665130dabdfcb1676ddef12e3c`
- 工具链基线：Rust 1.100.1
- 对应正本：`docs/architecture-design-spec.md:39-51`、`:115`、`:146`、`:168`、`:247-249`
- 前置状态：M26 仅保留 `NeuralPort` 无操作占位；M27 完成 WorldBoundary；M28 完成 MotivationPort 目标规划下沉。

## 1. 里程碑目标

把 NeuralPlane 从 ❌ 空白推进为有真实工程载体的 🟡 部分承载：

1. 建立有界订阅注册表和按事件类型隔离的快速事件投递。
2. handler 故障、邮箱满或订阅者显式故障不得阻断其他订阅者，必须产生可审计 fault。
3. 落地多巴胺、5-羟色胺、去甲肾上腺素、乙酰胆碱四类数值调质参数，只广播工程参数，不输出情绪/人格标签。
4. 落地唤醒度、交感/副交感状态和显著性信号。
5. 落地高威胁反射弧：达到阈值时不经 `DecisionEngine` 高层决策，由 NeuralPlane 产生固定保护动作，经既有 ActionGate、沙箱和 WorldBoundary 出口执行。
6. SomaticState 只保存当前动作/反射状态快照，不拥有反射判断逻辑。
7. 全部状态保持确定性、有界、可重放，不接网络、自然语言、线程、异步 worker 或磁盘存储。

## 2. 明确不做

1. 不做 860 亿神经元生物物理仿真，不模拟真实离子通道或神经递质分子。
2. 不把调质命名为快乐、冷静、恐惧、爱等心理内容；调质只是 `[0,10000] bp` 数值参数。
3. 不让 NeuralPlane 承载长期记忆、价值账本、关系历史或自我模型。
4. 不改变 ActionGate 双重门控、WorldBoundary 信封、GoalLedger 单写者和 M28 Motivation 语义。
5. 不在本里程碑把调质接入注意/决策权重；该行为映射留后续里程碑。M29 先保证神经平面内部状态、广播、反射动作和审计闭环成立。
6. 不新增真实硬件、socket、HTTP、大模型或外部 I/O 适配器。
7. 不提前实现 M30 躯体死字段消费者、M31 内分泌行为映射、M35/M36 自我/他者语义。

## 3. 冻结设计

### 3.1 模块边界

新增 `crates/fasti-core/src/neural.rs`：

- 只依赖 `crate::event` 事件常量、`crate::port_contracts::NeuralSignal` 和 `crate::ports::PortError` 等纯数值/端口错误类型。
- 不依赖 `decision.rs`、`attention.rs`、`memory.rs`、`goal_store.rs`、`learning_store.rs`、`runtime.rs` 或任何存储实现。
- 反射需要的动作类型以本地常量 `REFLEX_ACTION_KIND_CODE: u16 = 2` 表达；该值必须与 `ActionKind::MitigateThreat.code()` 一致，由集成测试锁定，避免神经平面静态依赖脑角色决策模块。

### 3.2 订阅隔离

- 订阅者上限：64；每个订阅者邮箱容量：64。
- `subscribe(kind)` 校验 `kind != 0`，成功后返回单调递增 subscriber id。
- `publish(signal)` 只投递给事件 kind 匹配的订阅者。
- 订阅者故障或邮箱满时返回 `NeuralFault` 报告，其他订阅者继续投递。
- NeuralPlane 不使用 trait object 回调，不捕获 panic；Rust 版以“有界邮箱 + 显式故障位/背压”表达 handler 隔离，避免把不可重放的闭包副作用放进 L1 快路径。
- Runtime 负责把 `NeuralFault` 转成 `KIND_NEURAL_HANDLER_FAULT` 审计事件。

### 3.3 四类调质、唤醒和自主神经

数值统一使用 bp：

| 枚举编码 | 调质 | 默认值 | 反射后值 |
|---:|---|---:|---:|
| 0 | Dopamine / 多巴胺 | 5000 | 6000 |
| 1 | Serotonin / 5-羟色胺 | 5000 | 3000 |
| 2 | Norepinephrine / 去甲肾上腺素 | 5000 | 9000 |
| 3 | Acetylcholine / 乙酰胆碱 | 5000 | 7000 |

自主神经状态：

- `sympathetic_bp` 默认 5000，反射后 8000。
- `parasympathetic_bp` 默认 5000，反射后 2000。
- `arousal_bp` 默认 5000，反射后 8000。
- `advance(ticks)` 每 tick 向基线回归 500 bp，调质每 tick 向 5000 回归 250 bp，全部饱和截断、确定性更新。

这些数值是第一版工程代理参数，不是生物测量值，也不是情绪结论。

### 3.4 显著性与反射阈值

- 世界威胁先换算为 `threat_bp`，沿用现有 `[0,10000] bp` 口径。
- `salience_bp = threat_bp`；达到 5000 bp 时发显著性事件。
- `REFLEX_THREAT_THRESHOLD_BP = 8000`：
  - `threat_bp < 8000`：不触发反射，事件继续走既有注意/决策路径。
  - `threat_bp >= 8000`：触发固定保护性反射。
- 反射动作：`MitigateThreat` 动作码 `2`，反射状态码 `1`，原因码使用神经反射事件 kind。
- 反射动作仍构造为既有 `KIND_WORLD_ACTION` 信封，source 保持 `MODULE_ACTION`，parent 指向世界事件；NeuralPlane 另发 `KIND_NEURAL_REFLEX` 说明来源。这样动作仍经过 ActionGate、沙箱和 WorldBoundary 校验，但不经过 `DecisionEngine`。

### 3.5 SomaticState 快照

SomaticSnapshot 增加：

- `current_action: u16`
- `reflex_state: u16`
- `reflex_updated_ns: u64`

SomaticState 增加唯一写入方法 `record_reflex_snapshot(current_action, reflex_state, now_ns)`。NeuralPlane 只返回反射裁决，Runtime 调用 SomaticState 权威写者落快照；SomaticState 不判断何时反射。

### 3.6 Runtime 接线

1. 外部世界事件仍先经 WorldBoundary 准入并进入总线。
2. `handle_world_event` 计算 `threat_bp` 后，先调用 NeuralPlane 评估。
3. 若未达反射阈值，保持 M27/M28 既有注意、记忆、内分泌、动机、沙箱和决策路径。
4. 若达到反射阈值：
   - 记录 salience、四类调质广播、自主神经变化和 neural reflex 审计；
   - 写入 SomaticState 反射快照并记录 somatic changed；
   - 构造固定 MitigateThreat 动作事件并入总线，父事件为世界事件；
   - 本次 `handle_world_event` 跳过 `DecisionEngine`，统计上不得产生新的 decision；
   - 后续 `pump_batch` 处理动作事件时仍走二次 ActionGate、沙箱反馈、学习账本和 WorldBoundary。
5. `advance_ns` 同步推进 NeuralPlane 的确定性衰减。
6. RuntimeSnapshot 和 Runtime accessor 暴露 NeuralPlane 快照，供测试和后续里程碑读取。

## 4. 验收测试

### 4.1 neural 单元测试

1. 订阅只收到匹配 kind 的信号，不同 kind 互相隔离。
2. 故障订阅者不影响健康订阅者；邮箱满产生 fault 且健康订阅者仍收到信号。
3. subscriber/kind 非法输入返回 `PortError::InvalidInput`。
4. 四类调质拒绝越界值，合法值可快照和重放。
5. 威胁低于 8000 不反射；达到阈值才反射，且重复运行结果完全一致。
6. 反射后调质、唤醒、交感/副交感数值符合冻结表。
7. `advance(ticks)` 向基线确定性衰减，不越界。

### 4.2 Runtime 集成测试

新增 `crates/fasti-core/tests/m29_neural_tests.rs`：

1. 高威胁世界事件产生 neural reflex、somatic reflex 快照和 MitigateThreat 世界动作，不调用高层决策。
2. 配置沙箱时，反射动作经过 ActionGate 和沙箱，Threat 水位下降，学习/驱动提交流程仍有效。
3. 低威胁事件不触发反射，仍走既有高层决策路径。
4. 故障/满邮箱只产生 neural handler fault，不阻断其他订阅者和闭环。
5. 相同输入在两个全新 Runtime 上产生相同 NeuralPlane 快照和审计序列。
6. 静态依赖测试确认 `neural.rs` 不依赖 attention/decision/memory/store/runtime 实现。

### 4.3 契约与回归

- 更新 `all_port_contracts()`：NeuralPort 在当前确定性 L1 神经平面契约内标 `Implemented`；SelfSocialPort 仍是唯一行级 🔌 占位。
- 更新 M26 占位测试，不再要求 NeuralPort 留空。
- 保持 9 个端口契约数量不变。
- 全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace -- --nocapture`、`cargo build --workspace --all-targets` 必须通过。

## 5. 文档回写

收口时更新：

1. `docs/architecture-design-spec.md`：升版本并记录 M29 能力与边界。
2. `docs/component-registry.md`：NeuralPlane 从 ❌ 更新为 🟡；NeuralPort 确定性契约标 Implemented；登记证据和剩余缺口。
3. 根 `README.md` 与 `prototype/m2/README.md`：记录 M29 测试口径和非目标。
4. 本工单补齐收口记录、测试数量、提交 hash、远端 CI run。
5. 输出 M29 交接件和进度件到主项目目录。

## 6. 收口记录

- 代码提交：`0398a9f9851c6f5ce13b7d9b666eee1c3acd81d0`。
- 文档提交：`3943c4183ad2d6470735b90cf3d2d941ba925378`。
- 本地验证：Rust 1.100.1 下 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace -- --nocapture`、`cargo build --workspace --all-targets` 均通过；完整测试日志保存到主项目目录 `m29-full-test-output.txt`。
- 远端 CI：run `47126885905` success，HEAD `ae8f1b440da1edc0e7d26c62d8a68a471630904f`，URL：<https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47126885905>；唯一注解为既有 `actions/checkout@v4` Node.js 20 deprecation warning，不影响结果。
- 最终测试数量：280 项通过，0 失败、0 跳过/忽略（152 fasti-core unit + 103 fasti-core integration + 6 fasti-autonomy + 19 fasti-maintenance）。
- 工作区状态：M29 代码、文档和远端 CI 已收口；待提交 CI 回写元数据。
