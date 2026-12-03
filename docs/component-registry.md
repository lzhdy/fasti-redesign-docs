# 组件注册表（component-registry.md）

- 基线日期：2026-12-03
- 前置基线：`e0b3ab9db6156aa2aac80765cec4ff9ffced27a4`
- 对应正本：`docs/architecture-design-spec.md`
- 性质：本注册表是**角色/契约/能力覆盖表**，不是脑区一一解剖映射表；一个角色可由组件、协议、字段或虚拟角色承载（正本 `:37`）。
- 验收读数：每个里程碑收口必须同时更新本表对应行，并跑通 verify/测试/基准。

## 1. 状态定义

| 状态 | 定义 | 升级条件 |
| --- | --- | --- |
| ✅ 实物 | 有明确契约或权威写者、真实下游消费者、测试/基准证据，不只是快照存值或枚举占位 | 证据到 `file:line`，且下游闭环可演示 |
| 🟡 代理/部分 | 已有工程载体、字段、枚举或代理逻辑，但语义闭环不完整；只有部分字段进入下游，或缺关系/自我/语言等角色 | 补齐输入来源、行为消费者、失败语义和测试 |
| 🔌 占位/接口位 | 契约边界保留，当前无真实消费者；不得计入实物承载 | 未来消费者、来源、规则、失效降级明确后接线；否则保持接口位 |
| ❌ 空白 | 无独立承载位，或当前实现绕过正本边界直接耦合 | 新增端口、模块边界和隔离测试 |

> 计数纪律：行状态以本表入库证据为准；不允许把“有字段/有枚举”直接升为 ✅，也不允许把代理实现说成完整语义承载。

## 2. 基线计数（M28 收口后）

| 状态 | 数量 | 角色 |
| --- | ---: | --- |
| ✅ 实物 | 3 | Maintenance、AuditObserver、WorldBoundary（当前限定为进程内确定性内存边界） |
| 🟡 代理/部分 | 5 | SomaticState、BrainRoles、EndocrinePlane、MemoryHistory、Motivation |
| ❌ 空白 | 1 | NeuralPlane（M29 待落地；当前仅保留 🔌 NeuralPort 占位） |
| 🔌 行级占位 | 2 | NeuralPort、SelfSocialPort；不代表神经平面或自我/他者语义已落地 |

工具链迁移后 Linux verify：Rust 1.100.1 通过 `rustc --version`、`cargo fmt --all -- --check`、`cargo check --workspace` 和 `cargo test --workspace`，共 267 项测试（145 fasti-core unit + 97 fasti-core integration + 6 autonomy + 19 maintenance），0 失败、0 跳过；M28 历史代码收口 run `47114113861` 使用当时的 Rust 1.75；当前 Rust 1.100.1 远端 CI run `47117973607` 已成功。M28 动机实体证据：`prototype/m2/crates/fasti-core/src/motivation.rs:17-310`，来源/零依据校验证据：`prototype/m2/crates/fasti-core/src/goal.rs:31-53`、`:254-256`、`:616`，MotivationPort 契约证据：`prototype/m2/crates/fasti-core/src/port_contracts.rs:122-134`、`:287-316`，Runtime 组合根和同事务修订证据：`prototype/m2/crates/fasti-core/src/runtime.rs:585-617`、`:2063-2181`，autonomy 规则下沉证据：`prototype/m2/crates/fasti-autonomy/src/lib.rs:470-508`。M28 集成测试见 `prototype/m2/crates/fasti-core/tests/m28_motivation_tests.rs:85-200`，autonomy 来源断言见 `prototype/m2/crates/fasti-autonomy/tests/autonomy_tests.rs:50-72`。M27 WorldBoundary 实体证据仍见 `prototype/m2/crates/fasti-core/src/world_boundary.rs:121-330` 和 `prototype/m2/crates/fasti-core/tests/world_boundary_tests.rs:7-173`；M25 soak 基线仍为 18,000 tick、5 次重启、1,077 次行动/学习更新、40 目标全完成、0 丢失/重复/故障，见 `prototype/m2/benchmarks/2026-12-03-m25-autonomy.md:11-13`、`:128-141`。

