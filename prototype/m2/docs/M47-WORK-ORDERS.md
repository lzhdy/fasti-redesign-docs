# M47 工单：外部评审与可追溯矩阵（12 卷正本角色 → 承载 / 证据 / 基准 / 限制 / 未决）

- 冻结时间：2026-12-05
- 开工 HEAD：`9d9b499`（M46.6 收口；远端 CI run `47504515947` success）
- 主线位置：阶段 F 第四站；M45 运维加固、M46 适配器契约已收口；M48 进程外真实模型接入的前置
- 主要范围：① 12 卷正本开篇角色表 → 可回指的可追溯矩阵（状态 × 证据两轴）；② A3 版本化稳定 trace hash（`trace_hash_v2` + `trace_hash_version`，`trace_hash` 不动）
- 范围纪律：不改任何生产语义、不改端口（仍 10 个）、不改既有审计 payload 编码、不推进任何门槛、不新增 `SPEC-*` 稳定条款、不接真实外部系统；**默认路径零改动**（ci-smoke trace hash `10618009838705198424` 不漂移，775 项测试基线只增不减）

## 1. 大白话目标

M47 要解决的是「我们说了很多，但哪一句有代码撑着、撑到什么程度、哪一句根本没做——现在没人能一眼查清」。

现在的事实是：

1. **正本 12 卷里有 131 条「角色 → 工程落点」的行，但没有任何一处能反查它们是否落地**。`docs/component-registry.md` 只覆盖 3.1–3.17 共 17 个顶层角色，且粒度是「组件级」；卷内的角色行（额叶、工作暂存区、C1/C2 分别报告、群体压力……）既不在注册表里，也没有行级判据。
2. **「部分实现」是个筐**。现状描述里「🟡 代理部分」既可能指「有代码有测试但语义窄」，也可能指「只有一个同名函数」。没有证据等级，评审只能靠读代码猜。
3. **trace hash 是本机字节序的**。`fasti-autonomy/src/lib.rs` 用 `std::collections::hash_map::DefaultHasher`（SipHash，种子随机性已被 `DefaultHasher::new()` 固定，但**字节序与实现细节不保证跨版本/跨平台稳定**）。跨机器、跨 Rust 版本比对审计链时，这个值不可作为契约。
4. **长期人际接受度被路线图明确列为外部纵向观察项**（路线图 §55），`M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md` 已立项但无平台、无上报、无数据。矩阵里必须把这类行钉成「未承载」，否则矩阵会变成「看起来都实现了」的自证材料。

一句话：**M47 不新增任何能力，只交付两件可审计的东西——一张逐行可回指正本、逐行可回指代码/端口/测试的矩阵，以及一个跨平台稳定的审计链哈希版本。不宣称人格、自我意识、灵魂、人格权、主观体验，也不宣称门槛 8 成立。**

## 2. 现状实读（M47.1）

### 2.1 路线图与正本要求

1. 路线图 M47 段（`M26-ROADMAP-2026-12-03.md:410-413`）：「对照第 1–12 卷生成角色覆盖、证据链、基准、限制和未决项矩阵。验收：每个正本角色能指到代码位置/端口/测试；不能承载的部分明确标注为未实现或接口位。长期人际接受度仍是纵向观察项，不由代码测试单独宣称完成。」
2. 路线图 §55：门槛 8 需要 M47 阶段的外部纵向观察（真实人类长期共处记录，必须含反例）。
3. M44.6 已立项的外部观察协议：A 类系统侧只读读数 6 项 + B 类人类侧判断 5 项；**无平台、无上报、无任何观察数据**。
4. A3 顺序拍板（用户已同意）：`DefaultHasher` 换稳定哈希放 M47；A2（M48.1 进程外协议）、A4（拆文件）不插队。

### 2.2 当前代码与文档证据（已核实）

