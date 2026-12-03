# M34 工单：记忆分层与证据引用

- 冻结时间：2026-12-04
- 开工基线：`75013737827256f9ccd478608b355e4c5ca6565e`
- 主线位置：M33「资源恢复与自持边界」完成后，进入阶段 C 的记忆分层、证据链与最小关系索引收口
- 主要落点：`memory.rs`、`ports.rs`、`runtime.rs`、`learning.rs` 调用边界、文件记忆 DTO、M34 集成测试、运维与阶段文档

## 1. 现状重读结论（已核实）

### 1.1 热记忆已有索引，但只有单层 `kind/content/strength`

【实读】`MemoryHistory` 当前持有：

- `MemoryRecord { id, time_ns, kind, content, strength_bp }`；
- 主索引 `BTreeMap<(time_ns, id), MemoryRecord>`；
- `kind_index: BTreeMap<(kind, time_ns, id), ()>`；
- `content_index: BTreeMap<u64, u32>` 计数；
- `next_id` 与有界容量淘汰。

现有热路径 `recall(kind, since_ns, limit)` 通过 `kind_index` 的 BTree range 返回，不做全表扫描；`replay(since_ns)` 通过时间主索引按顺序回放；`contains_content` 通过 content 索引判断新旧内容。

缺口是：`kind` 目前写入的是审计事件码 `KIND_MEMORY_WRITTEN=5`，不是情景/语义/程序/关系这类记忆家族；记录里没有证据引用、因果父事件或关系键。

### 1.2 文件存储仍是 V2 五字段 DTO

【实读】`FileMemoryStore` 的 checkpoint header 为 `FASTI-MEMORY-V2,<last_task_id>`，每行格式：

```text
id,time_ns,kind,content,strength_bp
```

现有能力包括：

- append `sync_all` 与失败截断；
- 末行撕裂恢复；
- 临时文件 + `sync_all` + rename 的原子快照替换；
- maintenance journal 的 accept/complete/compact；
- V2 checkpoint 加载和维护任务幂等。

缺口是：V2 无法持久化记忆类型之外的证据、因果父事件和关系键；也没有按关系键或证据 ID 的持久索引。

### 1.3 Runtime 只把世界输入写成一层情景留痕

【实读】`handle_world_event` 当前在世界事件通过 Neural/Attention 后：

1. 用 `memory.contains_content(content)` 计算 novelty；
2. 创建 `KIND_MEMORY_WRITTEN` 记忆事件；
3. 调 `MemoryHistory::write_with_strength(...)` 写一条热记录；
4. 通过 `MemoryStorePort::write(record)` 追加到文件；
5. 存储失败只记 memory fault，不污染热记忆，也不阻断闭环。

现有世界信封已经经 WorldBoundary 校验，并携带 `observer_role`、`observer_id`、`correlation_id`；但记忆层没有把 Other 身份作为独立关系历史索引保存，Social 内分泌通道也仍不把它解释成信任或亲近。

### 1.4 程序性经验目前在 LearningLedger，不在记忆家族中

【实读】沙箱世界动作经 `LearningFeedback` 进入 `LearningLedger`：

- `LearningUpdate` 持久化 outcome_id、time、packed context key、动作、目标、奖励、成功和 EMA 状态；
- LearningLedger 负责情境分桶、期望奖励、快慢误差、回退层级和指导值；
- 文件学习存储已有独立 V1 DTO 和 journal。

缺口是：记忆层没有一条“程序性记忆”引用这些学习 outcome，Runtime 无法按记忆家族查询“哪条学习证据支撑了这个动作经验”。M34 不能复制一套学习账本，只能增加引用和索引。

### 1.5 单一写者纪律已存在，但端口查询面偏窄

【实读】业务模块不直接持有文件存储；Runtime 是组合根和记忆写入口，`MemoryStorePort` 负责持久化，静态契约测试已禁止叶子模块直访存储实现。

现有端口只有 `write`、按 kind/time 的 `recall`、按时间的 `replay` 和维护 consolidation；没有关系键、证据 ID 查询，也没有记忆家族元数据契约。

## 2. 冻结路线：在现有记忆账本上补四类记忆、证据链和索引，不做向量库或他者心智

【大白话】M34 不是给系统塞一个大模型知识库，也不是让它凭空写自传。现在系统已经会把发生过的世界事件存成一条数字留痕，也有单独的动作学习账本。M34 要做的是给每条留痕补上“它属于哪类记忆、证据是哪条事件/学习结果、由哪个因果事件产生、和哪个他者 ID 有关”，再用 BTree 索引保证查询不是一条条瞎找。

