# 组件注册表（component-registry.md）

- 基线日期：2026-12-05
- 前置基线：`9d9b499`（M46 适配器接入契约与失败隔离收口 HEAD）；M47 可追溯矩阵与 A3 稳定 trace hash 的代码与文档提交另见 Git 记录
- 对应正本：`docs/architecture-design-spec.md`（v0.56；v0.56 完成 M47 外部评审与可追溯矩阵（131 行 / 12 卷、状态 × 证据两轴、CI 独立重算与指针校验、A3 `trace_hash_v2` + `trace_hash_version`），组件计数与门槛口径不变；v0.55 完成 M46 真实感知/行动适配器（接入契约与失败隔离：动作三闸补齐权限维度、`adapter.rs` 契约与 `AdapterSlot`、Runtime 外部闸门先于内部提交、`KIND_ADAPTER_*` 51–53、静态守卫拦下 SDK 措辞），组件计数与门槛口径不变；v0.54 完成 M45 运维与部署加固（只读状态入口、备份恢复 SOP 与演练、磁盘与权限故障注入、日志与 OS 限额兜底、M39 遗留登记），组件计数与门槛口径不变；v0.53 吸收第五轮外部评审并立项创造者侧自我约束条款 `SPEC-CREATOR-01` 至 `SPEC-CREATOR-05`、路线图新增 M48 与 M48.1；v0.52 补 M44 周期衰减、跨会话恢复差异封闭原因码、关系引用作用域化、身份 scope 跳变检测、关系对照独立 trace hash 与 `SPEC-REL-01` 至 `SPEC-REL-04`、`SPEC-OBS-01`；跨卷引用优先使用稳定条款 ID）
- 性质：本注册表是**角色/契约/能力覆盖表**，不是脑区一一解剖映射表；一个角色可由组件、协议、字段或虚拟角色承载（正本 `:37`）。
- 验收读数：每个里程碑收口必须同时更新本表对应行，并跑通 verify/测试/基准；CI、soak、trace hash 只作为承载证据，不单独抬高角色完整度。

## 1. 状态定义

| 状态 | 定义 | 升级条件 |
| --- | --- | --- |
| ✅ 实物 | 有明确契约或权威写者、真实下游消费者、测试/基准证据，不只是快照存值或枚举占位 | 证据到 `file:line`，且下游闭环可演示 |
| 🟡 代理/部分 | 已有工程载体、字段、枚举或代理逻辑，但语义闭环不完整；只有部分字段进入下游，或缺关系/自我/语言等角色 | 补齐输入来源、行为消费者、失败语义和测试 |
| 🔌 占位/接口位 | 契约边界保留，当前无真实消费者；不得计入实物承载 | 未来消费者、来源、规则、失效降级明确后接线；否则保持接口位 |
| ❌ 空白 | 无独立承载位，或当前实现绕过正本边界直接耦合 | 新增端口、模块边界和隔离测试 |

> 计数纪律：行状态以本表入库证据为准；不允许把“有字段/有枚举”直接升为 ✅，也不允许把代理实现说成完整语义承载。

## 2. 基线计数（M44 收口后；v0.52 长期关系可观测性口径）

| 状态 | 数量 | 角色 |
| --- | ---: | --- |
| ✅ 实物 | 3 | Maintenance、AuditObserver、WorldBoundary（当前限定为进程内确定性内存边界） |
| 🟡 代理/部分 | 6 | SomaticState、NeuralPlane、BrainRoles（含 M35 最小自我快照、M36 他者派生视图与 M37 社会镜映修订层子角色）、EndocrinePlane、MemoryHistory、Motivation |
| ❌ 空白 | 0 | 本表统计范围仅限 M26–M38 最小脑角色/内部角色；最小角色均已有工程载体或契约位，但多数仍是代理/部分承载。语言控制是独立控制面，不在本计数表内，M41 后在下文 3.12 标为 🟡，不得据此宣称全系统无空白或真实语言理解已完成 |
| 🔌 行级占位 | 1 | SelfSocialPort 外部他者/关系适配器仍为占位；Runtime 内部已由 M36 `OtherModel` 承载身份/关系证据、M37 `SocialMirrorModel` 承载候选修订与回滚，不代表外部社交端口、关系传记或完整社会认知已落地 |

M38 Linux 工程硬化：Rust 1.100.1 全量 `verify.sh` 共 403 项 workspace 测试通过；PR CI 固化 fmt/check/test/build 与 `scripts/ci-smoke.sh`，Release Gate 固化 `scripts/verify.sh`、1800 秒 realtime soak、18000 tick 无睡眠 deterministic replay 与 artifact 归档。M38.4 多会话集成测试位于 `prototype/m2/crates/fasti-core/tests/m38_integration_tests.rs:157-327`；M38.2 活性/模型 fault 报告位于 `prototype/m2/crates/fasti-autonomy/src/lib.rs:95-120`、`:500-539`、`:774-789`；M38.3 调度 backlog 校正位于 `prototype/m2/crates/fasti-core/src/scheduler.rs:44-109`；M38.6 证据脚本位于 `prototype/m2/scripts/soak.sh` 和 `.github/workflows/release-gate.yml:40-56`。

计数维持 3 ✅、6 🟡、0 ❌、1 🔌 不变。M38 增强的是报告字段、lane 分派、集成脚本、CI、长稳与证据归档，不是新脑角色，也没有把语言控制、外部社交适配器、自传版本链、身份核心或长期关系行为补齐；因此 BrainRoles、MemoryHistory 等既有 🟡 角色不得因 CI/soak 通过而升 ✅。活性、fault、stalled window、tick overrun、trace hash、manifest 和 SHA-256 都是工程观测/证据字段，不解释为情绪、人格、信任排名、自我意识或生物机制。

M40 L6 工程契约收口：端口注册表新增 Placeholder、ReadOnly、L6 时间尺度的 `ModelPort`，端口总数由 9 锁为 10，Placeholder 端口列表为 `SelfSocialPort` 与 `ModelPort`；但 ModelPort 是能力适配器，不是脑角色、外部他者、关系传记或语言控制角色，因此本角色计数仍维持 3 ✅、6 🟡、0 ❌、1 🔌。M40 只落地版本化只读快照、有界内存 ProposalEnvelope、逻辑熔断、静态禁写和双 Runtime 重放；434 项 workspace 测试、0 失败、0 忽略，M40.5 CI run `47295760493` success。候选、置信度、弃权、故障码和熔断只属于工程遥测/协议证据，不证明人格、自我意识、读心、信任排名、身份核心、真实情绪或生物机制；语言控制仍 ❌，SelfSocialPort 仍 🔌，M41 才处理自然语言控制面。

M41 封闭语言控制协议收口：语言控制作为**独立控制面**从 ❌ 升为 🟡，但脑角色主计数仍维持 3 ✅、6 🟡、0 ❌、1 🔌：新增的是 ModelPort 能力面上的语言数据信封、确定性脚本解释器、易失会话、numeric audit 和 M40 候选接线，不是第 11 个端口，也不是新脑角色。M41.5 后 471 项 workspace 测试、0 失败、0 忽略，CI run `47311118764` success；卷 8 八问已有封闭字段、错误码、日志 disposition 和测试证据。该 🟡 仅代表封闭协议/脚本解释器部分承载：不接真实 LLM，不做自由文本生成，不证明通用自然语言理解、真实提示注入完全防护、人格、自我意识、读心、身份核心、生物机制或门槛 8；ModelPort 仍 🔌，SelfSocialPort 仍 🔌。

M42a 稳定 provenance 收口：MemoryHistory 仍维持 🟡，脑角色主计数仍为 3 ✅、6 🟡、0 ❌、1 🔌。新增的是 Memory V4 journal、legacy 迁移备份、Runtime-only Memory promotion、六类有界先验、终端处置、rollback tombstone 和纯整数来源卫生指标，不是新脑角色、身份核心或成长曲线。M42a.6 后 workspace 共 506 项测试、0 失败、0 忽略，CI run `47335941729` success，trace hash `10618009838705198424` 保持；Goal/Learning 仍为 V1，Goal/Action/SelfRevision promotion 未开放。V4 与 hygiene 只证明工程来源链、故障闭合、审计和重放，不证明人格、自我意识、身份核心、真实成长、生物机制或门槛 8。

M42b 成长与矫正台账收口：脑角色主计数仍为 3 ✅、6 🟡、0 ❌、1 🔌，端口总数仍为 10。新增的是纯内存工程能力域/矫正事件/观察样本台账、生命周期白名单、快慢通道门控、分域可塑性软窗口、复发/迁移/版本重检计数和只读 Runtime 证据引用视图，不是新决策中枢、新脑角色、价值账本或身份连续体。M42b.6 后 fasti-core lib 292 项、workspace 共 536 项测试、0 失败、0 忽略，CI run `47350655252` success，trace hash `10618009838705198424` 保持；Goal/Learning 仍为 V1，IdentitySlot 未开放。样本计数、状态码和引用只证明工程矫正制度可审计、可重放、可回滚，不证明成熟度、人格、自我意识、身份核心、真实成长、价值所有权、生物机制或门槛 8。

M42c 成长注册表持久重放收口：脑角色主计数仍为 3 ✅、6 🟡、0 ❌、1 🔌，端口总数仍为 10。新增的是同一 `memory.fasti` 内的 R/G/S 纯数值事件流水、启动确定性重建、Runtime crate 内权威写入窄门、存储失败内存快照回滚和 File/InMemory/Faulting 故障语义，不是新脑角色、第四主状态文件、新决策中枢、价值账本或身份连续体。M42c.4 后 fasti-core lib 299 项、workspace 共 547 项测试、0 失败、0 忽略，trace hash `10618009838705198424` 保持；远端 CI run `47363871072` 同 SHA 重跑后 success。Goal/Learning 仍为 V1，IdentitySlot、生产 loop 自动候选写入和 compact/淘汰规则未开放。R/G/S 流水只证明工程事件可跨重启重放、审计和回滚，不证明成熟度、人格、自我意识、身份连续性、价值所有权、真实技能毕业、生物机制或门槛 8。

M43 身份与价值所有权收口：脑角色主计数仍为 3 ✅、6 🟡、0 ❌、1 🔌，端口总数仍为 10。新增的是身份价值纯领域注册表、认领/冲突/异议/复审/退出状态机、自传数值版本链、换模型迁移重检账本、同一 `memory.fasti` 内的 IV/IE/IC/IN/IT 纯数值行、Runtime crate 内七个权威窄门和稳定认领价值的封顶只读决策提示，不是新脑角色、第四主状态文件、新决策中枢或身份连续体。M43.7 后 fasti-core lib 381 项、workspace 共 653 项测试、0 失败、0 忽略，trace hash `10618009838705198424` 保持；M43.1–M43.7 七次远端 CI run 全部 success。Goal/Learning 仍为 V1，Growth `IdentitySlot` 仍返回 `InvalidImpact`。动态长期目标权重未完整成立，身份写入不进入数值审计，决策 scope 只覆盖 `SandboxDomain`/`SocialContext`。身份治理只证明工程数据对象、协议、日志、回滚点和重放路径可治理，不证明人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、真实文化理解、生物机制或门槛 8。

M44 长期关系可观测性收口：脑角色主计数仍为 3 ✅、6 🟡、0 ❌、1 🔌，端口总数仍为 10。新增的是关系衰减按陈旧周期计次的幂等口径、跨会话关系恢复差异的只读封闭归因、决策关系引用按当前交互对象作用域化、重启前后身份 scope 跳变的只读封闭归因，以及独立于主门禁的四关系条件对照脚本与静态/动态双证的关系数据无泄漏边界，不是新脑角色、第四主状态文件、新持久字段、新决策中枢或关系能力。M44.5 后 fasti-core lib 431 项、workspace 共 742 项测试、0 失败、0 忽略，ci-smoke trace hash `10618009838705198424` 未漂移，关系对照独立 trace hash `3837772919514919279` 两次一致；M44.1–M44.5 与两个 CI wall-clock 插入工单共 15 个远端 CI run 全部 success。Goal/Learning 仍为 V1，`ci-smoke.sh` 与 `ci.yml` 未改，关系对照脚本不在任何 CI 工作流内。实测最终行动种类在四个关系条件下未变，关系对照不在 tick 端到端层面，跨会话恢复不逐位相等，社会镜映持久化与外部长期观察实现均未落地；关系权重、关系账本与对照差异只证明工程可观测性，不证明关系能力、信任、依恋、亲密关系、人格、情感、门槛 7 或门槛 8。

## 3. 顶层角色注册表

### 3.1 WorldBoundary｜✅ 实物（进程内确定性内存边界；WorldPort 已接线）

- 正本契约：`docs/architecture-design-spec.md:113`、`:151-156`、`:164`、`:174`；M1 世界边界契约：`prototype/m1/contracts/world-boundary.md:17-21`。
- 当前承载：独立 `WorldBoundary` 拥有输入/输出 `VecDeque`、接受/拒绝/淘汰计数：`prototype/m2/crates/fasti-core/src/world_boundary.rs:121-151`；外部输入经 `inject` 校验、生成世界事件并入队：`:153-173`；动作输出经 `accept_action` 校验、容量控制和 FIFO 淘汰：`:179-200`，动作信封预校验位于 `:202-212`；环境/他者/观察者协议编解码：`:13-118`、`:302-330`。
- Runtime 接线：Runtime 持有边界并在构造时装配：`prototype/m2/crates/fasti-core/src/runtime.rs:212-303`；新信封入口 `inject_world_envelope` 与边界准入/发布链路：`:1006-1029`；旧数值 `try_inject_world_event` 用 `WorldEventError` 区分边界错误与总线背压：`:46-50`、`:989-1004`；动作事件先做 WorldBoundary 信封预校验，再经沙箱前二次门控，获准后才入输出队列：`:1153-1182`、`:1857-1885`。ActionGate 首次授权仍保留。
- 已具备证据：有界外部输入队列、有界动作输出队列、环境/他者/观察者三类信封、协议版本、关联 ID、非法观察者/威胁/协议拒绝、畸形动作拒绝、FIFO 与输出淘汰；非法输入不进入内部总线和审计环，二次门控拒绝或无法识别的动作不进入输出队列。
- 仍未实现边界：
  1. 没有 socket、HTTP、硬件驱动、认证、加密或生产级 I/O 适配器；
  2. WorldBoundary 内容仍是数值 token，不直接接收自然语言；M41 的有界语言文本走独立语言控制会话，不经 WorldBoundary 获得执行授权；
  3. Other/Observer 仅是外部角色信封，不包含他者心智、关系历史或社会模型；
  4. 当前保持单写者、单进程内存模型，不支持多写者、多租户或网络服务。