1. **12 卷正本结构**（`docs/architecture/`，均 2026-12-02 版）：第 1–12 卷行数 292/299/409/320/299/428/428/426/399/427/428/431；每卷开篇有 1–5 张表，「角色 → 工程落点」表的位置各不相同（V1 `## 部件总览表` L26；V2 `## 虚件→实件总览表` L9；V3 L38；V4 `## 全卷协议挂载总览表` L38；V5 L22；V6 `### 表三` L34 + `### 表四` L43；V7 `### 表二` L30；V8 `### 表二` L28；V9 `### 表二` L25；V10 `### 表二` L30；V11 `### 表三` L42；V12 `### 表二` L29）。
2. **抽取器已跑通**（`scripts/traceability_extract.py`）：12 卷、**131 行**、归一化落点 token 114 个、规范组件键 48 个、无组件可对 59 行（用最长子串包含匹配后为 **52 行**）。
3. **组件注册表**（`docs/component-registry.md`，320 行）：§1 状态定义（✅ 实物 / 🟡 代理部分 / 🔌 占位接口位 / ❌ 空白）；§2 基线计数 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌；§3 顶层角色 3.1–3.17；§4 门槛表（门槛 8 为观察项、无数据）。**注册表是组件级，矩阵是卷内角色行级，两者口径不同、不得互相换算。**
4. **trace hash 现状**：`lib.rs:600`（`config.seed.hash`）、`:845-860`（审计链依次 hash `trace_hash`/`restarts`/`event.id`/`time_ns`/`source`/`target`/`kind`/payload 四 word/parents/`parent_len` 后 `finish()`）、报告字段 `trace_hash: u64`（`:245`）、手工 JSON 写出在 `:292`、报告装配在 `:983`。
5. **断言面**：`scripts/ci-smoke.sh:80` 只把 `trace_hash` 写进 `CI_SMOKE_MANIFEST`、`:53-72` 不断言 hash 值；`scripts/soak.sh:107` 断言 `report["trace_hash"] != 0`，`:183/:244/:265` 把 `trace_hash` 列入 realtime vs deterministic 的 `semantic_fields`；`scripts/m44-relationship-contrast.sh:58-64` 断言 `contrast_trace_hash` 两次一致且等于 `expect`。→ **新增 `trace_hash_v2` + `trace_hash_version`、不动 `trace_hash`，三个既有基线全部不漂移。**
6. **静态守卫对新文件自动生效**：`crates/fasti-core/src` 全量小写扫描禁止 `sdk`/`tokio`/`reqwest`/`hyper`/`async fn`/`.await`/`http(s)://`/`api_key`/`identity.fasti`/`growth.fasti`（含注释）；非 store/runtime/lib 模块禁止 11 个写文件 token、禁止引号内 `.fasti`、禁止 `impl ... StorePort for`。**M47 的新增代码全部落在 `tests/` 与 `fasti-autonomy`，不触碰该扫描面。**
7. **本机无 `cargo-clippy` 组件**，任何文档不得写「本地 clippy 通过」。

### 2.3 按验收逐项核对

| 验收条 | 现状 | 缺口 |
| --- | --- | --- |
| 每个正本角色能指到代码位置/端口/测试 | 131 行无任何行级判据；注册表只覆盖 17 个顶层角色 | 缺抽取器、词典、生成器与 CI 校验 |
| 不能承载的部分明确标注为未实现或接口位 | 散落在各卷正文与注册表「未实现边界」里 | 缺统一状态轴与未决项列 |
| 证据链可核实 | 「🟡 代理部分」无证据等级 | 缺证据等级轴与指针存在性校验 |
| 长期人际接受度不由代码测试宣称完成 | 协议已立项、无数据 | 矩阵必须把相关行钉为未承载，并在文档里写明门槛 8 无结论 |
| 审计链哈希可跨平台比对（A3） | `DefaultHasher`，字节序与实现细节不保证稳定 | 缺版本化稳定哈希 |

## 3. 自主拍板

### 3.1 矩阵行 = 卷内开篇表的数据行，不发明清单

行的唯一来源是抽取器从各卷开篇表抽出的数据行，逐行可回指 `docs/architecture/<卷>.md:<行号>`。助手不新增、不合并、不重命名任何行。

- 利：矩阵可被任何人用「打开卷文件、跳到那一行」复核，不存在「评审材料自己造清单」的问题。
- 弊：卷内表本身的粒度不均匀（V1 21 行是部件，V12 7 行是文化通道），矩阵会保留这种不均匀。

### 3.2 落点键只认第 1/2 卷总览表声明的架构组件名

规范组件集合 = 第 1 卷「对应架构组件」列 ∪ 第 2 卷「落点架构实件」列的 token，共 **48 个**。落点串里不属于组件名的片段（流程步骤、字段名，如「→ 仲裁后交还主流程」「带先验可联结度字段」）进「落点备注」，**不参与状态判定**。