### 2.1 冻结四类记忆编码

新增 `MemoryKind`，编码固定，不复用审计事件码：

| code | 类型 | 语义 | 当前来源 |
| ---: | --- | --- | --- |
| 0 | Episodic | 单次世界事件经历 | 每个有效世界输入 |
| 1 | Semantic | 重复内容沉淀出的确定性事实/token 索引，不是自然语言理解 | 同一 content 第二次及以后出现 |
| 2 | Procedural | 对动作学习 outcome 的程序性引用，不复制 LearningLedger | 非重复 LearningUpdate |
| 3 | Relational | 按 WorldBoundary 他者 ID 组织的互动历史 | Other 信封事件 |

四类记忆都是工程记录：

- Semantic 不代表系统理解词义、真相或抽象概念，只代表重复证据支持的 content token；
- Procedural 不是技能树、能力迁移或训练课程，真实 EMA/奖励仍归 LearningLedger；
- Relational 不是他者模型、信任、爱、人格评价或全局 Social 标签，只是经边界校验的互动历史键；
- 不接 LLM、向量数据库、embedding、全文搜索引擎或自然语言事实库。

### 2.2 冻结记录结构

把 `MemoryRecord` 扩展为：

```rust
pub struct MemoryRecord {
    pub id: u32,
    pub time_ns: u64,
    pub kind: MemoryKind,
    pub content: u64,
    pub strength_bp: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub relation_key: u64,
}
```

字段纪律：

- `evidence_id`：新 V3 记录必须非零；世界事件类记忆引用世界事件 ID，程序性记忆引用 `LearningUpdate.outcome_id`。
- `parent_event_id`：因果父事件 ID；世界事件类记忆指向来源世界事件，程序性记忆指向世界动作事件。
- `relation_key`：非 Relational 默认为 0；Relational 使用世界信封 payload 中的 observer 打包值（role + observer_id），保留同一他者的互动索引。
- `content` 继续是 u64 工程 token/packed key，不引入字符串正文或大对象。
- `strength_bp` 继续限制在 `0..=10_000`。

旧构造函数保留为兼容包装：没有显式证据的测试/旧调用按 legacy 零证据写入，但 Runtime 新生产路径不得写零证据 V3 记录。

### 2.3 热索引设计

`MemoryHistory` 在现有主索引、kind/time 索引、content 计数之外新增：

- `evidence_index: BTreeMap<(u64, u32), ()>`；
- `parent_index: BTreeMap<(u32, u32), ()>`；
- `relation_index: BTreeMap<(u64, u64, u32), ()>`。

查询方法：

- `recall(kind, since_ns, limit)`：按类型 + 时间索引，保持最新优先；
- `recall_by_evidence(evidence_id, limit)`：按证据 ID 查询；
- `recall_relation(relation_key, since_ns, limit)`：按他者关系键 + 时间查询；
- `replay(since_ns)`：继续按主时间索引顺序回放。

所有新增查询必须走 BTree range，不允许遍历 `records.values()` 全表过滤。容量淘汰、restore 重建和重复 content 计数必须同步维护全部索引。

### 2.4 文件 DTO 与 V2 兼容

新增 checkpoint header：

```text
FASTI-MEMORY-V3,<last_task_id>
```

V3 每行 8 个字段：

```text
id,time_ns,kind,content,strength_bp,evidence_id,parent_event_id,relation_key
```

加载规则：

- V3 行严格校验字段数量、数值范围、记忆 kind 和 strength；
- 新 V3 记录 `evidence_id=0` 视为 Corrupted；
- 旧 V2 五字段行仍可读取，统一迁移为 `MemoryKind::Episodic`，`evidence_id=0`、`parent_event_id=0`、`relation_key=0`，表示 legacy 证据缺失；
- V2 中现有 `kind=5` 是审计事件码而不是记忆家族，迁移时不得保留为记忆 kind；
- 后续原子 compaction/rewrite 一律写 V3，旧 V2 文件在第一次安全重写后升级；
- 撕裂尾、临时文件、rename、维护 journal 语义保持不变。

`InMemoryStore` 和 `FileMemoryStore` 同步增加关系/证据索引，避免持久端口的新查询退化为全表扫描。

### 2.5 Runtime 写入与查询路线