- 测试口径：5 个 WorldBoundary 单元测试覆盖 FIFO、拒绝、容量和动作信封：`world_boundary.rs:331-472`；6 个集成测试覆盖 Runtime 信封、非法输入不进审计、旧 `try_*` API 边界错误不 panic、动作输出、畸形动作和静态依赖禁区：`tests/world_boundary_tests.rs:7-173`；二次门控拒绝不进输出队列由 `tests/m24_runtime_tests.rs:574-585` 锁定。
- 下一里程碑：真实外部适配器不在当前阶段；M32 处理动作-目标-学习对齐，M35/M36 再做自我/他者语义。

### 3.2 SomaticState｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:71-87`、`:116`、`:147`。
- 当前承载：`SomaticState` / `SomaticSnapshot` 维护 energy、integrity、fatigue、sleep_pressure 以及 M29 的 current_action/reflex_state/reflex_updated_ns，不再保存 thermal 活动值：`prototype/m2/crates/fasti-core/src/somatic.rs:16-30`。`SomaticRegulationSnapshot` 把疲劳、睡眠压力和完整性映射为 `[0,10000] bp` 纯值：`:26-30`、`:183-197`。动作负载、损伤、修复和睡眠调节均由 SomaticState 自身验证并饱和截断：`:138-181`。
- 来源和消费者：
  1. Energy 来源是沙箱动作能耗、外部受控慢路径和 M33 Sleep 内部有界恢复；消费者是 DecisionEngine 既有能量可用度门槛和 30% 低能量睡眠保护。
  2. Integrity 来源是沙箱执行错误、`success=false` 结果和成功 Maintain 修复；低完整性拒绝风险 ≥0.2 的高层候选并提高 Maintain 权重，证据见 `runtime.rs:2261-2265`、`:2518-2524` 与 `decision.rs:640-648`、`:940-952`。
  3. Fatigue 来源是成功动作的固定基础负载加能耗增量；Attention 最多折减 2500 bp 显著性，Decision 在 7000 bp 起抑制高层 AdvanceGoal，证据见 `somatic.rs:138-145`、`attention.rs:341-355`、`decision.rs:14-19`。
  4. Sleep Pressure 来源是空 ProgressWitness 和高维护债 tick；达到 8000 bp 打开 Attention 睡眠窗并触发 Runtime 睡眠调节。M33 后，Attention/Decision Sleep 统一在 Runtime 内清零压力、恢复疲劳和最多 25 个百分点 energy，并联动 Sandbox Resource 有界恢复，证据见 `prototype/m2/crates/fasti-core/src/runtime.rs`、`somatic.rs` 和 `tests/m33_resource_recovery_tests.rs`。
- Thermal 降级：`SomaticField::Thermal` 仅保留未来适配器枚举位；活动状态面不存伪温度，`request_change` 返回 `SomaticError::UnsupportedField`，SomaticPort 映射为 `PortError::Unavailable`：`somatic.rs:104-115`、`port_contracts.rs:247-251`。
- M33 自持边界：Sleep 恢复是确定性账本调节，不新增食物、消化系统、电池硬件、真实昼夜节律、主观困意或睡眠体验；Somatic 热状态仍不写文件，进程重启后由组合根固定重建。
- 持久化口径（M39.5 冻结，对应正本 `SPEC-PERSIST-01`）：沙箱四区与躯体热状态不持久化、不进任何磁盘 DTO，重启由组合根固定重建（沙箱回初始水位、躯体回初始值、沙箱本地 `outcome_id` 从 1 开始）；重启前后行为不连续是设计选择而不是缺陷，跨会话连续性只由 `memory.fasti`、`goals.fasti`、`learning.fasti` 三账本水位承担。静态边界证据：`prototype/m2/crates/fasti-core/tests/m39_boundary_tests.rs` 断言 `sandbox.rs` 与 `somatic.rs` 不含写文件 API、状态文件名字面量或存储端口实现；行为证据：`tests/m24_runtime_tests.rs` 的 `learning_restores_across_sessions_while_sandbox_restarts_from_one` 与 M39.4 真实子进程 SIGKILL drill。
- 未实现边界：
  1. 没有真实体温、CPU/设备热代理、电池硬件、疼痛/困意等主观体验或生物物理代谢仿真；
  2. 疲劳/睡眠/完整性是确定性工程阈值；M31 已让 HPT 缩放动作疲劳、睡眠恢复和学习 EMA，但疲劳本身仍不直接改写记忆 DTO；
  3. SomaticPort 仍保持 `PortStatus::Partial`，因为完整躯体面还包括未来真实传感器和行动图式扩展。
- 测试口径：7 个 somatic 单元测试、3 个相关 Decision 单元测试、5 个 M30 Runtime 集成测试和 5 个 M33 资源恢复集成测试，锁定热状态不可用、负载饱和、损伤/修复、睡眠调节、能量有界饱和、低能量睡眠仲裁、注意 Shelve、高层保护、反射旁路、无沙箱边界、故障回滚重试和双 Runtime 重放：`prototype/m2/crates/fasti-core/src/somatic.rs`、`decision.rs`、`tests/m30_somatic_tests.rs`、`tests/m33_resource_recovery_tests.rs`。
- 下一里程碑：M31 已完成 HPT 对疲劳/恢复速率的参数联动；在真实传感器或可验证热代理落地前，不得恢复伪 thermal 数值。

### 3.3 NeuralPlane｜🟡 代理/部分（NeuralPort 当前确定性 L1 契约已 Implemented）

- 正本契约：`docs/architecture-design-spec.md:115`、`:164`、`:41-55`；M1 Python 神经平面参考：`prototype/m1/fasti_m1/neural_plane.py:13-19`、`:21-39`、`:48-61`、`:63-70`。
- 当前承载：新增独立 `neural.rs`，常量冻结 64 个订阅者、64 封邮箱、5000 bp 基线、5000 bp 显著性阈值、8000 bp 反射阈值和四类调质/自主神经反射值：`prototype/m2/crates/fasti-core/src/neural.rs:17-31`。`NeuralPlane` 持有订阅注册表、有界 `VecDeque` 邮箱、四类调质、交感/副交感/唤醒、fault 计数、显著性和反射计数：`:188-223`。
- 已具备证据：
  1. `subscribe`/`publish` 按事件 kind 隔离，非法 kind/source 返回 `PortError::InvalidInput`：`neural.rs:225-288`；
  2. handler 显式故障和邮箱满生成 `NeuralFault`，其他健康订阅者继续收信，Runtime 将 fault 转成 `KIND_NEURAL_HANDLER_FAULT` 审计：`neural.rs:251-288`、`runtime.rs:474-493`；
  3. `observe_salience`、`trigger_reflex` 和 `advance` 提供显著性、固定反射裁决和确定性回基线衰减：`neural.rs:336-410`；
  4. Runtime 在高威胁世界事件上先调用 NeuralPlane，触发后跳过 `DecisionEngine`，但动作仍入既有 ActionGate、沙箱和 WorldBoundary 链路：`runtime.rs:1959-1985`、`:1909-1957`；
  5. SomaticState 通过唯一写者方法保存 `current_action/reflex_state/reflex_updated_ns`，不拥有反射判断：`somatic.rs:8-10`、`:90-105`。
- 仍未实现边界：
  1. 四类调质仍是工程数值广播，尚未接入注意排序、决策权重、学习率或记忆巩固；
  2. 没有生物物理神经元、离子通道、递质分子或真实自主神经节律仿真；
  3. 肠神经最低代理、更完整内感受消费者和神经慢变量长期基线偏移尚未落地；
  4. NeuralPlane 不持有长期记忆、关系历史、价值账本、自我模型或人格，也不接网络、线程、异步 worker 或磁盘。
- 测试口径：7 个 neural 单元测试覆盖 kind 隔离、故障隔离、邮箱满、非法输入、调质边界、反射阈值/状态和衰减；6 个 M29 集成测试覆盖 Runtime 反射短路、沙箱门控、低威胁高层路径、fault/背压、确定性重放和静态依赖禁区：`neural.rs:438-591`、`tests/m29_neural_tests.rs:18-201`。契约测试确认脑角色行级占位仍只有 SelfSocialPort；M40 新增的 Placeholder `ModelPort` 是 L6 能力端口，不计入脑角色占位：`tests/contract_tests.rs`、`tests/m40_model_port_tests.rs`。
- 下一里程碑：M31 已完成内分泌慢变量的行为消费者；M29 四类神经调质本身仍未接入注意/决策权重，后续需单独补齐，且不得宣称为情绪或人格。

### 3.4 BrainRoles｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:116`、`:125-139`、`:150`、`:169`。
- 当前组合层证据：注意、评价、决策、行动门控、最小自我快照、内部他者派生视图、社会镜映修订层和封闭语言控制协议有 Rust 代理；其中语言控制仅为脚本/白名单口径的 🟡 部分承载，真实自然语言理解未落地。

| 子角色 | 当前状态 | 证据 | 未实现边界 |
| --- | --- | --- | --- |
| 知觉 | 🟡 | 世界事件进入 Runtime，Appraisal 抽取威胁/新颖性/相关性等线索 | 无多感觉表征、无感知通道边界 |
| 注意 | ✅ 代理 | `AttentionManager` 有焦点槽、队列、抢占、排队、降级、搁置、无进展见证、M30 疲劳/睡眠压力输入，以及 M31 HPA 威胁偏置和 HPT 唤醒偏置：`prototype/m2/crates/fasti-core/src/attention.rs` | 尚无关系证据；所有折减/偏置都是 bp 工程参数，不是主观困意或心理标签 |
| 记忆接口 | 🟡 | Runtime 暴露 recall(kind)、recall_by_evidence、recall_relation、replay/restore/consolidate；M34 已有 Episodic/Semantic/Procedural/Relational 四类 u64 token 记录和证据/父事件/关系键索引：`memory.rs:6-69`、`:198-249`；M35 自我经验引用只读取这些账本证据编号，不复制正文或强度；M36 从 Relational 记录重建他者身份与证据引用，但 Relational 本身仍是事实证据账本 | 缺完整语义理解、程序技能迁移、关系反馈行为、跨进程自传连续性和遗忘策略；Relational 不复制为他者推断正文，也不形成信任/亲近标签 |
| 评价 | 🟡 | `Appraisal` 六维评价与有界显著性：`prototype/m2/crates/fasti-core/src/attention.rs` | 缺自我状态、他者信念、关系证据输入 |
| 决策 | ✅ 代理 | `DecisionEngine` 八账本、受限规划、Pareto/词典序仲裁，读取能量/疲劳/睡眠/完整性 bp 做躯体保护，并在 M31 读取 HPA/Social bp 收紧高层风险阈值；M32 集中维护 GoalKind—ActionKind 兼容表、`UnsupportedGoalAction` 拒绝原因和 Capability 主账本；M33 在能量低于 30% 时让 Sleep 获得维护价值并以 `SomaticProtection` 拒绝高层世界动作；M36 `DecisionContext` 携带有界 `OtherRelationshipRef`，关系权重只进入 `Observe` / `RequestConfirmation` 澄清或信息类候选；M37 增加一条活跃社会镜映只读引用，但引擎不消费它调整收益或门控：`prototype/m2/crates/fasti-core/src/decision.rs` | 候选生成仍不包含自我事实快照；社会镜映和关系权重不能放宽威胁处置或行动门控；Social 只做保守阈值，不形成关系放宽；Capability 只是 AdvanceGoal 工程练习分桶，不是技能树或人格成长；Decision 不直接写 SomaticState，低能量门控不阻断 M29 反射 |
| 行动门控 | ✅ 代理 | `ActionGate` 风险/可逆性放行：`prototype/m2/crates/fasti-core/src/action.rs:20-27`；Runtime 在沙箱前拒绝非世界动作、校验所有 goal-linked 动作必须指向 Active 目标，沙箱再校验动作—目标配对：`prototype/m2/crates/fasti-core/src/runtime.rs`、`sandbox.rs`；M26 `ActionPort::propose/authorize/execute` 只把执行位保留为 `Unavailable`：`port_contracts.rs:132-146`、`:310-330` | 权限、可逆性、风险等级仍偏简化；真实执行仍归沙箱/运行时二次门控 |
| 自我模型 | 🟡 | M35 新增内部 `SelfModel` 与只读 `SelfModelSnapshot`：Runtime 是唯一写入口，快照含当前动作、Active/Suspended goal 引用、LearningLedger 能力情境引用、Episodic/Procedural 经验引用、连续性/修订版本、原因码、证据 ID 和父事件；`self_model.rs:65-89`、`runtime.rs:406-425`、`:1772-1812` | 尚无自传离线汇编、身份核心保护、跨进程修订日志、自我校准权重；快照不进入决策价值账本，不输出人格/情绪/自尊/身份核心结论 |
| 他者模型 | 🟡 | M36 新增内部 `OtherModel` 与只读 `OtherModelSnapshot`：Runtime 是唯一写入口，按稳定 `relation_key` 归并 Other 行为证据、Observation 假设、支持/反例计数、置信度和关系权重；`other_model.rs:6-114`、`:168-337`；Runtime 暴露 `other_model_snapshot/query_other_model/record_other_counter`，重建从 Relational 记忆取证据：`runtime.rs:432-495`、`:1858-1906`；事件码 `MODULE_OTHER=16`、`KIND_OTHER_MODEL_UPDATED=44`、`KIND_OTHER_MODEL_QUERIED=45`：`event.rs:18`、`:63-64` | 只有 Behavior/Observation 落地；Belief/Desire/Intention/Emotion 为空假设槽位，反例修订不持久化到 Relational，外部 `SelfSocialPort` 仍是占位；缺完整话语证据、共享意图、误解修复和外部社交适配，不形成读心结论、声誉排名或信任/亲近标签 |
| 社会镜映 | 🟡 | M37 新增内部 `SocialMirrorModel` 与只读 `SocialMirrorSnapshot/SelfMirrorRef`：候选必须核验 Other 身份和证据链，按来源等级、权重、置信度和偏差 mask 得到确定性处置；同 key 冲突保留双方，回滚生成新 revision，Runtime 暴露 snapshot/query/record/rollback/rebuild；事件码复用 `MODULE_SELF=15`，新增 `KIND_SELF_MIRROR_UPDATED=46`、`KIND_SELF_MIRROR_QUERIED=47` | 只实现进程内候选修订层，不新增磁盘 DTO/文件家族，重启后候选链清空；DecisionEngine 不消费该字段调整价值或安全门；Projection/Stereotype 不自动触发，外部 `SelfSocialPort` 仍占位；不输出人格、情绪、信任、亲近、声誉、自尊、自我意识或读心结论 |
| 语言控制 | 🟡 | M41 已落地 4096 字节 `BoundedLanguageText`、协议/schema/prompt 版本、FNV 指纹、六类语言 domain、来源/载荷/授权枚举、Placeholder/Scripted 解释器、容量 32 的易失会话与 numeric audit；语言输出只能成为 StateRead、M40 候选、Clarification、Abstain、Rejected 或故障码。该项属于独立语言控制面，不计入 §2 的脑角色主计数；无 LanguagePort，端口总数仍为 10 | 只支持封闭英文/中文短语和白名单枚举，不接真实 LLM、自由生成、网络或异步；注入治理只承诺封闭协议标记样本，稳定 provenance/持久重放留 M42a，不宣称通用语言理解、人格、自我意识、读心或门槛 8 |