## 3. 顶层角色注册表

### 3.1 WorldBoundary｜✅ 实物（进程内确定性内存边界；WorldPort 已接线）

- 正本契约：`docs/architecture-design-spec.md:113`、`:151-156`、`:164`、`:174`；M1 世界边界契约：`prototype/m1/contracts/world-boundary.md:17-21`。
- 当前承载：独立 `WorldBoundary` 拥有输入/输出 `VecDeque`、接受/拒绝/淘汰计数：`prototype/m2/crates/fasti-core/src/world_boundary.rs:121-151`；外部输入经 `inject` 校验、生成世界事件并入队：`:153-173`；动作输出经 `accept_action` 校验、容量控制和 FIFO 淘汰：`:179-200`，动作信封预校验位于 `:202-212`；环境/他者/观察者协议编解码：`:13-118`、`:302-330`。
- Runtime 接线：Runtime 持有边界并在构造时装配：`prototype/m2/crates/fasti-core/src/runtime.rs:212-303`；新信封入口 `inject_world_envelope` 与边界准入/发布链路：`:1006-1029`；旧数值 `try_inject_world_event` 用 `WorldEventError` 区分边界错误与总线背压：`:46-50`、`:989-1004`；动作事件先做 WorldBoundary 信封预校验，再经沙箱前二次门控，获准后才入输出队列：`:1153-1182`、`:1857-1885`。ActionGate 首次授权仍保留。
- 已具备证据：有界外部输入队列、有界动作输出队列、环境/他者/观察者三类信封、协议版本、关联 ID、非法观察者/威胁/协议拒绝、畸形动作拒绝、FIFO 与输出淘汰；非法输入不进入内部总线和审计环，二次门控拒绝或无法识别的动作不进入输出队列。
- 仍未实现边界：
  1. 没有 socket、HTTP、硬件驱动、认证、加密或生产级 I/O 适配器；
  2. 内容仍是数值 token，不接收自然语言；语言控制留 M41；
  3. Other/Observer 仅是外部角色信封，不包含他者心智、关系历史或社会模型；
  4. 当前保持单写者、单进程内存模型，不支持多写者、多租户或网络服务。
- 测试口径：5 个 WorldBoundary 单元测试覆盖 FIFO、拒绝、容量和动作信封：`world_boundary.rs:331-472`；6 个集成测试覆盖 Runtime 信封、非法输入不进审计、旧 `try_*` API 边界错误不 panic、动作输出、畸形动作和静态依赖禁区：`tests/world_boundary_tests.rs:7-173`；二次门控拒绝不进输出队列由 `tests/m24_runtime_tests.rs:574-585` 锁定。
- 下一里程碑：真实外部适配器不在当前阶段；M29 先补 NeuralPlane 反射弧与调质，M35/M36 再做自我/他者语义。

### 3.2 SomaticState｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:114`、`:163`、`:83`。
- 当前承载：`SomaticState` / `SomaticSnapshot` 维护 energy、thermal、integrity、fatigue、sleep_pressure：`prototype/m2/crates/fasti-core/src/somatic.rs:2-17`、`:25-31`；快照复制五字段：`:46-54`；白名单范围校验和请求变更：`:56-67`。M26 抽出 `SomaticPort::snapshot/request_change`：`port_contracts.rs:72-82`、`:253-267`。
- 下游消费者：决策上下文目前只读取躯体 energy 做可用度门槛：`prototype/m2/crates/fasti-core/src/runtime.rs:1417-1420`；能量消耗/恢复：`runtime.rs:1031-1067`。M26 写者隔离测试只允许通过端口快照和请求变更访问：`contract_tests.rs:609-628`。
- 未实现边界：
  1. thermal、integrity、fatigue、sleep_pressure 除内部快照、范围校验和默认值外，未进入注意、决策、学习、行动或记忆巩固；
  2. 行动图式、当前动作/反射状态没有独立内感受快照；
  3. 缺每个变量的来源、更新规则、消费者和失效降级登记。
- 测试口径：保留字段必须能改变下游行为；无消费者字段降级为接口位；躯体状态不能被外部观察者直写。
- 下一里程碑：M30 躯体消费者回补/死字段降级。