1. **Episodic**：每个通过现有世界处理路径的输入都写一条 Episodic，证据和父事件都指向来源世界事件。
2. **Semantic**：写 Episodic 前若 content 已存在，则在同一处理窗口追加一条 Semantic；证据指向本次世界事件，父事件同样指向本次世界事件。重复 content 只说明重复观测，不修改事实真值。
3. **Relational**：当且仅当 WorldBoundary meta 表明 `observer_role=Other` 时，追加一条 Relational，relation_key 使用校验后的 observer 打包值；仍同时保留 Episodic。
4. **Procedural**：在学习更新成功持久化、GoalLedger 提交和 LearningLedger apply 完成后，若不是 duplicate，则追加 Procedural，content 使用 packed learning key，evidence_id 使用 learning outcome_id，parent_event_id 使用世界动作事件 ID。
5. 记忆存储失败沿用现有 fault 隔离：热记忆可保留，文件 fault 可审计、不 panic、不阻断主闭环；恢复时以文件重放重建热索引。

Runtime 新增只读查询组合方法：

- `recall_memory(kind, since_ns, limit)` 保持原签名但改吃 `MemoryKind`；
- `recall_memory_by_evidence(evidence_id, limit)`；
- `recall_relation_memory(relation_key, since_ns, limit)`。

新增记忆查询审计事件码，审计载荷记录查询键、limit 和返回数量；不把查询结果正文写入审计环。

## 3. 成本、失败降级与工程边界

### 3.1 有界与确定性

- 记忆容量继续使用现有有界容量和最旧记录淘汰策略，不引入无界增长。
- 一个世界事件最多新增 Episodic + Semantic + Relational 三条记录；Procedural 只在非重复学习更新时新增一条。
- 所有索引随记录写入/淘汰/恢复确定性更新，相同脚本双 Runtime 的 snapshot、audit 和 replay 必须一致。
- 新增查询都有 `limit`，不得返回无界 Vec。

### 3.2 失败语义

- V3 字段缺失、字段数不对、kind 非法、strength 越界、新证据 ID 为零：返回 `PortError::Corrupted`，不得半加载。
- V2  legacy 行只允许零证据迁移；V3 零证据不允许通过。
- 文件 append 失败继续按现有原长度截断和 fault 审计处理。
- 记忆存储故障不允许让 Attention/Decision 直接直写存储，也不允许产生无来源“野记忆”。
- Procedural 记忆写入失败不回滚已成功的 LearningLedger/GoalLedger 世界动作；它是后续记忆引用，失败按 memory fault 可审计，学习账本仍是动作经验权威来源。

### 3.3 明确不做

- 不做向量检索、embedding、LLM 摘要、自动叙事、自传生成或自然语言事实库；
- 不实现自我模型；M35 再处理能力清单、当前动作、连续性版本和重大经历引用；
- 不实现他者心智、意图猜测、信念建模、信任/爱/关系权重决策；M36 再做他者模型；
- 不把 Relational memory 写成全局人格标签，也不让它直接改 Decision 价值账本；
- 不复制 LearningLedger，不把 Procedural memory 做成技能树或能力成长模型；
- 不改 Goal/Learning 的既有 DTO 编号和学习 EMA 语义；
- 不新增多写者锁、网络数据库、全文服务、认证、加密或多租户能力；
- 不承诺遗忘策略、读后写版本链、语义冲突仲裁或完整 CLS 离线巩固，这些保留给后续记忆里程碑。

## 4. 拆分工单

### M34.1 记忆分层现状重读与工单设计

- 核对 `memory.rs`、`ports.rs`、`runtime.rs`、`learning.rs`、现有 V2 DTO、WorldBoundary 信封和静态存储禁区；
- 冻结四类记忆编码、记录字段、V3 DTO、V2 迁移、索引和写入来源；
- 验收：本文件入库，路线和常量冻结，未改生产代码。

### M34.2 记忆类型与证据索引接线

- `memory.rs`：新增 `MemoryKind`、扩展记录结构和三类新索引；
- `ports.rs`：MemoryStorePort 增加证据/关系查询，InMemory/File store 建索引，V2/V3 读写与迁移；
- `runtime.rs`：世界事件生成 Episodic/重复 Semantic/Other Relational，学习成功后生成 Procedural；
- 保持 Runtime 单一记忆写入口和现有 fault 隔离。

### M34.3 持久恢复与热路径契约测试

至少覆盖：