- 测试口径：角色可由同一实现承载，但契约不得合并到无法独立测试和替换；替换脑角色实现不改变端口契约。
- 下一里程碑：M41 已完成封闭语言控制协议的 🟡 部分承载且未新增脑角色；M42a 才处理稳定层 provenance schema、迁移、恢复兼容和持久双 Runtime 重放，真实外部语言适配器必须继续服从同一权限与版本边界。

### 3.5 EndocrinePlane｜🟡 代理/部分（EndocrinePort 当前三通道 L3 契约已 Implemented）

- 正本契约：`docs/architecture-design-spec.md:117`、`:165`、`:57-69`、`:91-98`。
- 当前承载：`EndocrineState` 维护 HPA、HPT、Social 的活动值、慢性基线、home setpoint、独立衰减系数、bp 映射和触发/推进报告：`prototype/m2/crates/fasti-core/src/endocrine.rs`。`EndocrinePort` 暴露 `snapshot/trigger/advance`，非法非有限值或负数映射为 `PortError::InvalidInput`；HPT 有符号调节和睡眠回稳只存在于 Runtime 内部，不对外提供任意直写：`prototype/m2/crates/fasti-core/src/port_contracts.rs`。
- 已闭合的来源与消费者：
  1. HPA 来源是世界威胁事件；下游调节威胁注意偏置、高层风险阈值和威胁记忆初始强度。
  2. HPT 来源包括高威胁急性上调、高疲劳/睡眠压力下调和睡眠后回稳；下游调节通用唤醒、学习 EMA、动作疲劳速率和睡眠恢复速率。
  3. Social 只接受 WorldBoundary 校验后的 Other 信封；M36 已补内部他者派生视图，但 Social 内分泌通道仍只收紧高层风险阈值，不读取关系权重形成放宽。
  4. Runtime 写 `KIND_ENDOCRINE_TRIGGERED` 与 `KIND_ENDOCRINE_ADVANCED`，记录通道、前后活动值、前后基线和 ticks；双 Runtime 相同脚本可重放相同快照和审计。
- 反射和维护边界：内分泌来源更新位于 M29 反射判断之前，因此高威胁反射当次 HPT 可影响疲劳速率；反射仍立即返回，不经过高层 Attention/Decision 风险门。Maintain 作为维护保护动作豁免 EndocrineProtection；M32 另增加一个更窄豁免：只有绑定当前 Active Safety 目标的 `MitigateThreat` 可越过高层 EndocrineProtection，无目标 Mitigate 和其他动作仍受门控。ActionGate、WorldBoundary、SomaticProtection 和沙箱二次门不放松。
- 仍未实现边界：
  1. 没有真实激素分子、腺体、生物传感器或全身内分泌仿真；
  2. HPG、完整昼夜轴和发布/订阅视图尚未实现；
  3. Social 内分泌通道没有长期社会记忆情境门控，不能读取他者派生权重形成关系放宽，也不能解释成关系亲近度；
  4. Learning/Memory 磁盘 DTO 与 journal 格式未改变，内分泌只影响运行时参数和热记忆初始强度。
- 测试口径：4 个 endocrine 单元测试覆盖触发/衰减、非法输入、慢性基线有界回稳、HPT 调节/恢复/bp；7 个 M31 集成测试覆盖 Other 信封守卫、HPA 注意/记忆、advance 审计、HPT 疲劳/学习、反射旁路、睡眠恢复和双 Runtime 重放：`prototype/m2/crates/fasti-core/tests/m31_endocrine_tests.rs`。
- 下一里程碑：HPG 与完整昼夜轴不在当前版本冒充实物；Social 通道的情境门控和长期社会记忆消费者留后续里程碑。

### 3.6 MemoryHistory｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:118`、`:148`、`:166`。
- 当前承载：`MemoryKind` 冻结 Episodic=0、Semantic=1、Procedural=2、Relational=3；`MemoryRecord` 有 id、time_ns、kind、content、strength_bp、evidence_id、parent_event_id、relation_key：`prototype/m2/crates/fasti-core/src/memory.rs:6-69`。热记忆主表为 `BTreeMap<(time_ns, id), MemoryRecord>`，并维护 kind/content/evidence/parent/relation 索引：`memory.rs:83-93`；查询包括按类型时间召回、证据召回、关系键召回和重放：`:198-249`。Runtime 是唯一写入口，统一写热记忆、审计事件和持久端口；M26 在契约表保留 `MemoryPort` 元数据，不推倒重建现有 `MemoryStorePort`：`port_contracts.rs:106-117`。
- M34 已落地语义：
  1. Episodic 记录单次世界事件经历；Semantic 在同一 content token 重复出现时追加确定性索引；Procedural 只引用 LearningLedger outcome，不复制奖励/EMA/置信度；Relational 只保存经 WorldBoundary 校验的 Other relation_key 与互动证据。
  2. 新生产记录必须有非零证据 ID 和非零父事件；Relational 必须有非零关系键，其他 kind 关系键为零；旧 V2/V1 记录允许以零证据 legacy Episodic 迁移。
  3. M34 文件记忆 DTO 曾升级为 `FASTI-MEMORY-V3` 八字段；M42a 进一步升级为 `FASTI-MEMORY-V4` provenance journal，旧 V1/V2/V3 行保留 legacy source，首次 consolidation 生成 `.v4-migration-backup` 后原子迁移，未知 header、孤儿 journal、未知枚举或坏字段映射为 `PortError::Corrupted`。
- M42a 已落地语义：
  1. 每条新 Accepted Memory 都有 source、protocol/schema/prompt/model version、snapshot fingerprint、证据、父事件、scope、domain、TTL、confidence、disposition、rollback ID 和 target id；证据最多 8 个，稳定 journal 只保存数值 token、枚举、指纹和 ID。
  2. 公共 `BoundedL6ProposalQueue::accept()` 仍返回 `AcceptForbidden`；只有 crate 内 Runtime 窄门可 promotion Memory，Goal、Action、SelfRevision 候选继续封闭。
  3. 回滚不删除原始 journal；`rollback_tombstones` 将回滚对象从当前 recall、contains_content 和 self/other/social rebuild 中排除，replay/审计仍可追溯。
  4. `StableProvenanceHygieneReport` 按 Goal/Capability/Experience/General 分域统计工程卫生，不输出 float、总分、成熟度、人格或身份结论。
- 未实现边界：
  1. content 仍为 `u64` 工程 token/packed key，不承载自然语言正文、场景文本、大对象或向量；
  2. Semantic 只是重复 token 索引，不表示词义理解、真相判断或抽象概念；Procedural 不另造第二本冲突技能账；Relational 不形成信任、亲近、他者信念、意图猜测或全局人格标签；
  3. 缺完整自传身份连续性、跨进程社会修订持久化、完整他者社会语义、适应性遗忘、读后写版本链、语义冲突仲裁和离线巩固；M35/M36/M37 只提供自我、他者和社会候选派生引用视图，M42a 的 V4 provenance 与 tombstone 只提供工程来源/回滚证据，不替代长期记忆版本链或身份连续性；
  4. 单一写者隔离测试已由既有静态引用检查固化，但四类记忆对下游决策/动机的行为反馈尚未闭环；M42a 只开放 Memory promotion，不开放 Goal/Action/SelfRevision，也不升级 Goal/Learning V1。
- 测试口径：6 项 M34 集成测试继续覆盖重复内容双写、Other 关系守卫、成功学习 Procedural 引用与 duplicate 不重复、文件重启恢复和同脚本重放确定性；M42a 新增 `tests/m42a_stable_provenance_tests.rs` 10 项集成测试，覆盖 legacy 迁移/备份、V4 fail-closed、权威禁写、门控原因、终端重启、双 Runtime replay、rollback mismatch、Learning 误差卫生、卷 10 十问、静态禁写和无原文 journal。
- 下一里程碑：M42b 已落地纯内存工程能力/矫正台账、快慢通道和有界纵向样本，但持久成长曲线、真实候选写入链路、能力迁移评测和长期外部观察仍未完成；M43 才处理价值所有权、身份级自我承诺和身份连续性。

### 3.7 Motivation｜🟡 代理/部分

- 正本契约：`docs/architecture-design-spec.md:119`、`:149`、`:167`、`:305`。
- 当前承载：`MotivationState` 保留有界压力、自我打断和压力释放：`prototype/m2/crates/fasti-core/src/motivation.rs:268-310`；新增 `MotivationTrigger`、四区 `MotivationEvidenceSnapshot`、`MotivationPlanner`、目标请求和行动反馈修订结构：`motivation.rs:17-270`。`GoalOrigin` 新增 `IdleExploration=4` 且保留旧编码：`prototype/m2/crates/fasti-core/src/goal.rs:31-53`；`InternalDrive + evidence=0` 会返回 `GoalError::InvalidEvidence`：`goal.rs:254-256`、`:616`。MotivationPort 现包含压力释放、`plan_goal` 和 `revise_goal_from_outcome`：`prototype/m2/crates/fasti-core/src/port_contracts.rs:287-316`。
- 下游消费者：Runtime 新增 `propose_motivation_goal` 组合根并发出 GoalTransition/压力释放审计：`prototype/m2/crates/fasti-core/src/runtime.rs:585-617`；真实沙箱 `AdvanceGoal` 资源不足时在同一 GoalLedger 副本内生成 ActionOutcome Resource 后续目标：`runtime.rs:2044-2160`。M32 后，五类 Active GoalKind 均有匹配世界动作和学习情境键：Resource/Capability 接 AdvanceGoal，Safety 接 MitigateThreat，Maintenance 接 Maintain，Exploration 接 Observe/低不确定度 Advance 练习；所有 goal-linked 世界动作必须指向 Active 目标。autonomy harness 只组装 `MotivationGoalRequest`，不再本地拼 `GoalDraft`：`prototype/m2/crates/fasti-autonomy/src/lib.rs:470-508`。
- 未实现边界：
  1. 当前依据只包含 Resource/Threat/Uncertainty/Maintenance 四区水位和真实沙箱反馈，不含记忆证据、关系事件证据或价值承诺；
  2. 持久价值账本、长期承诺权衡和完整压力释放策略仍未落地，当前仅在安全目标承接威胁压力时做确定性释放；
  3. `IdleExploration` 是验收 harness 的非内生空闲来源，不等同于好奇心、兴趣或人格化偏好；M32 的 Exploration/Capability 也只是工程目标和学习分桶。
  4. Capability 复用 AdvanceGoal 外壳，尚未实现技能树、能力迁移、训练课程或真实能力成长模型。
- 测试口径：11 项动机单元/端口测试覆盖压力释放、四类阈值、依据编解码、零依据拒绝、成功不伪造后续目标和已有 Resource 目标去重；4 项 Runtime/文件存储集成测试覆盖内部驱动依据、IdleExploration、ActionOutcome 后续目标和 code=4 恢复：`prototype/m2/crates/fasti-core/tests/m28_motivation_tests.rs:85-165`。M32 另由 4 项端到端/重放测试、Decision/Sandbox/Learning 单元测试锁定五类目标动作映射、非法配对审计、反射 Safety 绑定和独立学习 bucket：`prototype/m2/crates/fasti-core/tests/m32_semantic_alignment_tests.rs`。autonomy soak 报告单独统计 IdleExploration/InternalDrive 来源并断言空闲兜底不计入内部驱动：`prototype/m2/crates/fasti-autonomy/tests/autonomy_tests.rs:50-72`。
- 下一里程碑：M34 记忆分层与证据引用；持久价值账本/承诺随后续动机里程碑继续补齐。

### 3.8 Maintenance｜✅ 实物