### 3.3 NeuralPlane｜❌ 空白（NeuralPort 🔌 占位）

- 正本契约：`docs/architecture-design-spec.md:115`、`:164`、`:47`；M1 Python 神经平面证据：`prototype/m1/fasti_m1/neural_plane.py:13-19`、`:21-39`、`:48-61`、`:63-70`。
- 当前承载：Rust 只有有界通道与收发者：`prototype/m2/crates/fasti-core/src/bus.rs:7-12`、`:32-37`、`:66-77`；Runtime `pump_batch` 直接调用 `self.handle(event)`：`prototype/m2/crates/fasti-core/src/runtime.rs:1124-1135`。M26 只新增 `NeuralPort::publish/subscribe` 契约卡和内存假实现：`port_contracts.rs:84-94`、`:226-251`。
- 未实现边界：
  1. 无订阅注册表、handler 异常隔离层和 `neural.handler_failed` 审计；
  2. 无四类神经调质（多巴胺、5-羟色胺、去甲肾上腺素、乙酰胆碱）参数与广播；
  3. 无反射弧、唤醒模式、自主神经状态和显著性信号的独立神经平面契约；
  4. 快事件与慢变量仍缺明确语义隔离。
- 测试口径：单 handler 异常不阻断其他订阅者；调质只发布参数不发布心理内容；反射不经过高层决策；相同事件序列可重放。M26 占位测试只验证无操作内存假实现，不宣称订阅隔离或反射弧已落地：`contract_tests.rs:580-606`。
- 下一里程碑：M29 神经平面/反射/调质。

### 3.4 BrainRoles｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:116`、`:125-139`、`:150`、`:169`。
- 当前组合层证据：注意、评价、决策、行动门控有 Rust 代理；自我、他者、语言角色未落地。

| 子角色 | 当前状态 | 证据 | 未实现边界 |
| --- | --- | --- | --- |
| 知觉 | 🟡 | 世界事件进入 Runtime，Appraisal 抽取威胁/新颖性/相关性等线索 | 无多感觉表征、无感知通道边界 |
| 注意 | ✅ 代理 | `AttentionManager` 有焦点槽、队列、抢占、排队、降级、搁置和无进展见证：`prototype/m2/crates/fasti-core/src/attention.rs` | 注意未读躯体/内分泌慢变量和关系证据 |
| 记忆接口 | 🟡 | Runtime 暴露 recall/replay/restore/consolidate：`runtime.rs:720-865` | 语义、程序、关系记忆接口缺失 |
| 评价 | 🟡 | `Appraisal` 六维评价与有界显著性：`prototype/m2/crates/fasti-core/src/attention.rs` | 缺自我状态、他者信念、关系证据输入 |
| 决策 | ✅ 代理 | `DecisionEngine` 八账本、受限规划、Pareto/词典序仲裁：`prototype/m2/crates/fasti-core/src/decision.rs` | 候选生成主要依赖沙箱水位与当前目标，自我/关系证据未入账 |
| 行动门控 | ✅ 代理 | `ActionGate` 风险/可逆性放行：`prototype/m2/crates/fasti-core/src/action.rs:20-27`；沙箱执行前二次门控：`prototype/m2/crates/fasti-core/src/runtime.rs:1859-1864`；M26 `ActionPort::propose/authorize/execute` 只把执行位保留为 `Unavailable`：`port_contracts.rs:132-146`、`:310-330` | 权限、可逆性、风险等级仍偏简化；真实执行仍归沙箱/运行时二次门控 |
| 自我模型 | ❌ | 当前代码未发现独立自我模型、能力历史或身份修订结构；M26 `SelfSocialPort` 仅为无操作内存假实现：`port_contracts.rs:148-158`、`:344-363` | 能力、状态、连续性、可修订自我模型缺失 |
| 他者模型 | ❌ | 当前代码未发现他者信念、意图、声誉或关系历史结构；`SelfSocialPort` 查询返回 `available=false` 占位快照 | 他者心智与社会镜像未落地 |
| 语言控制 | ❌ | 当前无语言控制对象、意图信封或语言权限协议 | 待 M41，前置依赖边界、自我、他者和适配器 |