1. 四类记忆均可按类型、时间顺序、limit 确定性召回；
2. evidence ID 和 relation key 查询命中正确记录，且使用索引路径而非全表扫描；
3. 重复 content 产生 Semantic，但相似/重复事件仍保留独立 Episodic 身份；
4. Other 信封产生 Relational，Environment/Observer 不伪造关系记忆；
5. 非重复 LearningUpdate 产生 Procedural，duplicate update 不重复写；
6. Procedural 只引用 LearningLedger outcome，不复制 EMA 账本；
7. V2 文件可迁移为 V3 Episodic，V3 非法行/零证据新记录被拒绝；
8. 重启后类型、强度、证据、父事件、关系键和顺序可恢复；
9. 容量淘汰会同步清理全部索引；
10. 双 Runtime 相同脚本 snapshot/audit/replay 一致；
11. 静态依赖禁区继续保证非 Runtime 模块不能直写记忆存储。

### M34.4 文档回写、验证与 Git 收口

- 回写 M26 路线图、架构总纲、组件注册表、根 README、M2 README、运维手册和本工单；
- 跑完整验证：
  - `cargo fmt --all -- --check`
  - `cargo check --workspace`
  - `cargo test --workspace --no-fail-fast -- --test-threads=1`
  - `cargo build --workspace --all-targets`
- 推送远端并确认 GitHub Actions success；
- 沉淀 M34 handoff，明确最终 HEAD、CI、测试数、证据路径和 M35 开工指针。

## 5. 验收断言对照

1. **召回按类型、时间、关系键索引，热路径不全表扫描**：MemoryHistory、InMemoryStore、FileMemoryStore 均使用 BTree 索引承接 kind/time、evidence、relation 查询，测试验证查询键和顺序。
2. **关系记录独立于全局人格标签**：Relational 只保存 WorldBoundary 校验后的 observer relation_key 和互动证据，不写 Social/人格结论，也不进入 Decision 价值账本。
3. **重启后类型、强度、引用和顺序可恢复**：V3 DTO 持久化八字段，V2 可安全迁移，文件恢复后 replay 与热索引一致。
4. **其他模块不能直写记忆存储**：继续由 Runtime 组合根统一写 MemoryStorePort，静态契约测试保持并扩展。

## 6. 收口记录

### 6.1 已完成实现与本地验证

- 工单冻结提交：`d68035cae14a0e25faa9a67ac4ffedfe020e3f1e`（`M34: freeze layered memory work order`）。
- 代码提交：`ae7e7749993bdf23e224a3ac69d1fcdf3594c8c5`（`M34: implement layered memory evidence indexes`）。
- 代码 CI：GitHub Actions run `47175947649` success，URL `https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47175947649`。
- 本地验证：`cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 全部通过。
- 测试结果：335 passed / 0 failed / 0 ignored，拆分为 178 fasti-core unit、132 fasti-core integration、6 fasti-autonomy、19 fasti-maintenance、0 doc-tests。
- 相较 M33 净增 8 项测试：2 项 fasti-core 单元测试、6 项 M34 集成测试；既有 M29/M30/M31/M32/M33 测试继续保留通过。

### 6.2 验收断言结论

1. 召回按 `MemoryKind`/时间、`evidence_id`、`relation_key` 走 BTree 索引并保留 limit；MemoryHistory、InMemoryStore 与 FileMemoryStore 均不做全表过滤。
2. Relational 只保存 WorldBoundary 校验后的 Other relation_key 和互动证据；不写全局人格标签、信任/亲近评价、他者信念，也不直接改 Decision 价值账本。
3. 重启后 kind、strength、evidence_id、parent_event_id、relation_key 和 `(time_ns, id)` 顺序可恢复；旧 V2/V1 五字段行以零证据 legacy Episodic 迁移，非法 V3 记录映射为 `PortError::Corrupted`。
4. Runtime 仍是唯一记忆写入口；既有静态契约测试继续禁止 Attention/Decision/Action 等叶子模块直写记忆存储实现。

### 6.3 文档与最终 CI

- 文档回写提交：`08f100146c20fabc544d97fee28f5768beae4031`（`M34: document layered memory closure`）。
- 文档 CI：GitHub Actions run `47177010855` success，URL `https://github.com/lzhdy/fasti-redesign-docs/actions/runs/47177010855`。
- 最终 HEAD 与最终 CI 复核记录由随后的 CI 记录提交补齐。
