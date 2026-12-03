# M31 工单：内分泌慢变量反馈闭环

- 日期：2026-12-03
- 阶段：阶段 B｜身体—调节—行动闭环
- 上一里程碑：M30 躯体状态消费者接线或裁剪
- 当前基线 HEAD：`890a4a1f04027ec6e3d13c76a8f66314b1206950`
- 主仓库：`/home/user/fasti-redesign-docs`
- Rust 工程：`/home/user/fasti-redesign-docs/prototype/m2`

## 1. 现场重读结论

### 1.1 架构正本硬约束

【实读】`docs/architecture-design-spec.md` 第 3.3 节要求第一版保留 HPA、HPT、催产素/加压素社会通道三类慢调节；第 4 节要求慢变量具备独立时间常数、上升曲线、衰减曲线、清除机制和长期基线偏移，只发布参数，不输出恐惧、愤怒、信任、爱等心理标签。慢变量只能通过触发和逻辑时间推进变化，相同事件序列必须可重放。

### 1.2 M31 开工前代码事实

【实读】`crates/fasti-core/src/endocrine.rs` 当前只有：

- `EndocrineSnapshot { hpa, hpt, social }` 三个 f64 活动值；
- `EndocrineState::trigger` 只做非负累加和 1.0 饱和；
- `advance_ticks` 按固定指数回到写死基线 HPA=0.1、HPT=0.5、Social=0.5；
- 单元测试只覆盖 HPA 上升/衰减和负数拒绝。

【实读】Runtime 目前只在世界威胁事件中触发 HPA，并写 `KIND_ENDOCRINE_TRIGGERED`；HPT 和 Social 没有 Runtime 来源。EndocrinePort 已有 snapshot/trigger/advance trait，但没有行为消费者：Attention、Decision、Learning、Memory 和 Somatic 都不读取 HPA/HPT/Social。

【实读】M30 后 Attention 已支持疲劳/睡眠压力纯 bp 输入，Decision 已支持疲劳、睡眠压力和完整性保护，LearningLedger 的 EMA 学习率使用固定 `FAST_ALPHA_BP=500`、`SLOW_ALPHA_BP=100`，MemoryHistory 新记录固定初始强度 5000 bp。

## 2. 路线拍板：三类通道区别处理，社会通道只认真实世界信封

【大白话】HPA 就像“警戒偏置”，让威胁更容易被看见、高风险动作更保守、威胁记忆刻得更深；HPT 就像“代谢节奏旋钮”，影响注意唤醒、动作疲劳成本和学习 EMA 快慢；Social 先只承认经 WorldBoundary 校验的 Other 社会事件，因为现在还没有关系历史，所以它只能提高戒备阈值，不能解释成信任或爱。

### 2.1 HPA

- 来源：世界事件威胁值；动作失败不重复触发，避免同一失败双重记账。
- 消费者：
  1. Attention 只对带威胁评价的候选增加有界显著性偏置；
  2. Decision 收紧高风险候选阈值，最低从默认 0.2 收到 0.1；
  3. MemoryHistory 世界事件初始编码强度从 5000 bp 有界提高到最高 7500 bp。
- 边界：不生成恐惧/愤怒标签，不改变 M29 反射阈值；M29 反射仍由 NeuralPlane 8000 bp 硬阈值裁决。

### 2.2 HPT

- 来源：高威胁事件产生小幅急性唤醒上调；高疲劳/高睡眠压力产生小幅下调；睡眠调节向稳态基线恢复。
- 消费者：
  1. Attention 通用唤醒偏置，高于基线最多 +1000 bp，低于基线最多 -1000 bp；
  2. LearningLedger EMA 学习率按 HPT 在 50%–150% 间有界缩放；
  3. 动作疲劳负载按 HPT 反向缩放，低 HPT 时同一动作更容易累积疲劳；
  4. 睡眠疲劳恢复按 HPT 在 75%–125% 间有界缩放。
- 边界：HPT 只调参数，不与单一情绪绑定，不直接做生物物理激素分子仿真。

