# M26 工单拆分：端口契约补齐 + 第一版 CI

> M26 收口记录（2026-12-03）：`.github/workflows/ci.yml` 已建立并推送 Linux fmt/test 第一版 CI；推送 workflow 文件需 GitHub OAuth `workflow` scope，授权完成后已随 main 发布。`port_contracts.rs` 已落九类端口元数据、占位假实现和现有状态适配器；`contract_tests.rs` 已补写者隔离、依赖边界、审计只读与占位语义检查。本地 `cargo fmt --all -- --check` 通过，M26 当轮 `cargo test --workspace` 为 242 项通过、0 失败；M27 后远端 Rust 1.75 CI 经兼容修复 `283fbe5` 与监督器 clean-exit 管道竞态修复 `12502e1` 后，在代码收口 run `47101495190` 通过。World/Neural/SelfSocial 中仅 WorldPort 在 M27 按进程内内存边界升级，Neural/SelfSocial 仍为 🔌 占位，不代表 M29/M35/M36 实体语义已完成。
>
> 2026-12-03 后续注记：以上 Rust 1.75 是 M26/M27 当时的 CI 基线；当前工具链策略已改为固定 Rust 1.100.1，历史记录不回改。

- 前置基线：`e0b3ab9db6156aa2aac80765cec4ff9ffced27a4`
- 前置注册表：`docs/component-registry.md`
- 正本依据：`docs/architecture-design-spec.md:102-107`、`:156-172`、`:184-202`、`:234`
- 阶段定位：M26 只补契约、端口、隔离测试和 CI；**不实现世界边界实体、不接真实模型/网络/硬件，不扩建自我/他者语义。**

## 0. 收口双条件

1. `docs/component-registry.md` 对应行已更新：状态、证据 `file:line`、测试口径、未实现边界、最近里程碑。
2. Linux 第一版 verify 通过：`cargo fmt --check` + `cargo test --workspace`；基准/soak 不进每次提交必选 job。

## 1. M26.1 端口元数据与契约清单

### 目标

把正本 5.5 的端口要求落成可执行契约卡：每个端口声明名称、版本、所有者、输入、输出、时间尺度、副作用、失败语义和审计事件。

### 预期落点

- `prototype/m2/crates/fasti-core/src/ports/`（若继续保留单文件，则在 `ports.rs` 内分区；优先新增目录，避免 `ports.rs` 继续膨胀）。
- 契约元数据可先以 Rust 结构体或独立表驱动；不要求本轮引入运行时反射。

### 端口清单

| 端口 | 最小方法 | M26 状态 | 正本锚点 |
| --- | --- | --- | --- |
| `WorldPort` | `perceive`、`act` | 🔌 契约占位，实体边界留 M27 | `spec:162` |
| `SomaticPort` | `snapshot`、`request_change` | 从现有 `SomaticState` 抽契约 | `spec:163` |
| `NeuralPort` | `publish`、`subscribe` | 🔌 契约占位，订阅隔离留 M29 | `spec:164` |
| `EndocrinePort` | `trigger`、`subscribe` | 从现有 `EndocrineState` 抽契约 | `spec:165` |
| `MemoryPort` | `write`、`recall`、`replay`、`consolidate` 等 | 保留现有 `MemoryStorePort`，不推倒重来 | `spec:166` |
| `MotivationPort` | `propose_interrupt`、`update_goal` | 从现有动机/目标账本抽契约，依据审计留 M28 | `spec:167` |
| `ActionPort` | `propose`、`authorize`、`execute` | 从 `ActionGate` 与沙箱执行路径抽契约 | `spec:168` |
| `SelfSocialPort` | `update`、`query` | 🔌 无操作内存假实现，语义留 M35/M36 | `spec:169` |
| `AuditPort` | `record`、`query` | 从 `AuditRing` 抽只读查询契约 | `spec:170` |
| `GoalStorePort` / `LearningStorePort` | 现有方法 | 保留现状 | `goal_store.rs`、`learning_store.rs` |

### 验收断言

1. 每个端口有版本号、所有者、输入、输出、时间尺度、副作用、失败语义、审计事件字段。
2. 跨模块调用只走端口 trait；不允许在组合根以外直接拿其他模块私有字段写状态。
3. 端口失败返回显式 `PortError` 或端口自有错误类型；不得 panic 穿透热路径。
4. 内存假实现可在测试中替换；不依赖真实模型、数据库、网络或硬件。

### 测试口径

- 单元测试：端口错误码、输入校验、默认内存假实现。
- 契约测试：替换端口实现后，Runtime 行为只受契约约束，不依赖具体私有类型。

## 2. M26.2 现有状态写者与端口对齐

### 目标

把已有 Rust 结构包装到端口背后，明确状态所有权；不为了抽接口改变 M25 已验收的闭环行为。

### 预期落点

- `somatic.rs`：保留 `SomaticState` 单一写者；`SomaticPort` 只暴露快照和请求变更。
- `endocrine.rs`：保留三通道状态；`EndocrinePort` 只暴露触发和订阅视图。
- `motivation.rs` / `goal.rs`：压力、打断候选和目标生命周期走 `MotivationPort`；目标存储仍由 `GoalStorePort` 持久化。
- `action.rs` / `sandbox.rs`：候选、授权、执行分属 `ActionPort` 三段；沙箱执行结果作为动作回执。
- `audit.rs`：`AuditPort::record` 只允许模块追加事件，`query` 为只读；查询方不能写运行时状态。

### 验收断言