- 利：状态判定的对象是「架构组件」这一个层级，不会因为一句流程描述被算成「已实现」。
- 弊：同一行里的流程要求（例如「冲突监测 → 协调接口调权 → 调度器重排」）即使组件部分存在，整行也只按组件聚合，流程缺口写在「限制」列。

### 3.3 没有任何组件可对的行必须给 ROW 级判定

用最长子串包含匹配后仍无组件可对的 **52 行**，必须在 `m47-rows.tsv` 里有 `ROW:<role_id>` 条目，**不允许默认放行**；生成器在缺键时以退出码 1 失败。

### 3.4 两轴模型：状态 × 证据等级

- 状态：`CARRIED`（实物承载）/ `PARTIAL`（代理或部分）/ `INTERFACE_ONLY`（接口位）/ `NOT_CARRIED`（未承载）。
- 证据等级：`VERIFIED`（代码路径与测试函数均可在仓库里核实）/ `CLUE`（只有关键词或相邻实现线索）/ `NONE`（无命中）。
- 硬规则：
  - `CARRIED` / `PARTIAL` ⇒ 证据等级必须 `VERIFIED`、至少 1 条存在的代码路径、至少 1 个存在的测试函数。
  - `INTERFACE_ONLY` ⇒ 端口非空且属于 10 个端口之一，未决项非空。
  - `NOT_CARRIED` ⇒ 未决项非空，且**不得**给代码路径或测试（否则与「未承载」自相矛盾）。

### 3.5 行状态 = 落点键聚合，不做人工覆盖

全 CARRIED → CARRIED；含 PARTIAL 或混合 → PARTIAL；只含 INTERFACE_ONLY（或 INTERFACE_ONLY + NOT_CARRIED）→ INTERFACE_ONLY；全 NOT_CARRIED → NOT_CARRIED。证据等级取该行**最弱**一档。生成器只做确定性聚合，不做任何状态判断；判断全部落在两份 TSV 里，可被逐条评审。

### 3.6 门槛 8 / 长期共处相关行必须 NOT_CARRIED

矩阵任何行都不得作为门槛 8 的证据；文档 §4 明确写「协议已立项、无外部平台、无自动上报、无任何观察数据；门槛 8 仍无任何结论」。禁止宣称词（门槛 8 成立 / 自我意识 / 灵魂 / 人格权 / 主观体验 / 人格成立 / 涌现）不得出现在矩阵与两份词典的任何文本里，由 CI 测试强制。

### 3.7 A3：并行计算，`trace_hash` 一个字节都不动

在 `fasti-autonomy` 内实现 FNV-1a 64（显式小端 `write_u64`/`write_u32`/`write_usize`，不依赖 `Hasher` 默认字节序），与现有 `DefaultHasher` 链**并行**计算，报告新增 `trace_hash_v2` 与 `trace_hash_version = 1`。

- 利：ci-smoke / soak / m44 三个既有基线零漂移；跨平台比对有了可引用的稳定值；旧值保留可回溯。
- 弊：报告多两个字段；两条链并存，未来若要「只留 v2」需要一次显式迁移（本轮不做）。
- 拍板：`trace_hash_v2` **不**加入 soak 的 `semantic_fields`（避免在 soak 里引入新的比对面），ci-smoke **不**加新断言（避免动既有脚本的 stdout/JSON 结构）；v2 的正确性由 `fasti-autonomy` 单测（已知向量 + 小端等价性 + 与 v1 同输入不同实现不互相干扰）承载。

### 3.8 本轮不新增 `SPEC-*` 稳定条款

矩阵是**审计视图**，不是新契约；稳定条款只在有可执行机制时新增（与 M46 同口径）。矩阵的强制力来自「CI 会因为词典/矩阵不一致而失败」，而不是来自总纲条款。

### 3.9 矩阵新鲜度进 CI 的方式

- 纯 Rust 的 `crates/fasti-core/tests/m47_traceability_tests.rs` 负责：TSV 结构/枚举/唯一键、代码路径存在、测试函数存在、端口 ∈ 10、状态硬规则、从矩阵文档独立重算落点键与聚合状态/证据等级并与文档比对、12 卷覆盖、出处文件与行号可回指、禁止宣称词。
- `.github/workflows/ci.yml` 增一条 `python3 scripts/traceability_matrix.py --check` 步骤，负责「生成器输出与已提交矩阵逐字节一致」。
- **不改** `scripts/ci-smoke.sh`（其 stdout 被 python 段 `json.load`，加行会破坏解析）。