### 2.3 Social

- 来源：只接收经 WorldBoundary 校验、`observer_role=Other`、`observer_id != 0` 且 `content != 0` 的世界事件；Environment/Observer 不触发 Social。
- 消费者：Decision 将 Social 高于稳态基线的部分映射为更保守的风险阈值，最低从 0.2 收到 0.15。
- 显式不做：没有关系历史、他者模型或情境门控前，不输出亲近/信任/爱，也不放宽 ActionGate 或风险门。M36 以后再接入关系证据方向。

## 3. 冻结工程设计

### 3.1 EndocrineState

新增稳态和慢性基线：

- Home setpoint：HPA 0.1、HPT 0.5、Social 0.5。
- 慢性基线范围：HPA `[0.1,0.3]`，HPT `[0.4,0.6]`，Social `[0.4,0.6]`。
- 每次 trigger 只把强度的 2% 缓慢计入慢性基线，避免单次事件永久改写人格。
- 活动值按原时间常数向动态基线衰减；慢性基线按 0.9999/tick 缓慢回稳态。
- 新增 `EndocrineTriggerReport` 和 `EndocrineAdvanceReport`，记录前后值、基线和 tick。
- 新增内部调节方法供 Runtime 调整 HPT；EndocrinePort 外部仍只允许非负 trigger，不提供任意直写。
- 新增 `KIND_ENDOCRINE_ADVANCED` 审计事件，记录逻辑时间推进后的活动值和慢性基线。

### 3.2 Attention

新增纯数值结构：

- `EndocrineLoad { hpa_bp, hpt_bp, social_bp }`。

规则：

- HPA 对 `appraisal.threat_bp > 0` 的候选增加最多 1500 bp 威胁警戒偏置；
- HPT 相对 5000 bp 基线产生 `-1000..=1000 bp` 唤醒偏置；
- M30 疲劳折减、睡眠窗和原始 Appraisal 语义保持不变；
- Attention 仍不直接依赖 EndocrineState，只接收 Runtime 同步的 bp 纯值。

### 3.3 Decision

`PlanState` 新增：

- `hpa_bp: u16`
- `social_bp: u16`

规则：

- HPA 风险阈值：`0.2 -> 0.1` 线性收紧；
- Social 风险阈值：高于 5000 bp 时 `0.2 -> 0.15` 线性收紧；
- 最终阈值取二者更保守值，再与 M30 低完整性规则合流；
- 只影响高层候选，不阻断 M29 反射，也不替代 ActionGate。

### 3.4 Learning 与 Memory

- 新增 `LearningRateProfile { fast_alpha_bp, slow_alpha_bp }`。
- `LearningLedger::apply` 保持默认速率；新增 `apply_with_rate` 供 Runtime 按 HPT 传入有界缩放后的 EMA α。
- HPT 学习率因子范围 50%–150%：基线 5000 bp 对应 100%。
- MemoryHistory 新增 `write_with_strength`，普通写入仍固定 5000 bp；Runtime 世界威胁记忆按 HPA 有界提高到 5000–7500 bp。

### 3.5 Runtime 接线

- 每个 Attention 入口前同步 endocrine bp。
- `decision_context` 写入 HPA/Social bp。
- 世界事件解码 WorldBoundary 元数据：Other 且证据非零才触发 Social。
- 高威胁事件触发 HPA 后，小幅上调 HPT；动作提交后若疲劳/睡眠压力达 M30 阈值，小幅下调 HPT。
- 睡眠调节按 HPT 缩放疲劳恢复，并推动 HPT 回稳态。
- 沙箱动作提交时按 HPT 缩放疲劳负载，并按 HPT 缩放 Learning EMA α。
- 所有 trigger、内部调节和 advance 都进入审计；Runtime 仍是组合根，EndocrineState 是内分泌状态唯一写者。

## 4. 非目标边界