- 正本契约：`docs/architecture-design-spec.md:120`、`:166`。
- 当前承载：维护任务 ID、幂等批量巩固、文件 journal、崩溃续跑、独立 worker、监督器和运维接口已落地；证据见正本 M9–M20 变更记录：`docs/architecture-design-spec.md:264-286`。
- 代码锚点：worker 打开后自动续跑 pending：`prototype/m2/crates/fasti-maintenance/src/lib.rs:32-50`；监督器配置、健康探测、退出重启和退避：`prototype/m2/crates/fasti-maintenance/src/supervisor.rs:15-50`。
- 未实现边界：文件端口不是生产级持久化；当前单写者，不提供多写者锁、fencing、网络服务、认证、加密、多租户隔离或断电级持久化承诺。
- 持久化口径（M39.5 冻结，对应正本 `SPEC-PERSIST-02`）：`memory.fasti`、`goals.fasti`、`learning.fasti` 由 Runtime 组合根单写者持有，状态文件名只在组合根出现，文件内容只经 `FileMemoryStore`、`FileGoalStore`、`FileLearningStore` 三个存储端口实现写入；Runtime 自身不直写文件，L6、语言解释器、外部 adapter、leaf module、测试脚本与基准夹具不得直写，也不得新增第四个主状态文件。三文件之间没有跨文件事务、WAL 或两阶段提交；跨文件不一致只做只读检测（`Runtime::cross_file_watermark_report`）与显式处置（重写快照或人工），不自动修复、不静默丢弃，孤儿行在显式处置前永久可见。三个文件都没有 schema 版本号字段（版本即 header 字符串），该缺口未补齐。静态边界证据：`prototype/m2/crates/fasti-core/tests/m39_boundary_tests.rs`（8 项）锁定状态文件命名只在组合根、具体 `.fasti` 文件名恰为冻结集合、存储端口实现只在三个模块、leaf/adapter 模块无写句柄、沙箱与躯体不落盘、Runtime 不直写。
- 测试口径：重复/更小任务 ID 不重复增强；崩溃后 pending 可续跑；监督器异常可恢复；维护队列不能被普通业务消息跳过。
- 下一里程碑：M39 持久化/崩溃/资源门槛加固已完成（落点见 §3.16），M44 长期关系可观测性已完成（落点见 §3.17），M45 运维加固与 M46 适配器契约已收口，M47 可追溯矩阵已交付（落点见 §3.18）；M39 遗留的 schema 版本号字段与压缩失败外部告警通道仍需另立工单；门槛 8 的外部纵向观察仍无平台、无上报、无数据。

### 3.9 AuditObserver｜✅ 实物

- 正本契约：`docs/architecture-design-spec.md:121`、`:152`、`:170`、`:172`。
- 当前承载：有界审计环 `AuditRing`：`prototype/m2/crates/fasti-core/src/audit.rs:6-24`、`:26-36`；Runtime 发布世界事件、决策、行动、学习、故障和 trace hash 事件；M25 故障注入测试验证记忆故障被审计且闭环继续：`prototype/m2/crates/fasti-autonomy/tests/autonomy_tests.rs:97-109`。M26 抽出 `AuditPort::record/query`：`port_contracts.rs:160-170`、`:365-378`。
- 未实现边界：审计只读隔离需要在端口契约和架构测试中继续固化；审计报告与长期版本链、身份连续性证据仍待后续阶段补齐。
- 测试口径：审计观察面不能写入任何运行时状态，也不进入决策调用链。M26 静态检查和只读视图测试：`contract_tests.rs:564-577`、`:631-637`。
- 下一里程碑：随各里程碑补事件 schema 和回放证据；M43 补身份连续性版本链。
- M38 增补：AutonomyReport 新增 self/other/social 三类模型 fault、最后进度 tick、最大无进展 gap、progress/stalled window、liveness 阈值、墙钟 overrun 与 trace hash 等只读报告字段：`prototype/m2/crates/fasti-autonomy/src/lib.rs:95-120`、`:500-539`、`:774-789`。这些字段用于审计和门控，不持有新的业务状态写权，也不改变 AuditObserver 的只读边界。

### 3.10 M38 跨切面工程硬化（不计入脑角色计数）

- 当前承载：M38.2 增强 autonomy 活性/故障报告；M38.3 把多速率未服务 lane 保留到同一 tick 后续 pop，避免 `poll()` 清空 pending；M38.4 增加 M35–M37 多会话确定性集成测试；M38.5 拆分 PR 短门禁与 release 完整验证；M38.6 固化 1800 秒 realtime soak、无睡眠 deterministic replay、manifest、SHA-256 和 GitHub artifact。
- 代码/脚本锚点：调度 backlog 在 `prototype/m2/crates/fasti-core/src/scheduler.rs:44-109`；集成测试在 `prototype/m2/crates/fasti-core/tests/m38_integration_tests.rs:157-327`；PR 门禁在 `prototype/m2/scripts/ci-smoke.sh:15-58` 和 `.github/workflows/ci.yml:38-55`；release 门禁与 artifact 在 `prototype/m2/scripts/verify.sh:4-25`、`prototype/m2/scripts/soak.sh:1-211`、`.github/workflows/release-gate.yml:40-56`。
- 计数纪律：该组能力属于测试、调度、审计观察和证据链加固，不是第 1 卷新增实件，也不是情绪、关系或自我类虚件落地；不新增磁盘 DTO、文件家族、网络服务、线程、异步 worker 或外部社交适配器。
- 已锁定证据：M38.6 两组运行 trace hash 均为 `2679075127728463834`，三份同名状态文件 SHA-256 一致，40 个目标完成且 lost/duplicate/三类模型 fault 为 0；最大无进展 gap 69 未超过阈值 500。GitHub realtime 记录 7 次 tick overrun，作为平台调度抖动保留，不掩盖也不升级为语义失败。
- 未实现边界：该证据不覆盖断电、多租户、真实硬件、真实外部他者、长期共处或门槛 8；trace hash 是确定性重放证据，不是自我意识、人格、情绪或关系历史结论。

### 3.11 L6 ModelPort｜🔌 占位能力端口（不计入脑角色计数）

- 正本契约：`docs/architecture-design-spec.md` 的 `SPEC-L6-01` 至 `SPEC-L6-06`。
- 当前承载：M40 新增同步、进程内、确定性 `L6ModelPort`、owned `L6ReadOnlySnapshot`、稳定指纹、Placeholder/脚本适配器、有界内存 `ProposalEnvelope` 队列、Runtime 泛型注入、逻辑熔断和 L6 stats；代码位于 `prototype/m2/crates/fasti-core/src/l6_model.rs`、`l6_proposal.rs`、`l6_coordinator.rs` 与 `runtime.rs`。
- 端口状态：`port_contracts.rs` 将 `ModelPort` 注册为 `TimeScale::L6`、`PortSideEffect::ReadOnly`、`PortStatus::Placeholder`；契约测试锁定端口总数 10，Placeholder 为 `SelfSocialPort` 与 `ModelPort`。
- 写入边界：L6 不持有 Publisher、Memory/Goal/Learning store、Self/Other/SocialMirror 写者、ActionGate 或 WorldBoundary；候选只在内存队列，活动/终端容量均为 32，TTL 上限 1,000,000,000 ns，`accept()` 在 M40 始终禁止，重启清空，稳定 DTO 和三份状态文件字节语义不变。
- 故障语义：Timeout/Unavailable/InvalidRequest/容量拒绝均为立即、同步、逻辑时钟可重放事件；连续 3 次故障 Open，冷却 300,000,000 ns 后 HalfOpen 只放一次 probe，故障不阻断 L0/L1，默认 Placeholder 不产生 L6 stats 或审计事件。
- 测试口径：`tests/m40_model_port_tests.rs` 9 项测试锁定双 Runtime 的 TickReport、审计序列、stats、候选信封、RuntimeSnapshot 一致，覆盖 Placeholder、熔断、拒答、容量、TTL/Countered/RolledBack、重启文件字节、非 L6 `NotApplicable/0`、静态禁写和 Cargo 依赖边界；全量 434 项测试通过，M40.5 CI run `47295760493` success。
- 计数纪律：ModelPort 是未来模型能力的适配位，不是新脑角色、语言控制角色、外部社交端口或事实权威；本注册表脑角色计数不因它变化。M41 后语言控制独立面为 🟡，但 ModelPort 本身仍为 🔌，SelfSocialPort 仍 🔌。
- 未实现边界：M40 不接真实 LLM、HTTP、异步、线程、SDK、账号或 API key；M41 只落封闭进程内语言控制协议和脚本解释器，M42a 才落稳定 provenance schema、迁移和持久重放。
- 脑事实禁区：候选、置信度、弃权、容量拒绝和熔断指标只证明工程协议可审计、可重放、可降级，不证明情绪、人格、读心、信任排名、关系历史定论、身份核心、自我意识、真实生物机制或门槛 8。

### 3.12 语言控制面｜🟡 代理/部分（独立控制面，不计入脑角色端口计数）

- 正本契约：卷 8 语言控制面与总纲 `SPEC-L6-01` 至 `SPEC-L6-06`、`SPEC-GATE-01`。
- 当前承载：`language_control.rs:13-14`、`:103-116`、`:193-267` 冻结协议/schema/prompt 版本、4096 字节上限、六类 domain、来源/载荷/授权枚举、有界 UTF-8 文本、FNV-1a 指纹和不含原文的 receipt；`language_interpreter.rs:108-114`、`:145-151`、`:589-606` 定义进程内 trait、Placeholder/Scripted 解释器和封闭注入标记治理。
- Runtime 接线：`language_session.rs:13-14`、`:128-181`、`:235-346` 提供容量 32 的易失 records/audit、TTL sweep、disposition 和数值审计；`runtime.rs:287-290`、`:942-947`、`:1865-2065` 提供显式语言提交入口和 `MODULE_LANGUAGE=17`、`KIND_LANGUAGE_CONTROL_DISPOSITION=48` 事件；`l6_coordinator.rs:206-219` 保留语言来源并由 Runtime 重盖 prompt/model/snapshot 字段。
- 权威边界：语言 proposal 只进入 M40 同一个有界内存候选队列，`BoundedL6ProposalQueue::accept()` 仍返回 `AcceptForbidden`；语言模块不持有 Publisher、StorePort、MemoryHistory、Goal/Learning ledger、Self/Other/SocialMirror 写者、ActionGate 或 WorldBoundary。Event Payload 仍为 `[u64;4]`，原始文本不进 Event journal、稳定 DTO 或 `.fasti` 文件家族。
- 失败语义：未知/歧义走 Clarification，无证据/坏证据/重复证据/过期快照走 Abstain、Rejected 或 `SnapshotExpired`，未知工具和动作—目标错配分别走 `UnsupportedTool`/`ActionGoalMismatch`，注入文本优先 Rejected；Timeout/AdapterUnavailable 复用 M40 熔断 FSM，Open 时不调用解释器且不阻断 L0/L1，冷却后 HalfOpen 只放一个 probe。
- 测试口径：`tests/m41_language_runtime_tests.rs` 6 项 Runtime 测试与 `tests/m41_language_control_tests.rs:262-1066` 12 项验收测试锁定双 Runtime 重放、默认零漂移、注入/越权、澄清/确认、引用/快照失效、工具白名单、记忆/自我候选、熔断恢复、重启清空、模型替换、卷 8 八问、静态禁写、无第三方依赖、端口总数 10、无 LanguagePort 和 Payload 尺寸；M41.5 CI run `47311118764` success。
- 未实现边界：当前只识别封闭脚本短语和枚举，不做自由文本生成、通用语义理解、真实世界红队、外部工具、HTTP SDK、账号、异步 worker、线程、wall-clock sleep、持久语言证据或稳定 provenance；未来真实适配器必须作为进程外能力实现同一协议，不能获得直接执行权。
- 脑事实禁区：该 🟡 只证明语言控制工程信封可引用、可审计、可重放、可降级，不证明人格、自我意识、真实情绪、读心、信任排名、关系历史定论、他者模型定论、身份核心、真实生物机制或门槛 8。

### 3.13 稳定 provenance 与来源卫生面｜🟡 代理/部分（跨切面持久契约，不计入脑角色端口计数）

- 正本契约：卷 10 成长与矫正十问，以及总纲 `SPEC-L6-03`、`SPEC-L6-05`、`SPEC-L6-06`、`SPEC-GATE-01`。
- 当前承载：`stable_provenance.rs` 定义 V4 封闭枚举、35 字段 `P,` journal 行、六类有界 RegisteredPrior、终端 disposition、counter/rollback 链和 `StableProvenanceHygieneReport`；`ports.rs` 负责 V1/V2/V3 legacy 读取、`.v4-migration-backup`、临时文件/sync/原子 rename、V4 corruption 检测和持久事件读写；`runtime.rs` 暴露 crate 内权威 Memory promotion/terminal/rollback API 与只读 hygiene 聚合；`memory.rs` 维护 rollback tombstone。
- 权威边界：公共队列 `accept()` 禁写；L6、语言解释器、外部 adapter 和自定义 store 不能获得稳定层直写句柄。M42a 唯一开放 Memory，Goal、Action、SelfRevision 返回 `KindNotEnabled`；Pending 候选不持久化，Accepted/Held/Rejected/Expired/Countered/RolledBack 等终端事件从 V4 journal 恢复。
- 迁移与回滚：旧文件保留 legacy source，不伪装为新高可信 schema；迁移前备份且失败不覆盖原文件。工程回滚只把事实从当前活跃视图确定性排除，原始 MemoryRecord 和 provenance event 保留在 replay/审计链路；这不是删除身份、自我、人格或价值所有权。
- 测试口径：`tests/m42a_stable_provenance_tests.rs` 10 项测试锁定迁移备份、malformed V4、禁写、门控原因、终端重启、持久双 Runtime、rollback mismatch、Learning 误差样本、卷 10 十问、静态禁写、空依赖和无 M41 原文；M42a.6 CI run `47335941729` success，trace hash `10618009838705198424`。
- 未实现边界：Goal/Learning 仍为 V1；没有能力发展注册表、可塑性日程、敏感期参数、完整成长曲线、动态价值账本、身份级承诺或身份连续性。`Deduplicated` 目前只有封闭枚举/CSV 能力，真实 slow consolidation 内容去重事件尚未产生。
- 脑事实禁区：provenance、hygiene、trace hash 和回滚率只证明工程来源卫生、污染发现、故障闭合与可重放，不证明人格、自我意识、身份核心、真实成长、真实情绪、读心、关系历史定论、他者模型定论、生物机制或门槛 8，也不能替代长期外部观察。