- 测试口径：角色可由同一实现承载，但契约不得合并到无法独立测试和替换；替换脑角色实现不改变端口契约。
- 下一里程碑：M26 端口契约先补齐，M35/M36 补自我/他者，M41 补语言控制。

### 3.5 EndocrinePlane｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:117`、`:165`、`:57-67`、`:87-92`。
- 当前承载：`EndocrineState` 有 HPA、HPT、Social 三通道快照、触发和按 tick 衰减：`prototype/m2/crates/fasti-core/src/endocrine.rs:2-13`、`:22-26`、`:39-45`、`:47-74`。M26 抽出 `EndocrinePort::snapshot/trigger/advance`：`port_contracts.rs:94-105`、`:287-305`。
- 未实现边界：
  1. HPT/Social 存值后未形成独立行为映射；
  2. 缺频道订阅、基线偏移事件、触发源/前后值/时间戳审计；
  3. 缺慢变量对注意、决策、学习、行动和记忆巩固的可观测改变；
  4. 未登记 HPG、完整昼夜轴接口位。
- 测试口径：慢变量有时间常数、上升/衰减/清除；不输出恐惧、愤怒、信任、爱等心理标签；单次事件不永久改写人格。M26 测试验证触发/衰减只发生在状态所有者内：`contract_tests.rs:609-628`。
- 下一里程碑：M31 内分泌行为映射 + 性格/价值慢参数占位。

### 3.6 MemoryHistory｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:118`、`:148`、`:166`。
- 当前承载：`MemoryRecord` 有 id、time_ns、kind、content、strength_bp：`prototype/m2/crates/fasti-core/src/memory.rs:5-11`；热记忆有写入、召回、重放、恢复、巩固：`memory.rs:41-66`、`:103-149`；Runtime 维护记忆端口和批量巩固：`runtime.rs:720-865`。M26 在契约表保留 `MemoryPort` 元数据，不推倒重建现有 `MemoryStorePort`：`port_contracts.rs:106-117`。
- 未实现边界：
  1. content 为 `u64`，不承载场景、语义、程序、关系等类别化内容；
  2. 缺关系历史、他者互动记录和身份连续性记忆；
  3. 巩固队列与适应性遗忘仍偏基础；
  4. 存储不能被其他模块直接访问的隔离测试已由 M26 静态引用检查固化，但语义分层和关系记忆仍缺。
- 测试口径：跨会话恢复、重复任务幂等、写入失败不污染热记忆；关系记忆不得泄漏为全局人格标签。M26 边界测试禁止注意/决策/行动叶子模块引用记忆存储实现：`contract_tests.rs:545-561`。
- 下一里程碑：M34 记忆分层。

### 3.7 Motivation｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:119`、`:149`、`:167`、`:305`。
- 当前承载：`MotivationState` 保留有界压力、自我打断和压力释放：`prototype/m2/crates/fasti-core/src/motivation.rs:268-310`；新增 `MotivationTrigger`、四区 `MotivationEvidenceSnapshot`、`MotivationPlanner`、目标请求和行动反馈修订结构：`motivation.rs:17-270`。`GoalOrigin` 新增 `IdleExploration=4` 且保留旧编码：`prototype/m2/crates/fasti-core/src/goal.rs:31-53`；`InternalDrive + evidence=0` 会返回 `GoalError::InvalidEvidence`：`goal.rs:254-256`、`:616`。MotivationPort 现包含压力释放、`plan_goal` 和 `revise_goal_from_outcome`：`prototype/m2/crates/fasti-core/src/port_contracts.rs:287-316`。
- 下游消费者：Runtime 新增 `propose_motivation_goal` 组合根并发出 GoalTransition/压力释放审计：`prototype/m2/crates/fasti-core/src/runtime.rs:585-617`；真实沙箱 `AdvanceGoal` 资源不足时在同一 GoalLedger 副本内生成 ActionOutcome Resource 后续目标：`runtime.rs:2044-2160`。autonomy harness 只组装 `MotivationGoalRequest`，不再本地拼 `GoalDraft`：`prototype/m2/crates/fasti-autonomy/src/lib.rs:470-508`。
- 未实现边界：
  1. 当前依据只包含 Resource/Threat/Uncertainty/Maintenance 四区水位和真实沙箱反馈，不含记忆证据、关系事件证据或价值承诺；
  2. 持久价值账本、长期承诺权衡和完整压力释放策略仍未落地，当前仅在安全目标承接威胁压力时做确定性释放；
  3. `IdleExploration` 是验收 harness 的非内生空闲来源，不等同于好奇心、兴趣或人格化偏好。