## 4. 冻结的 M47 交付物

| 交付物 | 位置 | 性质 |
| --- | --- | --- |
| 抽取器 | `prototype/m2/scripts/traceability_extract.py` | 12 卷开篇表配置 + 行抽取（已跑通） |
| 生成器 | `prototype/m2/scripts/traceability_matrix.py` | 抽取 → 归一化 → 匹配 → 聚合 → 渲染 + `--check`/`--diagnose` |
| 组件词典 | `prototype/m2/docs/traceability/m47-components.tsv` | 48 键，9 列 |
| 行词典 | `prototype/m2/docs/traceability/m47-rows.tsv` | 52 键，9 列 |
| 矩阵文档 | `docs/TRACEABILITY-MATRIX-2026-12-05.md` | 生成物，勿手改 |
| CI 校验 | `prototype/m2/crates/fasti-core/tests/m47_traceability_tests.rs` | 纯 Rust，进程内读仓库文件 |
| A3 稳定哈希 | `prototype/m2/crates/fasti-autonomy/src/lib.rs` | `trace_hash_v2` + `trace_hash_version`，`trace_hash` 不变 |

TSV 九列：`key` / `status` / `evidence_grade` / `code_paths` / `ports` / `tests` / `limits` / `open_items` / `basis`；多值字段用英文逗号分隔，空值写 `-`。

## 5. 拆分工单

### M47.1 现状复核与工单冻结

实读 12 卷表位置、注册表、门槛表、trace hash 实现与三个脚本的断言面；冻结两轴模型、聚合规则、禁止宣称词与 A3 方案（本文件）。

### M47.2 抽取器、词典与矩阵生成器

落地抽取器与生成器；写 48 个组件键与 52 个 ROW 键；每条 `code_paths` / `tests` / `ports` 在写入后立即由脚本校验存在；生成矩阵并读数（行数、卷覆盖、四状态计数）。

### M47.3 CI 校验测试与门禁接线

新增 `m47_traceability_tests.rs`（见 §3.9）；在 `.github/workflows/ci.yml` 增加矩阵新鲜度步骤；确认端口数仍为 10、placeholder 集合不变。

### M47.4 A3 版本化稳定 trace hash

实现 FNV-1a 64 与 `trace_hash_v2` / `trace_hash_version`；补已知向量单测（空串 `0xcbf29ce484222325`、`"a"` `0xaf63dc4c8601ec8c`、`"foobar"` `0x85944171f73967e8`）与小端等价性测试；确认 ci-smoke / soak / m44 基线不漂移。

### M47.5 文档回写与矩阵归档

总纲 `docs/architecture-design-spec.md` 升 v0.56；`docs/component-registry.md` 前置基线与 M47 段；路线图 M47 段收口行；`MAINTENANCE-OPERATIONS.md` 新增矩阵与 `trace_hash_v2` 运维口径段；本工单 §9 实施回写。

### M47.6 门禁、Git/CI 收口与交接

五项门禁（fmt / check --all-targets / test workspace / ci-smoke / `git diff --check`）全绿；分提交 push；`gh` 核验远端 CI success；写 `HANDOFF-2026-12-05-M47.md` 并交付；复盘是否仍服务「创造一个人」主线。

## 6. 全局验收口径

1. **覆盖**：12 卷全部有行；矩阵行数 = 抽取器行数；每个 `role_id` 在矩阵里出现且仅出现一次。
2. **可回指**：每行出处 `卷文件:行号` 的文件存在且行号在文件范围内；每条 `code_paths` 文件存在；每个 `tests` 函数名在 `crates/**` 里存在 `fn <name>(`；每个 `ports` 属于 10 个端口之一。
3. **两轴自洽**：状态/证据等级符合 §3.4 硬规则；文档里的状态/证据等级与「词典 + 聚合规则」重算结果一致；文档里的落点键集合与重算一致。
4. **不越界**：矩阵与词典里不出现禁止宣称词；矩阵不把门槛 8 当证据；组件计数口径不被矩阵行数替换。
5. **A3**：`trace_hash_v2` 在空输入时等于 FNV-1a 64 offset basis；已知向量三项通过；同一审计链下 `trace_hash` 与 `trace_hash_v2` 互不影响；ci-smoke / soak / m44 三个基线不漂移。
6. **门禁**：见 §5 M47.6；775 项测试基线只增不减。