1. 每份运行时状态只有一个权威写者；其他模块只能通过请求或只读视图读取。
2. 躯体、内分泌、动机、目标、记忆、审计状态的变更途径与正本 5.4 表一致：`spec:143-152`。
3. M25 已通过的目标完成、重启恢复、学习有效性、故障注入和确定性重放测试不回退。
4. 不新增无消费者的状态字段；若发现死字段，在注册表标 🔌 并留到 M30 处置。

### 测试口径

- 写者隔离测试：非权威写者不能直接修改其他模块状态。
- 失败回滚测试：端口失败时热状态不被污染，并记录因果审计事件。

## 3. M26.3 静态依赖边界测试

### 目标

先把 M0 静态依赖方向写成可执行检查，避免后续世界边界、神经平面、自我/他者接回时重新形成 god module。

### 预期落点

- `prototype/m2/crates/fasti-core/tests/contract_tests.rs` 或新增架构边界测试。
- 本轮以 Rust 可见性、模块引用和文档检查为主；不引入复杂静态分析器。

### 必查边界

1. WorldBoundary（M27 实体，M26 先定义占位模块/ trait）不得知道 BrainRoles、MemoryHistory、SelfSocial 实现。
2. BrainRoles 不得直接访问 MemoryHistory 存储实现，只能走 `MemoryPort`。
3. AuditObserver 不得进入决策调用链，不能写运行时状态。
4. 反馈闭环只通过事件、订阅或显式请求形成，不构成静态依赖环。
5. L6 适配器接口只允许出现在独立边界，不进 L0/L1 模块依赖。

### 验收断言

1. 测试能捕获未来直接跨模块私有状态访问。
2. 依赖方向与 `spec:172` 一致。
3. 测试失败时给出模块、端口和违反条款定位，而不是泛化编译错误。

## 4. M26.4 第一版 CI

### 目标

把已有 `verify.sh` 中最稳定的 fmt/test 部分放入 CI；基准、soak 和真实进程崩溃演练先后置为可选或夜间 job。

### 预期落点

- `.github/workflows/ci.yml`（新增）。
- 保留 `prototype/m2/scripts/verify.sh` 作为本地全量验收入口。

### 必选 job

1. Linux 环境安装 Rust 工具链。
2. `cargo fmt --all -- --check`。
3. `cargo test --workspace`。
4. 记录 Rust 版本、OS、测试通过数、跳过数和失败数。

### 后置 job（不阻塞 M26 合入）

- release micro benchmark；
- M24 sandbox smoke；
- M25 autonomy smoke / soak；
- maintenance 真实子进程演练；
- IPC 与 Python 客户端自测。

### 验收断言

1. 早期 CI 不接网络模型、不跑真实 L6 推理。
2. Unix-only 测试在非 Unix 环境标记跳过，不伪装失败。
3. CI 失败能定位到 fmt、编译、测试或测试名。
4. 基准抖动不阻塞每次提交；夜间 job 结果另存基准报告。

### 远端收口结果

- workflow 文件已推送到 `origin/main:.github/workflows/ci.yml`。
- 首次 run `47098339297` 在 Rust 1.75 编译阶段定位到两个兼容性问题：`ActionGate::authorize` 的 `f32` 比较不能用于 `const fn`，`Payload::f64_at` 调用的 `f64::from_bits` 在 Rust 1.75 还不是稳定 `const fn`。
- 修复提交 `283fbe5` 仅移除这两个运行时方法的 `const` 标注，不改变门控阈值、payload 编码或测试语义。
- 后续 run `47099648145` 暴露监督器 clean-exit 管道竞态：worker 进程退出与 stdout 读取线程转发最后一行之间存在顺序竞争，极端调度下客户端会先读到 EOF。
- 修复提交 `12502e1` 保存 worker 输出线程句柄，在监督器 clean exit 前 join 输出线程并排空通道中剩余响应，避免丢失 `ok\tbye`。
- 本地用 Rust 1.75 与当前稳定工具链分别复验 fmt/test 通过，监督器进程测试连续 10 轮通过；代码收口远端 run `47101495190` 已通过。

## 5. M26.5 注册表与文档回写

### 目标

M26 收口时更新注册表，不让文档和代码状态脱节。

### 必改内容

1. `docs/component-registry.md`：
   - 已抽端口的角色更新证据锚点；
   - 契约占位角色标 🔌，不冒充实物；
   - 记录 M26 新增测试和未实现边界。
2. 正本 `docs/architecture-design-spec.md`：
   - 若端口契约口径需要补充，回写 5.5 或变更记录；
   - 不把 M26 端口占位写成世界边界/神经平面/自我他者已完成。
3. `prototype/m2/README.md`：补充 M26 端口结构和 CI 入口。
4. 交接件：记录基线 commit、测试数、跳过数、遗留问题和下一里程碑入口。

## 6. M26 明确不做

- 不实现 M27 的独立世界边界实体、他者/观察者信封和外部适配器。
- 不实现 M29 的神经订阅隔离、反射弧、自主神经状态和四类调质。
- 不实现 M28 的动机依据快照和 `ActionOutcome` 目标修订链路。
- 不接真实大模型、自然语言服务、网络服务、真实机器人、多智能体或多写者。
- 不新增角色卡、人设、基因位或心理标签。
- 不把端口占位状态升级为 ✅ 实物承载。

## 7. 后续入口

- M27：WorldBoundary 实体层。
- M28：MotivationPort 依据审计与目标提议下沉。
- M29：NeuralPlane 订阅隔离、反射弧与四类调质。
