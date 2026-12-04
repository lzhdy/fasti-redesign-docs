# 外部架构评审闭环备注

- 日期：2026-12-04
- 基线：`ff7b640ea9638bcd53dc4bc045e86c7c5915acf5`
- 输入轮次：外部评审 v1、v2、v3 终版、终审勘误与收尾
- 状态：评审闭环；后续按工单复现和验收，不再产生 v4

## 1. 收尾定性

v3 是“已核验事实 + 待复现 backlog + 长期观察协议”的工程输入清单，不是目标达成证明。已本地核验的小缺陷可按 M37.5/M38 排期；未逐行复核项先补最小复现；M40 只冻结 L6 端口和候选协议，不开放稳定层直写；M42a 才处理持久来源 schema 和指标；门槛 8 仍归 M44 前的外部长期观察协议。

## 2. 四轮收敛结论

L6 模型先只读、只生成有界候选；Runtime 保持唯一事实写者；任何先验 promotion 都必须有来源、版本、证据、父事件、有效期、处置状态和回滚路径。

工程上统一使用以下边界：

1. L6 提供语言理解、状态摘要、候选目标、候选计划、候选动作和弃权建议。
2. L6 不拥有事实裁定权、稳定层写入权、SelfModel 修订权或动作授权权。
3. L6 不得持有事件 `Publisher`，不得直连 Memory/Goal/Learning/Self/Other/SocialMirror 存储实现。
4. L6 可以提交 `GoalProposal`、`ActionProposal`、记忆候选和自述候选；是否生效由 Runtime、ActionGate、WorldBoundary 和审计链裁决。
5. M40/M41 的候选信封来源标签属于进程内/协议层 schema；稳定层 `MemoryRecord` 持久 provenance 字段和磁盘迁移属于 M42a。
6. 非 L6 事件的模型版本字段为 `NotApplicable/0`；只有 L6 来源或 L6 参与派生的候选要求模型版本与 prompt/protocol 版本。
7. 先验/经验比例及相关指标只用于数据卫生和故障发现，不证明人格、自我意识、个体形成或长期社会接受。

## 3. 工单归位

### 3.1 M37.5 热修

1. `AuditRing` 零容量有界性。
2. `SocialMirror` 满容后已有 key 修订阻断。
3. social mirror fault 原因码细分。
4. `Accepted` 可达性测试。
5. restore 失败不变测试。
6. `DecisionContext` 静态 allowlist 测试。
7. `LedgerKind::ALL` 与封闭枚举测试。

### 3.2 M38 集成硬化

1. `AutonomyReport` 增加窗口活性、last progress tick、M35–M37 fault 字段。
2. M35–M37 多会话确定性脚本。
3. 30 分钟 soak 与基准产物归档。
4. CI 增加 `cargo check`、all-targets build、sandbox smoke、autonomy smoke。
5. 长 verify 与长 soak 拆分为 nightly 或手动 release 门禁。
6. 卷 1 的 37 个工程组件名映射、卷 3 缺口矩阵、注册表计数口径统一。

### 3.3 M40 契约冻结

1. L6 ModelPort trait 与 Placeholder/Partial/Implemented 端口状态。
2. 独立进程/服务假设、超时、熔断、无网络进入 L0/L1 的静态约束。
3. 只读状态快照 DTO。
4. `ProposalEnvelope` 与有界候选区。
5. L6 不得持有 `Publisher`、不得直连稳定存储或绕过安全门的静态测试。
6. 稳定层禁写规则与卷 8“能力底座，不是权威底座”勘误。

### 3.4 M42a 或更后

1. 稳定记忆来源标签落盘与 schema version。
2. 先验/经验/外部/系统派生来源链。
3. 来源卫生指标组。
4. 候选晋升、反例降级、回滚、双 Runtime replay match。
5. `valence_bp` 的公式、量纲、阈值、消费者、故障语义。
6. 动态价值维度仅在长期证据显示封闭 8 维不足且 schema 版本化准备完成后评估。

## 4. 工单复现纪律

任何来自评审但未在当前基线逐行复核的事项，不得直接按评论修改。每张工单第一步必须：

1. 给出最小复现测试或稳定文件锚点；
2. 确认当前基线仍可复现；
3. 再写修复和回归测试；
4. 修复后跑确定性重放；
5. 不用评审意见替代失败证据。

## 5. 持续不宣称

当前和后续里程碑都不得把工程代理直接表述为人格、情绪、主观体验、自我意识、真实生物神经系统、完整激素仿真、真实代谢、食物/消化系统或电源管理。门槛 8 的“长期共处中被当作一个谁”只能由 M44 前立项的外部长期观察协议回答。