### 3.14 工程成长与矫正台账面｜🟡 代理/部分（跨切面工程契约，不计入脑角色端口计数）

- 正本契约：卷 10 第 7–12 节、第 19–23 节、第 24 节十问；总纲 `SPEC-L6-03`、`SPEC-L6-05`、`SPEC-L6-06`。
- 当前承载：`growth_registry.rs` 定义六类能力域、四类触发源、六类情境归因、十类阶段、三类通道影响绑定、六类观察结果、可塑性软窗口参数、有界注册请求/矫正事件/观察样本和 `restore_journal` 重放状态机；`ports.rs` 在同一 `memory.fasti` 内读写固定字段 `R,`/`G,`/`S,` 纯数值行；`runtime.rs` 启动时克隆经存储校验的注册表投影，并经 crate 内 `commit_growth` 权威窄门处理所有成长写入。
- 权威边界：注册表是 Runtime 内存当前视图和台账索引，R/G/S 持久流水是事实来源，不是新写者、决策中枢或第四主状态文件。Runtime 仍是既有 Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 唯一内部写入口；L6、语言解释器、外部 adapter 和测试脚本不能直写注册表或上述事实账本。存储失败必须恢复操作前内存快照，慢通道候选不自动覆盖既有 Self/Other/SocialMirror、Goal 或 Learning 状态。
- 工程规则：`CurrentTask` 绑定 `Immediate`；`CapabilityDomain/ExperienceRecord/RelationVersion` 绑定 `SlowConsolidation`；`IdentitySlot` 未开放。慢通道 Accepted 前至少 2 条样本，高效窗口外提高到 3 条但不永久关闭；版本变更必须有匹配重检样本；Countered 必须带显式反例证据，RolledBack 必须保留旧版本/事件引用。
- 测试口径：M42b 集成测试 9 项锁定纯内存台账边界；M42c 存储/Runtime 单元测试和 `tests/m42c_growth_persistence_tests.rs` 4 项测试锁定 R/G/S CSV 往返、两次重启一致、坏 code/短行/重复断序/注册事件不匹配、torn tail、原子替换与 FaultingStore 回滚、无第四状态文件、空依赖、10 端口、Payload 四槽和卷 10 工程口径。M42c.4 后 fasti-core lib 299 项、workspace 共 547 项测试通过，trace hash `10618009838705198424` 保持；远端 CI run `47363871072` 同 SHA 重跑后 success。
- 未实现边界：当前已完成有界容量内的同文件持久重放，但生产 loop 自动成长候选写入、compact/淘汰规则、跨任务迁移评测、动态价值维度和长期外部观察尚未冻结；Goal/Learning 保持 V1，M43 才处理价值所有权、身份承诺、自传版本链和身份连续性。
- 脑事实禁区：能力域、样本数、反例/复发/迁移计数、状态码、R/G/S 流水和只读引用不构成技能树、成熟度排名、人格标签、自我意识、身份连续性、身份核心、真实成长、真实情绪、读心、价值所有权、生物机制或门槛 8 证据，也不能把 source/confidence/命中率当作真理裁决。

### 3.15 身份与价值所有权台账面｜🟡 代理/部分（跨切面工程契约，不计入脑角色端口计数）

- 正本契约：卷 12 §23 换模型与身份连续性、§24 验收十二问、结语八条纪律与黑名单；总纲 `SPEC-ID-01`、`SPEC-ID-02`、`SPEC-ID-03`、`SPEC-L6-03`、`SPEC-L6-05`、`SPEC-GATE-01`。
- 当前承载：`identity_ownership.rs` 定义七类价值种类、十类状态、六类 scope、十四类事件、五类冲突、六类冲突处置、七类复审原因、十八类错误码、32/128/32/8 有界容量与稳定认领硬门控；`identity_narrative.rs` 定义自传数值版本链（父版本链、五类版本状态、`RolledBack` 目标一致性校验、live 模式 `validate_value_refs_live`）与换模型迁移账本（8 审阅/16 行、`derive_migration_outcome` 与 `MigrationMismatch`）；`ports.rs` 在同一 `memory.fasti` 内读写 `IV`/`IE`/`IC`/`IN`/`IT` 纯数值行（字段数含前缀 37/47/29/41/128）；`runtime.rs` 提供七个 `pub(crate)` 权威窄门与 `commit_identity` 三件套快照原子提交；`decision.rs` 提供固定槽 `Copy` 的 `IdentityValueHint`（4 token 槽、8 动作槽 bp、1 一致性 bp，每值 50bp、封顶 200bp）。
- 权威边界：身份写入只经 Runtime crate 内七个窄门，只追加同一 `memory.fasti`，不新增 `identity.fasti` 或第四主状态文件；L6、语言解释器、外部 adapter、leaf module 和测试脚本不能获得身份账本或稳定层直写句柄。存储失败必须恢复操作前内存快照并返回 `PersistenceFailed`。身份行与稳定层只保存 token、指纹、字节长度、枚举 code、证据 ID 和版本号，零自然语言原文。
- 工程规则：外来期待、候选、暂时接受、稳定认领、退出必须可从状态与事件链区分；稳定认领必须有理解 numeric receipt、理由 code、适用 scope、≥2 支持证据、非空反方、替代解释 code 和复审条件。冲突不删除、不平均；`SafetyHold` 保留异议标记与反方证据。退出、回滚、版本修订都是追加事件。身份提示只作用于 `Observe`/`RequestConfirmation`/`MitigateThreat`/`Maintain` 四类谨慎动作，`GoalPriority` 与 `SelfDescription` 不映射任何动作槽；存在未决冲突、保留异议、安全挂起、未决迁移审阅、模型版本不一致或复审到期时一律中性。
- 测试口径：`src/identity_acceptance_tests.rs` 15 项 in-crate 验收测试（12 问 + 迁移提示交互 + 双 Runtime 重放 + 重启续写）经真实权威窄门跑完整条隔离脚本；`tests/m43_identity_acceptance_tests.rs` 6 项静态边界测试锁定纯领域无 IO/文本/依赖、七个写门 crate 私有且不外泄、端口 10、Payload 四槽、Growth `IdentitySlot` 拒绝、Goal/Learning V1 和十二问具名测试存在性；`tests/m43_identity_decision_tests.rs` 10 项、`tests/m43_identity_persistence_tests.rs` 8 项锁定决策投影与持久重放。M43.7 后 fasti-core lib 381 项、workspace 共 653 项测试通过，trace hash `10618009838705198424` 保持；M43.1–M43.7 七次远端 CI run 全部 success。
- 未实现边界：动态长期目标权重未完整成立（提示不进 Goal 账本、不影响 `AdvanceGoal`）；身份写入不进入数值审计（无 audit 计数、无 stats 计数）；`identity_decision_scope()` 只派生 `SandboxDomain`/`SocialContext`，生产默认 `PlaceholderL6ModelPort` 版本为 0 时提示休眠；`identity_ownership.rs` 2690 行与 `identity_narrative.rs` 2245 行未拆分；M43.5 写出的文件对 M42c 二进制仍 fail-closed；不接真实 LLM、向量库、embedding、真实文化数据库、真实社交反馈或外部长期观察平台（真实 LLM 已拍板归路线图 M48 的进程外适配器，M48.1 进程外异步协议为前置；`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05` 只约束设计者，不改本表任何计数或状态）。
- 脑事实禁区：身份状态码、事件链、冲突/异议标记、叙事版本号、迁移审阅状态和决策提示 bp 只证明工程数据对象、协议、日志、回滚点和重放路径可治理；不构成人格、人格权、灵魂、主观体验、自由意志、真实自我、真实文化理解、身份形而上学连续性、身份核心、生物身份机制或门槛 8 证据。十二问全过也只证明个体化可治理，不证明系统拥有灵魂、人格权或主观体验。

### 3.16 M39 持久化、崩溃恢复与资源边界加固（跨切面工程契约，不计入脑角色端口计数）

- 正本契约：总纲 `SPEC-PERSIST-01`、`SPEC-PERSIST-02`、`SPEC-SINGLE-WRITER-01`、`SPEC-DETERMINISM-01`；工单 `prototype/m2/docs/M39-WORK-ORDERS.md`，收口记录 `prototype/m2/docs/M39-CLOSURE-2026-12-05.md`。
- 当前承载：M39.2 候选处置行 `C,`（`Prepared`/`Aborted`/`Committed`/`ManualRequired` 四类状态加纯数值原因 code，header 仍 `FASTI-LEARNING-V1`）；M39.3 只读健康度 `LearningCompactionHealth` 与硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096`；M39.4 真实子进程 SIGKILL drill 与 `cross_file.rs` 跨文件水位只读检测；M39.5 单写者与沙箱不持久化口径加 8 项静态边界测试；M39.6 autonomy 报告自描述资源上界（`bound_*`）与压缩健康进入 `passed`，`scripts/soak.sh` 显式断言。
- 代码/测试锚点：`prototype/m2/crates/fasti-core/src/learning_store.rs`（`COMPACT_JOURNAL_LINES = 1_024`、`MAX_LEARNING_JOURNAL_LINES`、`MAX_LEARNING_DISPOSITIONS = 64`、`LearningCompactionHealth`、`LearningJournalRow`）、`src/cross_file.rs`（`CrossFileWatermarkReport`、`evaluate_cross_file_watermarks`）、`src/runtime.rs`（`learning_compaction_health()`、`cross_file_watermark_report()`）、`crates/fasti-autonomy/src/lib.rs`（`MAX_RSS_KB`、`MAX_STATE_BYTES`、`bound_*` 字段）、`tests/m39_candidate_tests.rs`、`tests/m39_compaction_tests.rs`（4 项）、`tests/m39_crash_drill_tests.rs`（6 项）、`tests/m39_boundary_tests.rs`（8 项）。
- 权威边界：只读检测与只读健康度不写状态、不发审计事件、不改统计；压缩达硬上界即拒绝追加并记 fault，不静默丢弃；候选处置只追加 `C,` 行，不删除原 `U` 行；不新增第四个主状态文件、端口、网络、异步、线程、SDK 或第三方依赖。
- 测试口径：M39.6 后 workspace 共 705 项测试通过、0 失败、0 忽略；ci-smoke `passed=true`、trace hash `10618009838705198424` 未漂移；1800 秒口径 trace hash `2679075127728463834` 未漂移；远端 Release Gate run `47473655974` success，artifact manifest SHA-256 `a7fdb535f48b4faca775173e45cc72a6ffcaa6d8dd91e299680b835b52e10d3a`，远端 realtime 与 deterministic 的三个状态文件 SHA-256 一致且与本地逐字节相同。
- 未实现边界：跨文件检测只检测不修复；三个状态文件仍无 schema 版本号字段；压缩失败计数不跨重启；压缩失败仍无外部告警通道；1800 秒 soak 未触发压缩路径（journal 峰值 866 < 1 024），压缩成功/失败/硬上界仍只由 M39.3 单测覆盖；资源上界余量是拍板值不是推导值；无跨文件事务、WAL 或两阶段提交。
- 脑事实禁区：持久化边界、崩溃 drill、水位检测、压缩健康与资源上界只证明工程状态可引用、可审计、可重放、可回滚；不证明记忆可靠性、断电级持久化、真实记忆、人格、自我意识、灵魂、人格权、主观体验、身份形而上学连续性、生物机制或门槛 8。

### 3.17 M44 长期关系可观测性面（跨切面工程契约，不计入脑角色端口计数）

- 正本契约：总纲 `SPEC-REL-01`、`SPEC-REL-02`、`SPEC-REL-03`、`SPEC-REL-04`、`SPEC-OBS-01`、`SPEC-SINGLE-WRITER-01`、`SPEC-DETERMINISM-01`；工单 `prototype/m2/docs/M44-WORK-ORDERS.md`，收口记录 `prototype/m2/docs/M44-CLOSURE-2026-12-05.md`，外部长期观察协议 `prototype/m2/docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`。
- 当前承载：M44.2 `other_model.rs` 的 `advance` 按完整陈旧周期计次，新增 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s，拍板值）与 per-identity `decay_periods_applied` 幂等计数，`OTHER_DECAY_STEP_BP = 500` 与 `OTHER_STALE_AFTER_NS = 100_000` 不变；M44.3 只读模块 `other_recovery.rs` 对每个持久 `relation_key` 给出六个封闭原因码（结构性恒置 `SUPPORT_ONLY`、`DECAY_NOT_PERSISTED`、`THREAT_NOT_PERSISTED`；条件性 `IDENTITY_EVICTED_BY_CAP`、`EVIDENCE_ABOVE_CAP`、`COUNTER_IN_MEMORY_ONLY`）与恢复值，经 `rebuild_other_model` 接线并进 `RuntimeStats` / `AutonomyReport`（不改 `passed` 判定）；M44.4 决策侧改为 `scoped_other_relationship(current_other_relation_key)` 并删除 `OtherModel::latest_relationship()`，新增只读模块 `identity_scope_jump.rs`（五个封闭原因码：结构性 `MIRROR_NOT_PERSISTED`、`SANDBOX_NOT_PERSISTED`；条件性 `MIRROR_REBUILD_CLEARED`、`SANDBOX_CONFIG_CHANGED`、`VALUES_SUPPRESSED`）与 `runtime.rs` 内的稳定认领/被抑制计数；M44.5 新增 `tests/m44_contrast_tests.rs`（6 项）、`crates/fasti-bench/src/bin/relationship-contrast.rs`、`scripts/m44-relationship-contrast.sh` 与 `crates/fasti-bench/Cargo.toml` 的 `default-run = "fasti-bench"`。
- 权威边界：关系状态仍只由 `OtherModel` 经 Runtime 既有窄门写入，仍只落在既有记忆账本内，不新增第四主状态文件、不扩记忆 schema、不新增持久字段；`other_recovery` 与 `identity_scope_jump` 均为只读纯函数式检测，零 I/O、不改输入、不发审计事件、不自动修复；`IdentityOwnershipRegistry` 字样只允许出现在 M43 白名单模块内（计数放在 `runtime.rs`）；对照二进制内零 `.fasti` 文件名字面量、零写文件 API，状态目录由脚本 `mkdir -p`、状态文件路径由 `--state-file` 传入；关系对照不进 `ci-smoke.sh`、不进任何 CI 工作流，`ci-smoke.sh` 与 `ci.yml` 本轮未改。
- 工程规则：衰减周期与步长都是具名常量，周期长度标注为拍板值；同一段时长不得重复扣减（`delta = age / PERIOD − applied`，饱和减法），不足一周期只置 `Stale`、不动数值，新证据清零已应用周期计数，溢出饱和；关系权重只进谨慎类候选（`Observe` / `RequestConfirmation`）的 `relationship_bp` 账本，其余动作保持基线；跨会话只交付封闭归因 + 恢复值，不做跨进程数值 diff，不声称恢复值与重启前值逐位相等；对照只要求「差异与归因可审计」，无差异必须给可复现证据与原因。
- 测试口径：M44.2 衰减口径测试、M44.3 `tests/m44_other_recovery_tests.rs`、M44.4 `tests/m44_scope_tests.rs`、M44.5 `tests/m44_contrast_tests.rs` 6 项；M44.5 后 fasti-core lib 431 项、workspace 共 742 项测试、0 失败、0 忽略（52 个 `test result` 块）；`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`（0 warning）、`git diff --check` 全部通过；ci-smoke `passed=true`、trace hash `10618009838705198424` 未漂移（`identity_scope_boundaries=143 / jumps=0 / reason_union=3`）；独立关系对照脚本两次运行 `contrast_trace_hash=3837772919514919279` 逐位一致、`audit_events=117`、`final_action_kind_differs=false`；四条件（observer 23/24/25/26，支持/反证 3/0、3/2、2/2、1/0）谨慎类候选 `total_benefit` `[4800, 3800, 3300, 3800]`、关系账本 `[1500, 500, 0, 500]`、非谨慎类关系账本恒 0、跨会话恢复权重 `[1500, 1500, 1000, 500]`、`reason_union=7`；M44.1–M44.5 与两个 CI wall-clock 插入工单共 15 个远端 CI run 全部 success。
- 未实现边界：关系对照不在 tick 端到端层面（无真实行动轨迹差异）；最终行动种类在四个关系条件下未变；`decide_with_options()` 仍不应用关系权重；`growth_view()` 的 `GROWTH_VIEW_OTHER_REF` 证据指针口径待定；`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 只报不修；社会镜映持久化未做；对照脚本不在任何 CI 工作流内、入口前置条件（状态目录须已存在）无只读守卫；外部长期观察协议只立项不实现、无任何观察数据；wall-clock 门禁分层未拍板；M39 遗留缺口归 M45。
- 脑事实禁区：关系权重、关系账本、封闭原因码、scope 跳变计数与对照 trace hash 只证明工程关系状态可引用、可审计、可重放、可回滚；不构成关系能力、信任、依恋、亲密关系、好感、声誉、读心、情感、人格、自我意识、门槛 7 成立或门槛 8 的证据。关系权重不是信任或亲密度的度量，跨会话恢复值不是「关系记忆」或「关系传记」。

