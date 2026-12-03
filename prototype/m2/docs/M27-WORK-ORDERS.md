# M27 WorldBoundary 实体层工单与收口记录

- 日期：2026-12-03
- 对应正本：`docs/architecture-design-spec.md` 5.4、5.5、5.7、9
- 前置基线：M26 v0.30，242 项测试通过；WorldPort 当时为 🔌 占位，WorldBoundary 为 ❌ 空白。
- 本里程碑不接：真实网络、自然语言、真实机器人、多智能体、多写者、多租户、真实外部认证或生产级 I/O。
- 后续工具链注记（2026-12-03）：本工单中的 Rust 1.75 失败/修复记录是 M27 当时事实；当前工程已改为固定 Rust 1.100.1，历史记录不回改。

## 1. 工单目标

### M27.1 独立世界边界实体

1. 新增独立 `WorldBoundary`，拥有有界外部输入队列与动作输出队列。
2. 定义环境、他者、观察者三类外部角色信封；不存在特权角色，也不存在可把外部载荷标成内部动机的通道。
3. 固定协议版本，携带观察者 ID、角色、威胁值、内容 token、关联 ID。
4. 对零观察者、非有限威胁值、越界威胁值、协议不符、畸形动作信封和队列容量做显式拒绝。
5. 边界只依赖时钟、事件和端口错误基础类型，不导入 Runtime、注意、决策、行动、躯体、记忆、动机、目标或内分泌实现。

### M27.2 Runtime 组合根接线

1. Runtime 持有 `WorldBoundary`，外部世界事件先经边界校验和入队，再发布到内部总线。
2. 保留 M25/M26 数值型 `inject_world_event` 兼容 API，默认归类为环境事件；新代码使用带信封的 `inject_world_envelope`。`try_inject_world_event` 用 `WorldEventError` 区分边界拒绝和总线背压，不在 `try_*` API 内 panic。
3. 世界事件仍只能形成注意/决策证据，不自动创建或激活目标。
4. 动作仍由决策产生、`ActionGate` 首次授权、沙箱执行前二次门控；二次门控拒绝或动作类型无法识别时不进入 WorldBoundary 输出队列。WorldBoundary 只拥有输出队列和动作信封校验，不执行动作、不生成目标。
5. 输出队列保持有界，容量不足时按既有策略淘汰最早输出并计数；零容量拒绝新输出。

### M27.3 测试与文档

1. 单元测试覆盖信封编解码、FIFO、非法载荷拒绝、有界输入/输出和动作信封淘汰。
2. 集成测试覆盖 Runtime 他者/观察者输入、非法输入不进总线/审计、授权动作经边界输出、畸形动作拒绝、二次门控拒绝不进输出队列和静态依赖禁区。
3. 更新正本、组件注册表、README 和交接件；WorldPort 可从 🔌 升为当前确定性内存实现的 ✅，但不得宣称已有真实外部适配器、网络世界或关系语义。

## 2. 收口实现

### 新增文件

- `crates/fasti-core/src/world_boundary.rs`
  - `WorldObserverRole::{Environment, Other, Observer}`：仅三类外部角色。
  - `WorldInputRequest`：外部输入信封。
  - `WorldBoundary`：有界输入/输出队列、输入/动作拒绝计数、输出淘汰计数和确定性事件构造。
  - `WorldPort`/`WorldInput`/`WorldAction`/`WorldOutcome`：M26 端口契约中的世界端口类型迁入本模块，`port_contracts.rs` 继续重导出以保持兼容。
  - `encode_world_payload` / `decode_world_envelope`：协议版本、观察者 ID、角色和关联 ID 的确定性编解码。
- `crates/fasti-core/tests/world_boundary_tests.rs`
  - 6 项 Runtime/静态边界集成测试，含旧数值 `try_*` API 边界错误不 panic 回归。

### 修改文件

- `crates/fasti-core/src/lib.rs`：导出 `world_boundary` 模块和公开类型。
- `crates/fasti-core/src/port_contracts.rs`：世界端口状态从 Placeholder 改为 Implemented；保留 `InMemoryWorldPort` 作为测试假实现，不把它当生产适配器。
- `crates/fasti-core/src/runtime.rs`：持有 WorldBoundary；新增 `inject_world_envelope` 和 `WorldEventError`；旧 `try_inject_world_event` 保留但显式返回边界/总线两类错误；动作先过二次门控，获准后才由边界接收。
- `crates/fasti-core/tests/contract_tests.rs`：占位端口只剩 NeuralPort、SelfSocialPort。
- `crates/fasti-core/tests/overload_tests.rs`：批处理测试使用无副作用事件类型，避免用畸形世界动作制造测试流量。
- `crates/fasti-core/tests/m24_runtime_tests.rs`：补充二次门控拒绝时 WorldBoundary 输出队列为空的断言。

## 3. 验收结果

本地云主机沙箱执行：

```bash
cargo fmt --all -- --check
cargo test --workspace
```

结果：fmt 通过；workspace 共 **253 项测试通过，0 失败，0 跳过**。

拆解：

- fasti-core unit：136 项，其中 WorldBoundary 单元测试 5 项。
- fasti-core integration：92 项，其中 world_boundary 集成测试 6 项。
- fasti-autonomy：6 项。
- fasti-maintenance：19 项。

### 远端 CI 收口

- M26 workflow 与 M27 提交已推送到 `origin/main`；推送 `.github/workflows/ci.yml` 需要 GitHub OAuth `workflow` scope。
- 首次远端 run `47098339297` 失败于 Rust 1.75 兼容限制，而不是 WorldBoundary 行为测试：`ActionGate::authorize` 在 `const fn` 中做 `f32` 比较，`Payload::f64_at` 在 `const fn` 中调用当时尚未稳定为 const 的 `f64::from_bits`。
- 修复提交 `283fbe5` 将这两个运行时方法改为普通方法；不改变事件线格式、门控阈值、队列容量、FIFO/淘汰或 WorldBoundary 边界语义。
- 后续远端 run `47099648145` 暴露既有维护监督器的 clean-exit stdout 竞态：worker 已退出时，最后一行 `ok\tbye` 可能还没经读取线程转发。修复提交 `12502e1` 在监督器退出前 join 输出线程并排空剩余 stdout；该修复属于 M16 维护进程可靠性补强，不改变 WorldBoundary 语义。
- 本地 Rust 1.75 与当前稳定工具链均完成 fmt/test，253 项通过、0 失败、0 跳过；监督器进程测试连续 10 轮通过，代码收口远端 run `47101495190` 通过。

## 4. 明确未实现边界

1. 当前 WorldBoundary 是进程内确定性内存边界，不包含 socket、HTTP、IPC、硬件驱动或认证。
2. 内容字段仍是数值 token，不接收自然语言文本；语言控制留 M41。
3. Other/Observer 只是外部信封角色，不代表他者心智、关系历史或社会模型已实现；这些仍留 M35/M36 及后续关系里程碑。
4. WorldBoundary 不执行动作；真实执行仍由 Runtime/沙箱和 ActionGate 门控负责。
5. NeuralPlane、SelfSocialPort 仍是 🔌 占位；本里程碑不升级反射弧、调质、自我模型或他者模型。
6. 不引入多写者、网络服务、真实机器人、多智能体、多租户或生产级持久化承诺。

## 5. 下一里程碑入口

- M28：MotivationPort 依据审计与目标提议下沉，补齐目标修订链路。
- M29：NeuralPlane 订阅隔离、反射弧和四类调质。
- M35/M36：自我/他者语义与关系历史。