## 7. 明确不做

- 不改任何生产语义、不改端口、不改既有审计 payload 编码、不新增第四个主状态文件。
- 不新增 `SPEC-*` 稳定条款；不推进任何门槛；不改门槛表结论。
- 不把 `trace_hash` 换成 v2；不在 ci-smoke / soak 里加新断言或新比对字段。
- 不实现外部观察协议、不产生任何观察数据、不宣称门槛 8 成立。
- 不做 A2（M48.1 进程外异步协议）、A4（runtime/ports 拆分）、真实 LLM 接入。
- 不把「未承载」行改写成「设计取舍」——未承载就是未承载，是否做由后续里程碑拍板。

## 8. 风险与回滚

1. **矩阵会暴露大量 NOT_CARRIED**（预期 30 行量级）。这不是回归，而是现状的如实记录；风险在于被误读成「项目失败」。缓解：§0 口径第 6 条与 §4 门槛关系段写明「未承载 ≠ 设计上不做」。
2. **词典是人工判断**。缓解：每条判断都带 `basis`（依据的文件/里程碑）、`limits`（现有承载的语义边界）与 `open_items`（未决项），且指针存在性由 CI 强制；评审可逐条改 TSV 后重跑生成器。
3. **聚合规则可能过粗**（一行含多个组件时整行降为 PARTIAL）。缓解：落点键列与限制列同时给出，可下钻到组件级。
4. **A3 双链并存**。缓解：v1 完全不动、v2 只增字段；`git revert` 对应提交即回到 M46 收口态（`9d9b499`）。
5. **CI 依赖仓库文件**（测试读 TSV/矩阵/卷文件）。缓解：路径全部由 `CARGO_MANIFEST_DIR` 推导，不依赖 cwd；缺文件时测试失败而非跳过。

## 9. 实施回写（M47.6）

### 9.1 实跑后对工单预期的修正

1. **「无组件可对」由 59 行降到 52 行**：精确 token 相等匹配下有 59 行无组件可对；改用「组件名是落点片段的子串、取最长」后，`分层处理流水线相邻层`→`分层处理流水线`、`多通道评价器四通道`→`多通道评价器`、`冲突监控器多源比对`→`冲突监控器`、`可塑连接表建连`→`可塑连接表`、`语言协议层语义条目`→`语言协议层` 等被解掉，剩 52 行必须给 `ROW:<role_id>` 判定（生成器缺键即以退出码 1 失败）。
2. **状态徽标必须带英文标记**：首版徽标只有中文（`🟡 代理/部分`），Rust 侧用裸子串匹配时 `NOT_CARRIED` 会被误判成 `CARRIED`（前者包含后者）。已改为生成器输出 `✅ 实物承载（CARRIED）` 这类完整标记，Rust 侧只匹配带括号的标记；证据等级同理输出 `已核实（VERIFIED）`。
3. **Rust 测试的仓库根路径**：首版按 `CARGO_MANIFEST_DIR/../../..` 推导会落到 `prototype/`，已改为 `../../../..`；仍保持「缺文件即失败、不跳过」。
4. **补一条工单未写明的硬规则**：`NOT_CARRIED` 不得给代码路径或测试（否则与「未承载」自相矛盾）；`INTERFACE_ONLY` 允许同时给代码与测试——V09-R04「推断层」正是这种情况（`other_model.rs` 的 Belief/Desire/Intention/Emotion 空假设槽 + `SelfSocialPort` 占位）。
5. **`AutonomyReport` 新增两字段不影响既有解析**：`status.rs` 的 `extract_u64(text, "trace_hash")` 的 needle 含 `":`，因此 `"trace_hash_v2":` 不会被误匹配；`status` 的 12 项 lib 单测与 `autonomy_tests.rs` 9 项全绿。
6. **本轮不新增 `SPEC-*` 稳定条款**（与 M46 同口径）：矩阵是审计视图，强制力来自「词典/矩阵不一致 ⇒ CI 失败」，不来自总纲条款。

### 9.2 验收对账（§6 → 承载测试）