### 3.18 M47 可追溯矩阵面（跨切面审计视图，不计入脑角色端口计数）

- 正本契约：本轮不新增 `SPEC-*` 稳定条款；工单 `prototype/m2/docs/M47-WORK-ORDERS.md`，矩阵 `docs/TRACEABILITY-MATRIX-2026-12-05.md`，词典 `prototype/m2/docs/traceability/m47-components.tsv`（48 键）与 `prototype/m2/docs/traceability/m47-rows.tsv`（52 键）。
- 当前承载：`scripts/traceability_extract.py` 从 12 卷开篇表抽 131 行；`scripts/traceability_matrix.py` 做归一化、最长子串匹配、确定性聚合与渲染；`crates/fasti-core/tests/m47_traceability_tests.rs`（7 项）在 CI 里独立重算落点键、聚合状态与最弱证据等级，并校验代码路径、测试函数、端口、出处文件与行号、禁止宣称词；`.github/workflows/ci.yml` 增加 `python3 scripts/traceability_matrix.py --check` 步骤。
- 权威边界：矩阵是**审计视图**，不改任何生产语义、端口、审计 payload、持久字段或状态文件；状态判断只落在两份 TSV 里，生成器不做判断；`scripts/ci-smoke.sh` 未改；矩阵文件是生成物，勿手改。
- 读数：131 行 / 12 卷；CARRIED 4、PARTIAL 95、INTERFACE_ONLY 1、NOT_CARRIED 31。**组件计数不变（3 ✅ / 6 🟡 / 0 ❌ / 1 🔌）**；矩阵行数是卷内角色条目计数，与组件计数口径不同、不得互相换算。
- 未实现边界：31 行未承载（含可塑连接表、链路修剪器、抑制标记、时序校准服务、跨域高速骨干、弹性资源调度、听觉与语义表征层、模式变量频道、长效策略广播、中继门控器、连接三型登记、群体压力、仪式、模仿等）不代表设计取舍，只表示当前仓库无可指认承载；是否做、何时做由后续里程碑拍板。
- 脑事实禁区：矩阵只证明「正本角色行的承载与证据可逐行回指」，不证明任何能力、人格、自我意识、门槛 7 成立或门槛 8；门槛 8 仍须由外部纵向观察回答，M47 不产生任何观察数据。

### 3.19 M48.1 L6 进程外异步协议面（跨切面协议契约，不计入脑角色端口计数）