- 测试口径：11 项动机单元/端口测试覆盖压力释放、四类阈值、依据编解码、零依据拒绝、成功不伪造后续目标和已有 Resource 目标去重；4 项 Runtime/文件存储集成测试覆盖内部驱动依据、IdleExploration、ActionOutcome 后续目标和 code=4 恢复：`prototype/m2/crates/fasti-core/tests/m28_motivation_tests.rs:85-165`。autonomy soak 报告单独统计 IdleExploration/InternalDrive 来源并断言空闲兜底不计入内部驱动：`prototype/m2/crates/fasti-autonomy/tests/autonomy_tests.rs:50-72`。
- 下一里程碑：M29 NeuralPlane 订阅隔离、反射弧和调质；持久价值账本/承诺随后续动机里程碑继续补齐。

### 3.8 Maintenance｜✅ 实物

- 正本契约：`docs/architecture-design-spec.md:120`、`:166`。
- 当前承载：维护任务 ID、幂等批量巩固、文件 journal、崩溃续跑、独立 worker、监督器和运维接口已落地；证据见正本 M9–M20 变更记录：`docs/architecture-design-spec.md:264-286`。
- 代码锚点：worker 打开后自动续跑 pending：`prototype/m2/crates/fasti-maintenance/src/lib.rs:32-50`；监督器配置、健康探测、退出重启和退避：`prototype/m2/crates/fasti-maintenance/src/supervisor.rs:15-50`。
- 未实现边界：文件端口不是生产级持久化；当前单写者，不提供多写者锁、fencing、网络服务、认证、加密、多租户隔离或断电级持久化承诺。
- 测试口径：重复/更小任务 ID 不重复增强；崩溃后 pending 可续跑；监督器异常可恢复；维护队列不能被普通业务消息跳过。
- 下一里程碑：M39 持久化/崩溃/资源门槛加固。

### 3.9 AuditObserver｜✅ 实物

- 正本契约：`docs/architecture-design-spec.md:121`、`:152`、`:170`、`:172`。
- 当前承载：有界审计环 `AuditRing`：`prototype/m2/crates/fasti-core/src/audit.rs:6-24`、`:26-36`；Runtime 发布世界事件、决策、行动、学习、故障和 trace hash 事件；M25 故障注入测试验证记忆故障被审计且闭环继续：`prototype/m2/crates/fasti-autonomy/tests/autonomy_tests.rs:97-109`。M26 抽出 `AuditPort::record/query`：`port_contracts.rs:160-170`、`:365-378`。
- 未实现边界：审计只读隔离需要在端口契约和架构测试中继续固化；审计报告与长期版本链、身份连续性证据仍待后续阶段补齐。
- 测试口径：审计观察面不能写入任何运行时状态，也不进入决策调用链。M26 静态检查和只读视图测试：`contract_tests.rs:564-577`、`:631-637`。
- 下一里程碑：随各里程碑补事件 schema 和回放证据；M43 补身份连续性版本链。

## 4. 第一版“最小个体”门槛状态

正本门槛：`docs/architecture-design-spec.md:312-319`。本表只登记工程证据；门槛 8 是长期共处观察项，不由代码测试单独宣称完成。