1. 不实现激素分子、受体、腺体或全身代谢生物物理仿真。
2. 不输出恐惧、愤怒、信任、爱、依恋等心理标签。
3. 不实现关系历史、他者心智、声誉、长期承诺或社会模型；Social 只做保守风险参数。
4. 不改变 M29 NeuralPlane 反射阈值、M30 睡眠阈值、ActionGate、WorldBoundary、GoalLedger 单写者和学习账本持久化格式。
5. 不引入网络、线程、异步 worker、自然语言、真实硬件或新磁盘格式。
6. 不让单次事件永久改变基线；慢性基线必须有界并可回稳态。
7. 不把 HPT/HPA/Social 暴露成外部可任意覆盖的直写开关。

## 4A. 实施拍板补充

1. **Maintain 豁免 EndocrineProtection**：维护动作承担损伤修复和系统可运行性保护，不能被偏高的 HPA 参数堵死；豁免只限于高层内分泌风险门，ActionGate、WorldBoundary、SomaticProtection 和沙箱二次门不变。
2. **反射前先更新内分泌来源**：高威胁事件先记录 HPA/HPT/Social 变化，再执行 M29 反射并立即返回；这样 HPT 可确定性影响同一次反射动作疲劳，但反射仍不进入 Attention/Decision 高层风险门。
3. **EndocrinePort 状态升级**：三通道来源、消费者、失败语义、报告和审计已由单元/集成/重放测试覆盖，当前单进程 L3 契约标为 `PortStatus::Implemented`；EndocrinePlane 整体仍为部分承载，因为 HPG、完整昼夜轴、发布/订阅视图、真实传感和关系语义未实现。

## 5. 验收测试

### 5.1 Endocrine 单元

- 三通道 trigger 饱和、非法输入拒绝。
- 活动值按各自时间常数衰减并清除到动态基线。
- 慢性基线只小幅移动、有界，并缓慢回稳态。
- HPT 内部上调/下调和睡眠恢复计算确定。
- bp 映射严格落在 `[0,10000]`。

### 5.2 Attention 测试

- 高 HPA 只提高威胁候选显著性，不提高普通目标候选。
- 高 HPT 提高有效显著性，低 HPT 降低有效显著性。
- M30 疲劳/睡眠语义不回归。

### 5.3 Decision 测试

- 高 HPA 收紧高层风险阈值。
- 高 Social 在无关系历史时只让候选更保守，不产生信任放宽。
- 默认 HPA/Social 基线保持 M30 的 0.2 风险阈值。
- M29 反射路径不经过该高层门控。

### 5.4 Learning/Memory 测试

- 高 HPT 加快 EMA 更新，低 HPT 减慢但均有界。
- 默认 HPT 下学习结果与 M30 固定 α 完全一致。
- 高 HPA 提高威胁记忆初始强度，普通记忆仍为 5000 bp。

### 5.5 Runtime 集成与重放

- Other 世界信封触发 Social，Environment/Observer 不触发。
- 威胁事件触发 HPA/HPT，advance 后产生衰减/基线审计。
- 高 HPA 下高风险高层候选被拒绝，但高威胁反射仍入总线。
- 低 HPT 增加动作疲劳并减慢学习 EMA；睡眠后 HPT 和疲劳向稳态恢复。
- 双 Runtime 相同脚本产生相同 endocrine/somatic/attention/decision/learning 快照和审计序列。

### 5.6 全量验证

必须通过：

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace -- --nocapture
cargo build --workspace --all-targets
```

## 6. 收口记录

- 代码提交：`a4588709643b3999ea6205475df51150214cd5b9`。
- 文档提交：`68db5f17b305a4b0272b04e073eb0d500703527c`。
- 本地验证：通过。`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 均通过。
- 远端 CI：run `47152330883` success，对应 HEAD `50d60062ba09584272fe9a283d327a822e00f9f3`，链接：`https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47152330883`。
- 最终测试数量：308 passed / 0 failed / 0 ignored（166 fasti-core unit + 117 fasti-core integration + 6 autonomy + 19 maintenance）。
- 工作区状态：M31 已完整收口并通过远端 CI；后续按路线图进入 M32 动作-目标-学习对齐。