- 正本契约：`docs/architecture-design-spec.md` 的 `SPEC-L6-07`（新增），并继续受 `SPEC-L6-01` 至 `SPEC-L6-06` 全部约束；工单 `prototype/m2/docs/M48-WORK-ORDERS.md`。
- 当前承载：`prototype/m2/crates/fasti-core/src/l6_outbound.rs`（独立协议版本 `L6_OUTBOUND_PROTOCOL_VERSION = 1`、请求/响应帧、封闭 8 值 `L6OutboundDisposition`、12 项只读计数、`L6OutboundModelPort` trait、Placeholder/Scripted 端口、有界账本）；`l6_coordinator.rs` 增出站账本字段与 `record_outbound_response`；`runtime.rs` 增 `tick_with_outbound_model` / `run_l6_outbound_lane` / 只读 `l6_outbound_stats` / `l6_outbound_pending_len` / `l6_outbound_terminal_disposition` / `set_l6_outbound_session_nonce`。
- 账本上界（具名常量）：pending ≤ `L6_MAX_PENDING_REQUESTS = 2`、终态环 ≤ `L6_MAX_TERMINAL_RECORDS = 16`、逻辑窗口 `L6_OUTBOUND_WINDOW_TICKS = 2`（T 签发最迟 T+2 收集，T+3 起作废）、`request_id = (session_nonce << 32) | 单调序号`（序号不复用，`session_nonce` 默认 0，M48.2 必须由宿主握手提供）。
- 判定与熔断解耦：只有 `Admitted` 的 `may_apply()` 为真；过期 / 重复 / 未知 ID / 指纹不符 / 模型版本不符 / 协议版本不符只记观测计数，不入队、不动熔断、不发审计、不写稳定状态；熔断只由 `submit` 被拒与「已关联、在窗口内」的内容不合法驱动，**永不响应的宿主不会打开熔断器**。
- 通道纪律：`l6_model.rs` 一个字节未改，同步 `evaluate` 签名冻结；装了进程外端口的 tick 不再调用同步 `evaluate`；默认 `tick()` 零改动（默认路径不触碰出站账本，计数全零）；端口由调用方按 tick 注入，Runtime 不持有进程外句柄；`submit`/`poll` 必须立即返回，模块内零网络、异步、线程、写者 token 与第三方依赖。
- 来源枚举（additive）：`L6ProposalSourceCategory::OutOfProcessAdapter = 8`、`StableProvenanceSource::OutOfProcessAdapter = 14`；默认路径永不产生、M48.1 不落盘；回滚 = 删枚举项。
- 测试口径：`crates/fasti-core/tests/m48_outbound_tests.rs` 16 项 + `l6_outbound.rs` 模块单测 10 项；fasti-core lib 由 448 增至 458 passed / 0 failed。
- 已核实限制 `OPEN-M48-2A`：进程外响应必然比签发快照晚至少一个逻辑 tick，而快照指纹含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`，因此进程外候选**无法**通过 `promote_memory_proposal` 的快照新鲜度门（实测 `SnapshotExpired`、状态文件零变化、信封保持 `Pending`）；M48.1 不做重绑定，提升资格问题登记为 M48.2 前置决策。
- 未实现边界：M48.1 不接真实模型、不接 HTTP、不接账号或密钥、不新增进程外宿主进程；M48.2（真实适配器 + 双轨确定性门禁）不在本轮。
- 脑事实禁区：协议、计数、熔断与验收只证明进程外通道可引用、可审计、可重放、可回滚；不证明模型能力、语言理解、感知、行动、人格、自我意识、门槛 7 成立或门槛 8。

### 3.20 M48.2 L6 进程外候选可提升资格、会话握手与宿主健康（跨切面协议契约，不计入脑角色端口计数）

- 正本契约：`docs/architecture-design-spec.md` 的 `SPEC-L6-08`（可提升资格与双指纹证据）与 `SPEC-L6-09`（宿主握手与只读健康视图），均为新增；继续受 `SPEC-L6-01` 至 `SPEC-L6-07` 全部约束；工单 `prototype/m2/docs/M48.2-WORK-ORDERS.md`。
- 当前承载：`prototype/m2/crates/fasti-core/src/runtime.rs`（`promote_outbound_memory_proposal` + 共享内部实现 `promote_memory_envelope` + `MemoryPromotionOrigin` + 5 个新错误变体 + `begin_l6_outbound_session` / `l6_outbound_session_model_version` / `l6_outbound_host_health` + `current_l6_snapshot_fingerprint` + `record_outbound_promotion_audit`）；`l6_outbound.rs`（`L6OutboundTerminalRecord` / `terminal_record_of` / `begin_session` / `host_health` / `L6OutboundSessionOutcome` / `L6OutboundHostHealth` / `L6_MAX_ENVELOPE_LINKS` / 2 个新计数）；`l6_coordinator.rs`（信封→请求链接侧表 + 5 个转发/查询方法）；`event.rs`（`KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54`）；`lib.rs`（导出）。
- 可提升资格（硬规则，顺序固定）：信封存在 → 来源必须是 `OutOfProcessAdapter` → 链接表给出 `request_id` → 账本终态环仍有该记录 → 处置必须是 `Admitted` → 记录签发指纹 == 信封指纹 → 其余判据与同步路径完全同序。**唯一被替换的判据是「当前状态必须等于签发快照」**；信封指纹口径不降级（仍是模型当时看到的状态）。同步入口对进程外信封一律拒绝（`SnapshotExpired`，状态零变化）。
- 双指纹审计：成功后追加 kind 54，载荷固定 `(envelope_id, request_id, 签发指纹, 提升时刻状态指纹)`；提升时刻指纹在**任何写入之前**捕获，可由公开快照访问器独立重算（验收测试逐位比对）。任何拒绝都不改稳定状态、信封处置、账本与审计。
- 有界与易失：链接表 ≤ `L6_MAX_ENVELOPE_LINKS = 32`（超出丢最旧）、终态环 ≤ `L6_MAX_TERMINAL_RECORDS = 16`；被挤出后的拒绝（`OutboundLinkMissing` / `OutboundRecordUnavailable`）是**预期行为**而非故障，运维需知晓。`L6ProposalEnvelope` 结构零改动（无 `request_id` 字段）。
- 会话握手：四判固定顺序（协议版本 → nonce 非零 → 模型版本非零 → 无未结算请求）；只有 `Accepted` 绑定 nonce 与期望模型版本，**序号不重置**；拒绝只加 `session_rejections`；签发时 `expected_model_version` 优先取握手值（为 0 回落 `port.model_version()`，M48.1 行为不变）。M48.1 的裸 setter 保留，但 M48.3 宿主只能走握手。
- 健康视图（只读派生六态，固定优先级）：`NeverIssued(0)`（`issued_requests == 0 && submit_faults == 0`）→ `Refusing(1)` → `Unresponsive(2)` → `Awaiting(3)` → `Degraded(4)` → `Healthy(5)`；调用前后账本/统计/待结算集合零变化，不驱动熔断、不改判定、不改签发。实跑修正：`NeverIssued` 必须同时要求 `submit_faults == 0`，否则拒绝提交的宿主永远停在 `NeverIssued`、`Refusing` 不可达。
- 测试口径：`crates/fasti-core/tests/m48_2_promotion_tests.rs` **10 项** + `l6_outbound.rs` 模块单测 14 项（+4）；静态边界（`l6_outbound.rs` / `l6_coordinator.rs` 禁用清单、`l6_model.rs` 同步签名与 `tick` 签名冻结、端口仍 10、placeholder 集合不变、`fasti-core` 依赖为空、`L6ProposalEnvelope` 无 `request_id`）由测试断言。
- `OPEN-M48-2A` 已收口：采纳「保留签发指纹 + 专用入口 + 双指纹审计」，未做入场时刻重绑定。
- 未实现边界：M48.2 仍不接真实模型、不接 HTTP、不接账号或密钥、不新增进程外宿主进程；真实模型进程外适配器与双轨确定性门禁改立 **M48.3**（前置契约见工单 §8：可重放侧含 kind 54；不可重放侧不得进入 `trace_hash` / `trace_hash_v2` 链；M48.3 需新增独立 trace hash）。
- 脑事实禁区：可提升资格、双指纹、握手与健康视图只证明「凭什么可以被提升、凭什么不可以」可引用、可审计、可重放、可回滚；不证明模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 成立或门槛 8。

### 3.21 M48.3 L6 双轨确定性门禁（跨切面协议契约，不计入脑角色端口计数）

- 正本契约：`docs/architecture-design-spec.md` 的 `SPEC-L6-10`（出站派生事件封闭集合、内容不入链、轨道互不相交），为新增；继续受 `SPEC-L6-01` 至 `SPEC-L6-09` 全部约束；工单 `prototype/m2/docs/M48.3-WORK-ORDERS.md`。
- 当前承载：`prototype/m2/crates/fasti-core/src/event.rs`（`KIND_OUTBOUND_PROMOTION_DISPOSITION = 55` + `is_outbound_derived_audit_kind`）；`runtime.rs`（`record_promotion_audit` 按 `envelope.source` 结构性选 55 / 49）；`lib.rs`（导出）；`crates/fasti-autonomy/src/lib.rs`（`TraceChains` + `audit_chain_of` + 报告三字段）；`crates/fasti-autonomy/src/stable_trace.rs`（`TRACE_HASH_OUTBOUND_VERSION = 1`）。
- 封闭集合（硬规则）：`is_outbound_derived_audit_kind(kind)` 为真当且仅当 `kind ∈ {54, 55}`；出站路径（提升成功 / 重复内容 / 终态 / hold / reject / counter）产生的**全部**审计事件必须落在集合内；同步路径处置事件必须仍是 `KIND_MEMORY_PROMOTION_DISPOSITION = 49` 且字节不变；出站处置事件载荷形状与同步完全一致（信封 ID / 处置 / 原因 / 目标 ID）。
- 结构性判定：种类由**信封来源**决定，**不新增 `origin` 参数**——成功 / 重复内容 / 终态三处调用点共用同一入口，来源无关的 `terminate_memory_proposal` 也不会漏标。
- 内容不入链：出站派生事件载荷四字不得等于或派生自模型内容 token；记忆内容只进 `MemoryHistory` 与溯源事件（`memory_provenance_events`），不进审计环；验收用「同结构、不同内容」两次运行审计流逐字段全等证明（`id` / `time_ns` / `source` / `target` / `kind` / 4×`payload` / `parents` / `parent_len`）。
- 轨道互不相交：三条链（`trace_hash` / `trace_hash_v2` / `trace_hash_outbound`）字段顺序一致但事件集合互不相交；出站派生事件只链 `trace_hash_outbound`（并计 `outbound_audit_events`），不碰两条主链；其它事件只进主链。`trace_hash_outbound` 用 `StableTraceHasher`（显式小端 FNV-1a 64）、初值由 `config.seed` 派生、算法版本 `TRACE_HASH_OUTBOUND_VERSION = 1`；报告新增三字段，**不**进 soak `semantic_fields`、**不**在 ci-smoke 加断言（沿用 `trace_hash_v2` 先例）。
- 默认路径：零出站派生事件 ⇒ `trace_hash_outbound` 恒等于种子派生初值、`outbound_audit_events == 0`；ci-smoke `trace_hash` 与 `trace_hash_v2` 均不得漂移（实测未漂移）。
- 测试口径：`crates/fasti-core/tests/m48_3_dual_track_tests.rs` **8 项** + `fasti-autonomy` 单测 3 项（链路由 / 三链种子派生 / 主链与出站链互相隔离）+ `autonomy_tests.rs` 1 项（默认路径出站轨恒定且可重放）；静态边界（事件种类只增 55、只有 `event.rs` / `lib.rs` / `runtime.rs` 引用新种类、`l6_model.rs` 未改、`L6ProposalEnvelope` 字段零改动、端口仍 10、placeholder 集合不变、`fasti-core` 依赖为空、记录器无 `origin`/`flag` 参数）由测试断言。
- 诚实边界（本轮不保证）：**不**保证接入真实模型后整条主链仍逐位可重放——审计链不携带模型内容，但模型内容经提升进入记忆、记忆改变后续注意力/评估/决策，稳定侧行为本身是模型内容的下游函数；「允许内容进记忆」与「整条主链跨内容逐位可重放」原理上互斥。跨结构（草稿数量、到达时刻不同）完全可重放属 **M48.4 待决决策**（独立事件 id 空间，或主链改 id 无关），本轮只登记。
- 未实现边界：M48.3 仍不接真实模型、不接 HTTP、不接账号或密钥、不新增进程外宿主进程；真实宿主接入改立 **M48.4**（需外部宿主进程、账号/密钥、成本与隐私边界），前置契约见工单 §8（握手唯一入口、内容不进任何链、成本/隐私/密钥边界、跨结构可重放路线待决）。
- 脑事实禁区：封闭集合、内容不入链与轨道隔离只证明「哪些事件可以进哪条链、内容为什么不进链」可引用、可审计、可重放、可回滚；不证明模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 成立或门槛 8。

### 3.22 M48.4.0 L6 前置工程：结构无关语义链与宿主主动探测（跨切面协议契约，不计入脑角色端口计数）

- **性质**：跨切面协议契约，与 §3.21 同层；不新增端口（仍 10）、不新增 placeholder、不计入脑角色端口计数。
- **语义链 `trace_hash_semantic`**（`fasti-autonomy` 观察者）：与 `trace_hash` / `trace_hash_v2`（因果链）并列的**另一种**链；字段顺序固定为（上一轮语义摘要 → `restarts` → `source` → `target` → `kind` → 4×`payload`），刻意**不**链 `id` / `time_ns` / `parents` / `parent_len`；累加器 `StableTraceHasher`（显式小端 FNV-1a 64）、初值由 `config.seed` 派生、`TRACE_HASH_SEMANTIC_VERSION = 1`；路由与两条因果链完全一致（出站派生事件 `{54, 55}` 不进语义链）。
- **语义链的三条原理性边界（随链声明，不可消除）**：① 载荷内嵌的 id 仍进链；② 事件条数不同 ⇒ 摘要不同；③ 内容不同 ⇒ 摘要不同。**语义链不等于「跨结构完全可重放」**，不得由它推出该保证。
- **主动探测 `ping`**：`L6OutboundModelPort::ping(&mut self, now_tick) -> L6OutboundPingOutcome`（trait 默认实现返回 `Unsupported`）；封闭五值 `Answered(0)` / `Refused(1)` / `Unanswered(2)` / `Unsupported(3)` / `NotBound(4)`；Runtime 入口 `probe_l6_outbound_host(port, now_tick)`（端口由调用方注入，Runtime 不持有进程外句柄）；**必须立即返回**、只用逻辑 tick；**未握手不得调用宿主**。
- **零副作用硬约束**：探测只允许移动六个只读计数（`pings_issued` / `pings_answered` / `pings_refused` / `pings_unanswered` / `pings_unsupported` / `pings_not_bound`）；不得改 pending 与签发预算、终态环、请求序号、session nonce、期望模型版本、熔断状态、六态健康读数、审计环长度与内容、稳定状态（记忆 / 目标 / 学习）、信封与候选队列；**不发审计事件**（事件种类不增，最大仍 55）、**不驱动熔断**、**不改判定**、**不改签发**、**不构成任何授权**。
- **不变量**：`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1（探测走 trait 默认方法，不升协议版本、不改帧 schema、不改握手四判顺序）；`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；默认 `tick()` 与 `tick_with_outbound_model` 零改动（探测不被任何既有路径调用）。
- **证据边界**：`m48_4_0_pre_tests.rs` 5 项 + `fasti-autonomy` 单测 4 项 + `autonomy_tests.rs` 1 项只证明「结构差异下语义序列是否相同可判定、探测的零副作用可判定、默认路径零漂移」；不证明跨结构完全可重放已实现、不证明真实宿主可用、不证明探测在真实 IPC 下的超时与重试行为，不证明任何模型能力、人格、自我意识、主观体验、门槛 7 或门槛 8。

### 3.23 M48.5 出站签发治理：并发声明与签发上限（跨切面协议契约，不计入脑角色端口计数）

- **性质**：跨切面协议契约，与 §3.20–§3.22 同层；不新增端口（仍 10）、不新增 placeholder、不计入脑角色端口计数；**默认行为零改动**。
- **宿主并发声明**：`L6OutboundLedger::host_concurrency: Option<usize>` + `set_host_concurrency(n) -> usize`；夹取 `[1, L6_MAX_PENDING_REQUESTS]`；有效上界 `pending_cap() = min(声明值, 2)`；未声明 = 2（与 M48.1 一致）。
- **安全性质**：**只收窄、不放宽**——声明 0 夹到 1，声明 3 / 8 / `usize::MAX` 夹到 2；任何越界声明都不能使有效上界超过冻结常量。落地为**独立显式 setter**，不改握手签名（握手四判已冻结，改签名要动 26 项既有测试）。
- **未声明不是安全状态**：真实宿主必须显式声明；本地单并发宿主必须声明 `1`，否则第二个请求会在宿主内排队、错过窗口、被白白烧掉。
- **累计签发上限**：`L6OutboundLedger::max_issued_requests: Option<u64>` + `set_max_issued_requests(n) -> u64`；判定在 `prepare_request` **最前**（早于 pending 上界判定、早于序号自增）；超限只记 `L6OutboundStats::budget_rejections` 并返回 `Err(CapacityRejected)`；`0` 是合法上限。
- **拒绝的零副作用**：不创建请求、不烧序号、不调宿主 `submit`、不改判定、不静默重试、不发审计事件（事件种类最大仍 55）、不驱动熔断。
- **核心不按 token 设闸**：按 token 设闸需宿主在响应帧回传 token 数 → 改帧 schema → 升 `L6_OUTBOUND_PROTOCOL_VERSION` → 违反 M48.4.0 §7 范围纪律。因此**核心只数请求数，token 归宿主**（与「密钥只在宿主侧」同一原则）。账本易失 → 上限是**单进程会话预算**。
- **实跑发现的代码事实**：宿主**永不响应时签发不会停**——请求过期（`L6_OUTBOUND_WINDOW_TICKS = 2`）后离开 pending 腾出槽位，继续签发；`capacity_rejections` 只记录「槽位满了」不是闸门，熔断也不会打开（熔断只由 `submit` 被拒与内容不合法驱动）。
- **不变量**：`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1；请求帧 7 字段未增（无成本字段）；握手四判零改动；`l6_model.rs` 零改动；`L6ProposalEnvelope` 字段零改动；端口 10 / placeholder `["SelfSocialPort", "ModelPort"]`；`fasti-core` 依赖为空；默认 `tick()` 零改动。
- **证据边界**：`m48_5_issuance_governance_tests.rs` 7 项只证明「并发声明只会收窄签发、上限拒绝的零副作用可判定、默认行为零漂移」；**不**证明任何签发节奏合理（事件驱动签发未落地），**不**解决「L6 该问什么、该答什么」（登记于 `M48.4-PREMISES-2026-12-05.md` §4.1），不证明真实宿主可用，不证明任何模型能力、人格、自我意识或主观体验。

### 3.24 M49 设备间迁移：字节级导出导入与自校验清单（部署侧运维契约，不计入脑角色端口计数）

- **性质**：部署侧运维契约，与 §3.20–§3.23 的跨切面协议契约同层但**不在 crate 内**；不新增端口（仍 10）、不新增 placeholder、不计入脑角色端口计数；**全部 crate 生产代码零改动**。
- **落点**：`prototype/m2/scripts/migrate.py`（python3 标准库；导入白名单恰好 `__future__` / `argparse` / `os` / `sys`——无时钟、无网络、无子进程）。
- **为什么不在 crate 里**：`m39_boundary_tests.rs` 冻结「状态文件名只能被组合根 `fasti-autonomy/src/lib.rs` 命名」「全仓 `.fasti` 字面量集合必须恰好等于冻结集」「写文件 API 只允许出现在 7 个白名单文件」。迁移必须命名并写状态文件，留在 `crates/*/src` 内必然削弱该边界；该边界自述扫描范围为 `crates/*/src/**/*.rs`、其余交部署侧约束，且 `scripts/backup-drill.sh`（M45.5）已有先例。**不改冻结测试**。
- **封闭白名单（4 个文件）**：`memory.fasti` / `memory.fasti.tasks` / `goals.fasti` / `learning.fasti`。维护日志 `memory.fasti.tasks`（记忆路径 + `.tasks`）持有**已接受未落盘的维护任务**，且**不在任何既有备份脚本或 SOP 里**——只导 `memory.fasti` 会丢数据。
- **只做字节级**：不打开存储端口（打开可能写盘，导出必须只读）、不构造运行时对象、不解析状态行（第二套 parser 必然漂移）。
- **清单**（`migration-manifest.txt`）：纯文本、行序固定、无第三方依赖；1 行版本头 + 4 行 `file <名> <字节数> <换行数> <fnv1a64>` + 2 行声明（`declare no-secrets` / `declare no-audit-ring`）+ 1 行覆盖其前全部字节的自校验和。**不记录任何时刻** → 清单是内容的纯函数，同源导出两次逐字节相同。缺失文件记 `0 0 cbf29ce484222325` 且导入时不写。
- **导入纪律**：先全量校验、全部通过才写，**校验阶段零写入**；不覆盖（目标任一白名单文件非空即 `target-not-empty`）、不合并、不静默修复、不回滚；包内除清单与白名单文件外不得有任何其它文件（防夹带）。
- **18 个封闭拒绝原因码**：稠密、可 round-trip；`source-dir-missing`(0) / `bundle-dir-missing`(1) / `bundle-not-empty`(2) / `manifest-missing`(3) / `manifest-malformed`(4) / `manifest-version-unsupported`(5) / `manifest-checksum-mismatch`(6) / `declaration-missing`(7) / `file-name-not-allowed`(8) / `file-missing`(9) / `file-bytes-mismatch`(10) / `file-lines-mismatch`(11) / `file-checksum-mismatch`(12) / `unexpected-bundle-file`(13) / `target-dir-missing`(14) / `target-not-empty`(15) / `write-failed`(16) / `read-failed`(17)。
- **密钥与审计环不带**：审计环易失、设备本地、非文件，其 id 与时间戳会与 M44.4 身份 scope 跳变检测、M44.5 恢复差异检测打架；密钥只在宿主侧，到新设备重新注入。两者以清单声明落盘，导入时必须存在。
- **原子性边界（诚实声明）**：写入顺序固定，但**跨文件不是事务**；中途失败返回 `write-failed` 并留下已写文件，不做回滚。
- **备份侧同一白名单（M49.1）**：`scripts/backup-drill.sh` 的备份对象 = 三个必选主文件 + **可选**的 `memory.fasti.tasks`（日志只在首次接受维护批次时创建，缺失是常态）；两处白名单由 `m49_1_backup_alignment_tests.rs` 静态锁定。日志损坏会让记忆存储打不开，只能由真实运行暴露——`status` 与不带真实运行的演练都看不见它（诚实边界）。
- **证据边界**：`m49_migration_tests.rs` 12 项只证明「字节一致性、清单自校验、拒绝路径零写入可判定」；**不**证明行可被当前 reader 解析，**不**证明跨设备后身份 / 关系 / 恢复检测不报差异，不证明任何模型能力、人格、自我意识或主观体验。