| §6 验收条 | 承载 | 读数 |
| --- | --- | --- |
| 1 覆盖 12 卷、行数一致、role_id 唯一 | `m47_matrix_document_is_complete_and_anchor_verified` | 12/12 卷、131 行、role_id 唯一且形如 `Vnn-Rnn` |
| 2 可回指（出处/代码/测试/端口） | `m47_matrix_document_is_complete_and_anchor_verified`、`m47_pointers_exist` | 出处文件存在、行号在范围内且该行确实含角色名；48+52 条词典的代码路径、测试函数名、端口全部核实存在 |
| 3 两轴自洽 | `m47_status_rules_hold`、`m47_matrix_document_matches_the_dictionaries` | 四条硬规则成立；文档里的落点键、聚合状态、最弱证据等级、代码/端口/测试并集与 Rust 独立重算逐行一致 |
| 4 不越界 | `m47_no_forbidden_claims_and_threshold_eight_is_not_claimed`、`m47_component_keys_are_declared_in_the_volumes` | 8 个禁止宣称词零命中；无任何行把门槛 8 / 长期共处当承载；矩阵写明「门槛 8 仍无任何结论」「不得作为门槛 8 的证据」；48 个组件键全部能在 12 卷正本里找到声明 |
| 5 A3 | `stable_trace.rs` 5 项单测 + `autonomy_tests.rs` 确定性断言 | 已知向量三项通过、小端等价、链序敏感、空链为偏移基；两次重放 `trace_hash_v2` 一致且非 0、与 v1 不相等；ci-smoke `trace_hash` 未漂移 |
| 6 门禁 | 本地五项 + `python3 scripts/traceability_matrix.py --check` | 见 §9.3 |

### 9.3 门禁读数（最终树）

- `cargo fmt --all -- --check`：0
- `cargo check --workspace --all-targets`：0（0 warning）
- `cargo test --workspace --no-fail-fast -- --test-threads=1`：**787 passed / 0 failed / 0 ignored**（54 个 `test result` 块；M46 基线 775，+7 `m47_traceability_tests`、+5 `stable_trace` 单测）
- `bash scripts/ci-smoke.sh`：0（`trace_hash` `10618009838705198424` 未漂移；`trace_hash_v2 = 5998511994638005331`、`trace_hash_version = 1`）
- `git diff --check`：0
- `python3 scripts/traceability_matrix.py --check`：`TRACEABILITY: passed=true rows=131 volumes=12/12 carried=4 partial=95 interface=1 not_carried=31`
- 本机无 `cargo-clippy` 组件，任何文档不得写「本地 clippy 通过」。

### 9.4 M47 遗留（只登记）

- **31 行未承载 + 1 行接口位**（可塑连接表、可塑连接表的版本化与读后写窗口、链路修剪器、抑制标记、时序校准服务、中继门控器、长效策略广播、模式变量频道、跨域高速骨干、弹性资源调度、听觉与语义表征层、连接三型登记、感知表征流水线的长期沉淀，以及 ROW 级的元认知监控与控制、检索感觉/FOK/TOT、错误监测、不确定性与置信校准、能动感、C1/C2 分别报告、协商消息、话语层、语言风格、社会规范、防御策略、经济成本、模仿、规范、叙事、仪式、外部载体、群体压力等）：未承载不等于设计取舍，是否做、何时做由后续里程碑拍板。
- **词典是人工判断**：每条带 `basis` / `limits` / `open_items`，指针存在性由 CI 强制；聚合规则对「一行含多个组件」偏保守（整行降为 PARTIAL），需要下钻时看落点键列与限制列。
- **矩阵的覆盖边界**：只覆盖 12 卷开篇表的数据行，不覆盖正本正文里的角色描述，也不替代 `docs/component-registry.md` 的组件级证据；两者口径不同、不得换算。
- **`trace_hash_v2` 的后续**：未进 soak 的 `semantic_fields` 比对面、未在 ci-smoke 加断言；未来若要「只留 v2」需要一次显式迁移（本轮不做）；v2 不修跨进程逻辑时钟不连续（M45 遗留）。
- **门槛 8 与外部观察**：协议仍只立项、无平台、无上报、无任何观察数据；矩阵任何行都不是门槛 8 的证据，门槛 8 仍无任何结论。
- **未做的相邻项**：A2（M48.1 进程外异步协议）、A4（runtime/ports 拆分）、真实 LLM 接入（M48.2）均未开始。