| # | 门槛 | 当前状态 | 工程证据 | 剩余缺口 |
| --- | --- | --- | --- | --- |
| 1 | 无用户特权节点，外部角色只是他者/观察者 | ✅（工程信封门槛） | `GoalOrigin` 无 User 变体且空闲探索独立为 `IdleExploration`：`goal.rs:31-53`；WorldBoundary 仅定义 Environment/Other/Observer：`world_boundary.rs:13-68` | 只证明外部角色信封和无特权节点成立；他者心智、关系历史和长期共处接受仍未落地 |
| 2 | 大脑部件角色全部有承载位置，关键角色不被黑箱吞并 | 🟡 | 注意、评价、决策、行动门控有代理 | 自我、他者、语言角色空白；完整脑角色清单需在 M26 端口表逐项复核 |
| 3 | 神经具备感觉、行动、反射、自主调节、内感受和行动图式闭环 | ❌ | 沙箱动作与决策闭环存在 | NeuralPlane、反射弧、自主神经状态、四类调质、行动图式缺失 |
| 4 | HPA、HPT、社会通道具备慢变量、反馈、清除和审计 | 🟡 | 三通道触发、衰减和快照存在：`endocrine.rs:39-74` | 行为反馈、订阅、基线偏移、审计和 HPT/Social 行为映射缺失 |
| 5 | 躯体/调制状态能改变注意、决策、学习、行动和记忆巩固 | 🟡 | 躯体 energy 进入决策可用度：`runtime.rs:1417-1420` | 其余躯体字段和内分泌慢变量缺下游消费者 |
| 6 | 跨会话连续记忆、持久目标、可修订自我模型 | 🟡 | 记忆/目标/学习可跨会话恢复；M28 目标提议带依据快照，ActionOutcome 可在同事务修订/续接目标，`IdleExploration=4` 已通过文件存储恢复 | 自我模型与可修订身份结构缺失；持久价值账本、长期承诺、记忆/关系证据不足 |
| 7 | 能与其他个体形成关系历史，关系历史反过来改变行为 | ❌ | 决策账本有关系字段代理 | 他者模型、关系历史和关系反馈行为链路空白 |
| 8 | 长期共处中人类逐渐把它当作“一个谁” | 观察项 | 暂无工程可宣称证据 | M44 起长期共处观察；代码里程碑不得提前宣称完成 |

## 5. 当前阶段回查结论

### 5.1 没有走反的方向

- 没有接大模型、自然语言、网络服务、真实机器人、多智能体、多写者或多租户；当前核心仍是确定性内存假实现和文件假端口。
- 运行时没有 `User` 特权目标来源；定时器只负责唤醒和注入环境事件，不直接生成目标。
- 空闲轮转探索明确标记为非内生 `IdleExploration`；`InternalDrive` 目标必须携带非零驱动依据，ActionOutcome 后续目标只由真实沙箱反馈触发。
- 行动、学习、目标完成、重启恢复、确定性 trace 和故障审计已有可运行链路。

### 5.2 已确认偏离/缺口

1. WorldBoundary 已独立，但当前只有进程内内存信封和队列，尚无网络、硬件、自然语言或认证适配器。
2. 兜底轮转目标被标为 `InternalDrive`，内生动机依据审计不足。
3. M1 的神经订阅隔离、反射弧和四类调质未迁移到 Rust。
4. 躯体 thermal/integrity/fatigue/sleep_pressure 无下游消费者。
5. 记忆内容为 `u64`，缺多层语义、程序和关系历史。
6. 探索/能力目标缺专属动作和学习桶。
7. 自我模型、他者模型、关系历史和语言控制面尚未落地。

### 5.3 对“完整的人”的当前口径

按正本定义，当前产物是**确定性工程骨架和最小个体前阶段**，不能称为完整的人，也不能宣称自我、人格或长期社会接受已经形成。后续即使达到 M38 最小个体工程门槛，也只是满足工程结构门槛；门槛 8 必须来自长期共处观察，不能由代码测试、模型语气或里程碑数量替代。

## 6. 后续每阶段回查清单

每个里程碑收口时，按以下顺序回查：

1. 对照正本条款核对新增角色、端口、状态写者和消费者。
2. 更新本表对应行：状态、证据 `file:line`、测试、未实现边界、最近里程碑。
3. 跑通 verify/测试/基准；记录测试数、跳过数、延迟分位数、资源上界和故障注入结果。
4. 检查是否引入用户特权节点、外部文本冒充动机、模型黑箱吞角色、无消费者死字段或直写内部状态。
5. 更新正本 changelog、README/运维手册必要段落和未实现边界清单。