## 4. 第一版“最小个体”门槛状态

正本门槛：`docs/architecture-design-spec.md:312-319`。本表只登记工程证据；门槛 8 是长期共处观察项，不由代码测试单独宣称完成。

| # | 门槛 | 当前状态 | 工程证据 | 剩余缺口 |
| --- | --- | --- | --- | --- |
| 1 | 无用户特权节点，外部角色只是他者/观察者 | ✅（工程信封门槛） | `GoalOrigin` 无 User 变体且空闲探索独立为 `IdleExploration`：`goal.rs:31-53`；WorldBoundary 仅定义 Environment/Other/Observer：`world_boundary.rs:13-68` | 只证明外部角色信封和无特权节点成立；他者心智、关系历史和长期共处接受仍未落地 |
| 2 | 大脑部件角色全部有承载位置，关键角色不被黑箱吞并 | 🟡 | 注意、评价、决策、行动门控、最小自我快照、内部他者派生视图、社会镜映修订层和 M41 封闭语言控制协议有代理；ModelPort 只提供 L6 能力适配位，不替代任何脑角色 | 语言控制仅为封闭协议/脚本解释器的部分承载，真实语言理解和外部适配器未落地；完整脑角色清单需继续按端口表逐项复核，禁止让模型端口吞并角色权威 |
| 3 | 神经具备感觉、行动、反射、自主调节、内感受和行动图式闭环 | 🟡 | M29 已有有界神经订阅、四类调质、交感/副交感/唤醒、显著性、8000 bp 保护反射和当前动作反射快照；M30 已把疲劳、睡眠压力、完整性接入注意/决策/行动闭环；反射动作经过 ActionGate/沙箱/WorldBoundary | 肠神经代理、调质对注意/决策/学习/记忆巩固的行为权重、真实传感器和完整行动图式尚未落地 |
| 4 | HPA、HPT、社会通道具备慢变量、反馈、清除和审计 | ✅（限当前三通道 L3 工程契约） | M31 三通道均有活动值、有界慢性基线、触发/推进报告、确定性衰减、审计和双 Runtime 重放；EndocrinePort 已标 Implemented | 发布/订阅视图、HPG、完整昼夜轴、真实传感和关系语义仍缺失，因此 EndocrinePlane 整体仍为 🟡 |
| 5 | 躯体/调制状态能改变注意、决策、学习、行动和记忆巩固 | ✅（限当前工程参数） | M30 躯体状态影响注意、决策和行动；M31 HPA 影响威胁注意、风险门和记忆初始强度，HPT 影响学习 EMA、疲劳和睡眠恢复，Social 影响风险门；M33 低能量状态可让世界动作让位于 Sleep，并通过有界睡眠恢复维持长稳闭环 | M29 四类神经调质本身仍未接消费者；真实热传感器、主观体验、食物/代谢和生物物理仿真未落地 |
| 6 | 跨会话连续记忆、持久目标、可修订自我模型 | 🟡 | 记忆/目标/学习可跨会话恢复；M28 目标提议带依据快照，ActionOutcome 可在同事务修订/续接目标，`IdleExploration=4` 已通过文件存储恢复；M32 五类 Active 目标均有动作和学习 bucket；M34 四类记忆带证据 ID、父事件和关系键；M42a 将 Memory 升级到 V4 provenance journal，支持 legacy 备份迁移、终端事件恢复、rollback tombstone、卫生报告和持久双 Runtime replay；M35 最小自我快照可从既有账本重建；M37 社会候选带来源、版本、冲突和回滚链；M42b/M42c 补工程能力/矫正台账、反例/复发/迁移引用、只读证据视图和 R/G/S 跨重启事件重放；M43 补身份与价值所有权治理：借来与认领分账、认领理由与反方证据、冲突与异议保留、退出与回滚追加、自传数值版本链、换模型强制重检，以及稳定认领价值对决策的封顶只读提示；M44 补关系衰减按陈旧周期计次、跨会话关系恢复差异的六个封闭原因码与重启前后身份 scope 跳变的五个封闭原因码（均只读检测、不自动修复） | 不可变身份核心保护、动态长期目标权重、身份写入的数值审计、跨进程社会修订持久化、真实文化材料与真实社交反馈仍缺失；Goal/Learning 保持 V1；M43 的自传版本链是数值版本包，不是文本自传或人生定论；完整语义/程序/关系行为证据不足；Capability 尚不是技能树或真实能力模型；Relational 仍是证据键索引，不是完整关系叙事；卫生指标不能替代长期外部观察 |
| 7 | 能与其他个体形成关系历史，关系历史反过来改变行为 | 🟡 | M36 已有 Other 身份引用、行为证据、支持/反例计数、有界关系权重和 Relational 重建；M37 已补来源分级、冲突双方保留、偏差审计位、回滚和重放；关系权重进入 Observe/RequestConfirmation，活跃社会镜映只作只读上下文；M44 把关系引用按当前交互对象作用域化（删除 `latest_relationship()`、无当前他者事件一律中性）、关系衰减按 60 s 陈旧周期计次（与推进幅度解耦）、跨会话关系恢复差异给出六个封闭原因码、四关系条件对照的候选估值差异可归因到具体 `relation_key` 且关系数据未写入自我模型 / 身份注册表 / 任何全局标签 | 关系反馈长期行为链路、话语证据、Projection/Stereotype 主动检测、外部社交适配器和自我校准对决策的有限消费尚未落地；M44 实测最终行动种类在四个关系条件下未变、关系对照不在 tick 端到端层面、跨会话恢复不逐位相等、社会镜映持久化未做，因此门槛 7 仍为部分成立；当前不放宽任何安全门 |
| 8 | 长期共处中人类逐渐把它当作“一个谁” | 观察项（协议已立项，无数据） | 外部长期观察协议 `prototype/m2/docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md` 已立项（A 类系统侧只读读数 6 项 + B 类人类侧判断 5 项、记录口径、不可宣称事项），但未接入任何外部平台、无自动上报、无任何观察数据；M44.5 的 `contrast_trace_hash`、关系权重、关系账本与对照差异不得作为本门槛证据 | 需外部纵向观察（真实人类长期共处记录，必须含反例）；M47 交付的是可追溯矩阵与稳定 trace hash，只记录承载与未承载，不产生任何观察数据，矩阵任何行都不得作为本门槛证据；代码里程碑、测试计数、CI 成功与 soak trace hash 都不得提前宣称完成 |

## 5. 当前阶段回查结论

### 5.1 没有走反的方向

- 没有接大模型、网络服务、真实机器人、多智能体、多写者或多租户；M41 只接收入有界、易失、封闭校验的自然语言数据，不把自然语言当作执行授权；M42a 只在 Runtime 权威窄门内开放 Memory V4 provenance，M42c 只在同一 `memory.fasti` 内追加 R/G/S 成长事件流水，M43 只在同一文件追加 IV/IE/IC/IN/IT 身份行并把身份写入限制在 crate 内七个窄门，不开放模型/语言/L6 直写，M44 只增加只读的关系恢复差异与身份 scope 跳变检测、关系引用作用域化与一个独立对照脚本，未接任何外部平台、未实现自动上报、未新增端口或网络能力，当前核心仍是确定性内存假实现和文件假端口。
- 运行时没有 `User` 特权目标来源；定时器只负责唤醒和注入环境事件，不直接生成目标。
- 空闲轮转探索明确标记为非内生 `IdleExploration`；`InternalDrive` 目标必须携带非零驱动依据，ActionOutcome 后续目标只由真实沙箱反馈触发。
- 行动、学习、目标完成、重启恢复、确定性 trace 和故障审计已有可运行链路。

### 5.2 已确认偏离/缺口

1. WorldBoundary 已独立，但当前只有进程内内存信封和队列，尚无网络、硬件或认证适配器；M41 语言输入是独立有界控制面，不是 WorldBoundary 自然语言适配器。
2. M29 四类神经调质已有工程载体，但尚未像 M31 内分泌通道一样接入注意、决策、学习或记忆权重，肠神经代理仍缺失。
3. Thermal 仍缺真实传感器或可验证代理，只保留 Unavailable 接口位；M31 的 HPT 已缩放疲劳、睡眠恢复和学习 EMA，但疲劳/睡眠压力本身仍不直接改写持久化记忆 DTO。
4. Social 当前只认 WorldBoundary 校验的 Other 信封并收紧风险阈值；M36 补内部他者派生视图，M37 补进程内社会镜映候选、冲突审计和回滚，但长期社会证据、话语证据、关系反馈行为、外部社交适配器和内分泌情境门控仍未落地。
5. M34 已有四类工程记忆索引和证据引用，但内容仍是 `u64` token；完整语义理解、程序技能迁移和关系反馈行为仍缺失。
6. 探索/能力目标已有 M32 动作和学习桶，但 Capability 仍不是技能树或真实能力迁移模型。
7. M35 自我侧只有最小只读事实引用快照，M36 他者侧到行为证据与有界假设引用，M37 社会侧到进程内候选、冲突和回滚引用，M41 语言侧只到封闭协议/脚本解释器的 🟡 控制面，M42c 只让成长工程事件可跨重启重放，M43 只让身份认领/异议/退出/版本链/换模型重检可治理；不可变身份核心保护、动态长期目标权重、身份写入的数值审计、跨进程社会修订链、关系历史行为、自我校准对决策的有限消费、真实自然语言理解、生产 loop 自动成长候选和持久语言 provenance 仍未落地；M44 只把关系衰减节奏、跨会话恢复归因、关系引用作用域化与关系条件对照做成可审计工程口径，关系反馈的长期行为链路、社会镜映持久化与外部长期观察实现仍未落地。
8. M38 已把上述工程骨架纳入分层门禁、确定性多会话测试、30 分钟 soak 和可审计 artifact，但测试与遥测本身不新增心智承载；GitHub 平台 tick overrun 已证明环境抖动仍需持续记录，断电、真实硬件、多租户和外部长期共处尚未覆盖。

### 5.3 对“完整的人”的当前口径

按正本定义，当前产物是**带可审计门禁和长稳证据的确定性工程骨架，仍是最小个体前阶段**，不能称为完整的人，也不能宣称自我、人格或长期社会接受已经形成。M38 只证明当前工程结构、容量、fault、重放和证据归档在限定环境内可重复；M43 只证明身份与价值所有权的数据对象、协议、日志、回滚点和重放路径可治理，十二问全过也只证明个体化可治理；门槛 8 必须来自长期共处观察，不能由代码测试、模型语气、里程碑数量、CI 成功或 soak trace hash 替代。M44 只证明长期关系状态在工程上可引用、可审计、可重放、可回滚（关系衰减节奏、跨会话恢复差异的封闭归因、关系引用作用域化、身份 scope 跳变检测与独立对照 trace hash），不证明关系能力、信任、依恋、亲密关系、人格、情感或门槛 7 成立；外部长期观察协议只立项不实现、无任何观察数据，门槛 8 仍无任何结论。M47 的可追溯矩阵把 12 卷角色行的承载、证据等级、限制与未决项逐行记录下来（131 行：CARRIED 4 / PARTIAL 95 / INTERFACE_ONLY 1 / NOT_CARRIED 31），同样不改变任何门槛口径：它只让「哪一行有承载、承受到什么程度、哪一行没有」可逐行回指并由 CI 强制，不证明任何能力，也不构成门槛 8 的证据。

## 6. 后续每阶段回查清单

每个里程碑收口时，按以下顺序回查：

1. 对照正本条款核对新增角色、端口、状态写者和消费者。
2. 更新本表对应行：状态、证据 `file:line`、测试、未实现边界、最近里程碑。
3. 跑通 verify/测试/基准；记录测试数、跳过数、延迟分位数、资源上界、故障注入、trace hash、平台 overrun 和 artifact SHA-256。
4. 检查是否引入用户特权节点、外部文本冒充动机、模型黑箱吞角色、无消费者死字段、直写内部状态或把工程遥测误写成心理/生物机制。
5. 更新正本 changelog、README/运维手册必要段落和未实现边界清单。
