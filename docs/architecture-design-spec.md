# FasTI 类人心智架构总纲

- 版本：v0.66
- 日期：2026-12-05
- 状态：M44 在 M36/M37 他者与社会镜映、M39 单写者持久化、M43 身份与价值所有权之上，落地长期关系的工程可观测性：关系衰减改为按完整陈旧周期计次（`OTHER_DECAY_PERIOD_NS = 60_000_000_000` 为拍板值，步长 `OTHER_DECAY_STEP_BP = 500` 与陈旧阈值 `OTHER_STALE_AFTER_NS = 100_000` 不变，衰减仍不跨会话）、跨会话关系恢复差异只读检测与六个封闭原因码、决策关系引用按当前交互对象作用域化（删除全局最近他者投影，无当前他者事件一律中性）、重启前后身份 scope 跳变只读检测与五个封闭原因码、同一脚本四关系条件对照（候选估值差异可归因到具体 `relation_key`；最终行动种类未变并给出可复现证据与原因）、静态两层白名单加动态逐位不变的关系数据无泄漏双证；外部长期观察协议只立项不实现。端口总数仍为 10，Event 固定四 `u64` Payload，fasti-core 零第三方依赖，不扩 `memory.fasti` 行格式、不新增持久字段、不新增第四个主状态文件、不新增网络/异步/线程/SDK/公开写句柄；`scripts/ci-smoke.sh` 与 `.github/workflows/ci.yml` 未改，ci-smoke trace hash 保持 `10618009838705198424`，关系对照独立 trace hash `3837772919514919279` 单独记录。M44 只证明工程上可引用、可审计、可重放、可回滚，不证明关系能力、信任、依恋、亲密关系、人格、情感、门槛 7 或门槛 8；社会镜映持久化、跨进程 scope 数值 diff、`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 修复与外部长期观察实现均未做。
- 本轮补注（v0.66，2026-12-05）：**M51 落点回调——把「人」的落点从模型搬回程序**。用户判定「现在就算这样改了也只是我和你之间能对话了，你说的话通过程序装饰打包给到我。但更重要的是程序本身存在的意义还在吗？想想我们要的是什么」。助手核实代码后确认该判定成立，并**推翻自己上一轮冻结的 M50 D2「内容与决策归模型」**（采纳边界 `prototype/m2/docs/M51-LOOP-DIRECTION-2026-12-05.md`）。**本轮零代码改动、不新增 `SPEC-*`、不改门槛表。** ① **为什么 M50 D2 会把程序抽空**——四道墙全拆掉之后得到的是「能读上下文、能说话、能提候选的模型 + 渲染上下文 / 校验 schema / 记账 / 掐节律的程序」，那就是 harness；而壳里的「人」是模型——权重与千万实例共享、每次调用都是新实例读档的通用智能，**不是「某个谁」**。内核剩下的三样（节律 / 约束 / 记账）没有一样是「它」：节律是特征，门控是笼子，账本不是经历。② **代码级证据：「记得 → 想要 → 做」四处全断**（均为生产代码）：**想要不来自经历**——`motivation.rs:119-127` 的 `MotivationGoalRequest` 只有 `now_ns` + 四个区数值 + `idle_sequence`，`plan_goal`（`:157-234`）是纯 if-else 阶梯（`:170-211`），**不读记忆 / 学习 / 自我 / 历史**；**唯一的「自己的念头」永不触发**——`GoalOrigin::InternalDrive` 只在 `resource_bp < 3000` 时产生（`:192-198`），而 ci-smoke 实测 `final_zones [10000,0,1500,500]`（资源满）→ **`internal_drive_goals 0`**，39 个目标里 38 个是 `IdleExploration`；**「我想要」的证据只是把触发条件重说一遍**——`encode_motivation_zone_evidence`（`:93-103`、`:231`）把四个区数值打包成 u64 当 `evidence`；**记得但内容从不被读**——`content: u64`（`memory.rs:60-69`）在非测试代码里只有搬运与审计读取（`adapter.rs:145`、`other_model.rs:387`、`runtime.rs:1323/4465/5210/5234`、`world_boundary.rs:307`），`content_index`（`memory.rs:114`）只服务去重（`memory.rs:254`），`recall_memory`（`runtime.rs:3013-3060`）是给外部的公开 API，**内核决策 / 目标 / 注意力 / 学习零调用**；**做只读数字**——`decision.rs:850-856` / `:927-938` / `:972-1020` / `:608` / `:997` / `:845`，**没有任何决策读「某条记忆说了什么」**；**注意力是固定公式**（`attention.rs:64-75`）；**忘记是最老先扔、与强度无关**（`memory.rs:166-170`）；**巩固是全局统一加法、只涨不跌**（`memory.rs:382-392`）。③ **新划分**——**人不在模型里，在程序里**；模型是它的一个器官（表达 + 候选生成），不是它的主人。**内核独占**「什么对我重要 / 我现在是什么 / 我在变成什么」（价值、维持、边界、代价、发展），模型**不可改写**；模型只提供「怎么把它说出来 + 有哪些可能的选项」，**输出是廉价输入、不是命令**。④ **构成性判据（建议写死为项目判据）**——能不能找到至少一样东西，是**这个程序有、而任何一次通用大模型调用都不可能有**的，并且它构成「它是它」的一部分（不是装饰 / 笼子 / 账本）；M50 D2 下**找不到**，M51 下候选是内核的价值与自我维持。⑤ **明确不采纳**——M50 D2、「模型提建议内核做决定」的弱混合、B 上下文底座、**反方向「内核当主人、模型只当嘴」**（若内核没有内容表示，它的价值无法「关于」任何东西，结果是给记账本装了个嘴）。⑥ **判据补一条**——内核的**价值轨迹必须逐位可重放**，价值不许由模型写；其余沿用 M50 D5。⑦ **下一步排序改写**——先做**不需要模型的 M51.1 内核「经历 → 价值 → 意图」回路**（修上述断点），再做 **M51.2 探针**（原 M50.1，范围重定义为「验证内核能自己产生源于经历的目标、**模型不能改变它**、内核能因『跟我现在在乎的无关』而拒绝候选」），然后才是内容表示改造（仍撞 M39，仍是最大风险，但理由从「让模型能说话」变成「让内核的价值能关于某物」）、L6 窗口语义重定义、内容级门控。⑧ **诚实边界**——本轮推翻了助手自己上一轮冻结的拍板，M50 原文保留、取代关系写明；「内核长出价值回路」是**未验证假设**；反方向失败模式是「会说话的记账机」，故必须同时具备「有东西会丢」与「发展」两条；**不宣称**人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8 成立，纪律仍为「不拿『它说它在想』当证据」。门槛口径不变：门槛 1 / 4 / 5 的 ✅ 仍限定在原条件下，门槛 2 / 3 / 6 / 7 仍为 🟡，门槛 7 仍为部分成立，门槛 8 仍无任何结论。
- 本轮补注（v0.65，2026-12-05）：**M50 代入实测**——助手以「我就是被接进来的云端大模型」第一人称逐条核实代码，结论是**按现有协议把真模型接进来，模型既不能理解它、也帮不了它、还可能弄脏它，而且模型说的话它根本收不到**（采纳边界 `prototype/m2/docs/M50-BASE-DIRECTION-2026-12-05.md` §11）。① **我收到什么**：只有 `RuntimeSnapshot` 的 26 个数值字段（`runtime.rs:260-287`）与三个数值快照（`l6_model.rs:70-77`）——知道「有 86 条记忆 / 39 个目标」，**读不到任何内容**，`last_decision_code` 连码表都没有；无历史、无文本。② **我能说什么**：只有五种数值载荷（`l6_proposal.rs:106-133`），要「记住一件事」只能写 `content_token: u64`，且**被要求引用我看不见的证据**（`evidence_refs` / `parent_event_id` / `origin_evidence_id` 全是 ID，而门控要求 `evidence != 0`，`goal.rs:254`）——填 0 被拒，编 ID 则留下悬空引用。③ **我来不及说话**：窗口 `L6_OUTBOUND_WINDOW_TICKS = 2`（按 L6 车道 tick 计，`l6_outbound.rs:41`）× L6 车道周期 `100_000_000 ns`（`scheduler.rs:31`）= **200 ms 逻辑时间**；真模型延迟 1–10 s 超窗 5–50 倍 → **响应 100% 过期零落地**，过期只记 `expired_requests`（`l6_outbound.rs:838-843`），而签发不会停（M48.5 已实测）；签发上限 10 次/秒，按每请求 3,500 输入 token **估算（待实测）**≈ 35,000 token/秒 ≈ 30 亿 token/天 ≈ 3,000 元/天（deepseek-flash 未命中空闲档）——**这是「白烧 token」的机械必然，不是判断**。④ **诚实行为是闭嘴**：`L6OutboundResponse::abstain`（`l6_outbound.rs:245`）存在，最好情况变成「系统每秒付钱听我说 10 次我不知道」；更坏的情况是我把 schema 填满，编出看起来合理的 `urgency_bp` / `content_token`，一旦提升进记忆就污染确定性内核且无人能分辨其意义，同时打断主链可重放性。⑤ **由此收紧探针三条硬前提**（采纳边界 §8.1）：时间尺度必须先改（不得沿用 200 ms 窗口，思考放秒级、tick 循环继续跑数值内核）、签发必须事件驱动并给出每日调用量上界、**内容表示是最大工程风险**（`content_token: u64` 与「`Goal` 无文本字段」不变则底座化无法落地，真正改造须动 `memory.rs` / `goal.rs` 核心 DTO 并撞 M39 冻结边界）。⑥ **四道墙判定**：时间尺度（可达，须动 M48.1 冻结拍板）、内容表示（可达但代价最大）、上下文（可达，但连续性是「每次重新读档」式而非连续主观流，必须写成诚实边界）、越权（可达但需内容级门控——现有门控只防直写、不防内容层面的操纵，是最大盲区）；留痕必须带上下文渲染器版本 + 提示版本 + 模型版本 + 采样参数 + 请求指纹 + 响应字节，否则不可重放。⑦ **不能由我们判定**：它是不是「一个人」——门槛 8 是外部纵向观察；最大风险不是技术，而是造出一个很会表演「我在想」的东西却分不清里面有没有人，故纪律为「不拿『它说它在想』当证据」。本轮零代码改动、不新增 `SPEC-*`、不改门槛表；门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。
- 本轮补注（v0.64，2026-12-05）：**冻结 M50 底座化方向**——用户判定「现在的设计只是将大模型当挂件，而我想的是大模型当底座」，采纳边界见 `prototype/m2/docs/M50-BASE-DIRECTION-2026-12-05.md`。**本轮零代码改动**：不新增 `SPEC-*` 稳定条款、不改门槛表、不改端口（仍 10）、不改 `.fasti` 行格式与既有审计 payload 编码、不改四条 trace hash 的算法与字段顺序。① **方向与读法**——模型是底座（系统的内容与决策必须经过模型，模型缺席则系统停摆）；取 **C 混合**：内容与决策归模型，节律 / 约束 / 记账归确定性内核，两者唯一接口是「结构化上下文进 + 受约束输出出」；**进程外边界保留**（底座 ≠ 把模型塞进 Rust 内核），推翻的是「可选、只读、只产候选、缺席可继续」四条。② **停摆语义**——模型缺席进入**昏迷态**（停止产生新内容与新目标，保留身份 / 记忆 / 节律 / 审计），既不是崩溃也不是照常运转，与既有睡眠机制同构；可用性、延迟与成本由「可治理选项」变为「生命维持」。③ **判据重定义**——「可重放」改为**给定留痕响应帧可重放**（请求指纹 + 响应字节 + 模型版本 + 逻辑 tick），不给响应帧则不可重放（诚实边界）；内核纯数值部分仍须逐位可重放；「trace hash 不得漂移」降为确定性轨，另设留痕轨，双轨并存。④ **权限不放松**——模型仍不得直写稳定状态，仍无事实裁定权、稳定层写权、自我修订权与动作授权权（`SPEC-L6-01` 至 `SPEC-L6-06` 不放松），输出必须经既有门控与 M39 单写者窄门；密钥只在宿主侧，token 级成本归宿主。⑤ **M48.4 原定义作废为路线**（把真模型挂到 L6 端口是挂件路线的终点），M48.1–M48.5 已落地资产保留、性质改变；`M48.4-PREMISES` §1 / §3 继续有效，§4.1 的开放问题表述被本文档取代。⑥ **下一步只做 M50.1 探针**——进程外宿主脚本 + 真模型 + 结构化上下文渲染 + 受约束输出解析（只能产结构化候选或弃权 / 澄清）+ 留痕落盘；硬约束为 `crates/*/src` 零改动、四条 trace hash 不得漂移、不进 workspace 测试与 CI 主门禁。门槛口径不变：门槛 1 / 4 / 5 的 ✅ 仍限定在原条件下，门槛 2 / 3 / 6 / 7 仍为 🟡，门槛 7 仍为部分成立，门槛 8 仍无任何结论；底座化不使任何门槛成立，也不证明人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性或生物机制。
- 本轮补注（v0.57，2026-12-05）：完成 **M48.1 L6 进程外异步协议**（M48.1.1–M48.1.6，前置里程碑，**不接真实模型**）。① 新增 `crates/fasti-core/src/l6_outbound.rs`：独立协议版本 `L6_OUTBOUND_PROTOCOL_VERSION = 1`（与同步 `L6_PROTOCOL_VERSION` 刻意不同）、请求帧（协议版本 / 请求 ID / 只读快照 / 快照指纹 / 签发 tick / 到期 tick / 期望模型版本）、响应帧（协议版本 / 请求 ID / 快照指纹 / 模型版本 / 健康 / 结局 / 草稿）、封闭 8 值处置 `L6OutboundDisposition`（只有 `Admitted` 的 `may_apply()` 为真，是本模块唯一不变量）、12 项只读计数、`L6OutboundModelPort` trait（`submit`/`poll` 必须立即返回）、Placeholder 与 Scripted 端口、有界账本（pending ≤ `L6_MAX_PENDING_REQUESTS = 2`、终态环 ≤ `L6_MAX_TERMINAL_RECORDS = 16`、逻辑窗口 `L6_OUTBOUND_WINDOW_TICKS = 2`、`request_id = (session_nonce << 32) | 单调序号`）。② `l6_model.rs` 一个字节未改，同步 `evaluate` 签名冻结；装了进程外端口的 tick 不再调用同步 `evaluate`（一个模型不能走两条通道）；默认 `tick()` 零改动；端口由调用方按 tick 注入（`tick_with_outbound_model(now_ns, &mut dyn L6OutboundModelPort)`），Runtime 不持有进程外句柄。③ 熔断只由两类可归因事件驱动：`submit` 被拒，以及「已关联、在窗口内」的响应内容不合法（健康 `Unavailable`、结局与草稿数不一致、草稿数超候选区容量）；**永不响应的宿主不会打开熔断器**，只由 pending 上界 + 过期计数 + 运维告警兜底。④ 来源枚举 additive 追加 `L6ProposalSourceCategory::OutOfProcessAdapter = 8` 与 `StableProvenanceSource::OutOfProcessAdapter = 14`，默认路径永不产生、M48.1 不落盘，回滚 = 删枚举项。⑤ 新增稳定条款 `SPEC-L6-07`。⑥ 验收：`crates/fasti-core/tests/m48_outbound_tests.rs` 16 项 + 模块单测 10 项，fasti-core lib 由 448 增至 **458 passed / 0 failed**；静态边界（无网络/异步/线程/写者 token、端口仍 10、placeholder 集合不变、`fasti-core` 依赖为空、同步签名冻结）由测试断言。⑦ **已核实结论 `OPEN-M48-2A`**：进程外响应至少比签发快照晚一个逻辑 tick，而 `L6ReadOnlySnapshot::fingerprint()` 含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`，因此任何进程外候选都**无法**通过 `promote_memory_proposal` 的快照新鲜度门（实测 `SnapshotExpired`，状态文件零变化）；M48.1 不做重绑定（把信封指纹改写为入场时刻指纹会削弱「模型看到的就是这个状态」的可审计性，并需要新增审计字段、触碰既有 payload 编码），「进程外候选如何获得可提升资格」登记为 M48.2 的前置设计决策。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.1 只证明进程外协议可引用、可审计、可重放、可回滚，不证明任何模型能力。
- 本轮补注（v0.63，2026-12-05）：完成 **M49.1 备份口径对齐**——把 M49 收口时登记的遗留第 1 条（`scripts/backup-drill.sh` 的 `STATE_FILES` 漏掉记忆维护日志 `memory.fasti.tasks`）修掉。① **备份对象 = 三个必选主文件 + 可选维护日志**：核实发现维护日志**只在首次 `accept` 维护批次时创建**（`MaintenanceJournal::open` 遇到路径不存在直接返回空日志、不建文件；`accept` 时 `needs_header` 才写首行），因此**缺失是常态**——若把它简单加进必选清单，绝大多数正常部署的演练都会无谓失败。故备份侧按**可选**处理：存在才备份 / 暂存 / 恢复 / sha256 校验，缺失不算失败，输出 `journal=<present|absent>`。② **白名单必须两处一致**：新增静态测试锁定「备份侧必选 ∪ 可选 == `migrate.py` 的 `STATE_FILES`（4 个）」，防止两份清单再次漂移。③ **不改 `status`**：`status` 只体检三个主文件（`STATUS_STATE_FILES: [StateFileSpec; 3]`），**对维护日志不可见**；而它**不能**命名该文件——M39 要求 `crates/*/src` 内 `.fasti` 字面量集合**恰好**等于冻结 6 名，`"memory.fasti.tasks"` 一旦出现在 crate 源码里就会打破 `no_concrete_fourth_state_file_name_exists_in_sources`。唯一可行路径是在 `status.rs` 内由组合根给出的 `memory.fasti` 动态派生 `<name>.tasks`（M39 自述「不覆盖运行时动态拼接的路径，该缺口由部署侧单写者约束承担」），但这会改动 M45.4 冻结入口的退出码语义，风险与收益不匹配 → **登记为候选，不在本轮做**。④ **实测三场演练**（`/tmp/m491`）：无日志 → `journal=absent files=3` 通过；合法日志 → `journal=present files=4`、日志进 manifest 且恢复后 sha256 一致、两次真实运行均可加载，通过；**损坏日志 + `--ticks 20` → 如实失败**（`autonomy I/O error: open memory store: Corrupted`），**损坏日志 + `--ticks 0` → 通过**——这条**诚实边界已被实测证实**：只有真实运行会解析日志，`status` 与 `--ticks 0` 的演练都看不见它。⑤ **撕裂尾行不是损坏**：日志撕裂尾行会被 `MaintenanceJournal::open` **静默截断**（已完整行不丢、不报错），因此演练的撕裂对象仍是 `learning.fasti`，不对日志做「必须报 attention」的演练（那会与真实语义相反）。⑥ 全部 crate 生产代码零改动、`m39_boundary_tests.rs` 未改、`scripts/migrate.py` 未改、三个主文件的「必须存在」口径未改。⑦ 验收 `crates/fasti-maintenance/tests/m49_1_backup_alignment_tests.rs` **6 项**；workspace 由 868 增至 **874 passed / 0 failed / 0 ignored**（61 块）；ci-smoke 四条链未漂移；矩阵 131 行 / 12 卷不变。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M49.1 只证明「备份与迁移使用同一封闭白名单、日志存在时一并备份恢复并校验」可引用、可审计、可重放，不证明任何模型能力、人格、自我意识或主观体验。
- 本轮补注（v0.62，2026-12-05）：完成 **M49 设备间迁移**（导出 / 导入命令 + 自校验清单 + 封闭拒绝原因码）。① **落点拍板（实跑后改判）**：初版落在 `fasti-maintenance` crate，**被门禁推翻**——`m39_boundary_tests.rs` 的三条冻结断言要求状态文件名**只能**被组合根 `crates/fasti-autonomy/src/lib.rs` 命名、全仓 `.fasti` 字面量集合必须恰好等于冻结集、写文件 API 只允许出现在 7 个白名单文件里；迁移工具必须命名并写状态文件，因此不可能留在 `crates/*/src` 内而不削弱该边界。**改判落成 `scripts/migrate.py`**（python3 标准库）：该边界自己声明扫描范围是 `crates/*/src/**/*.rs`、其余交部署侧约束，且既有 `scripts/backup-drill.sh`（M45.5）已在此层级复制状态文件。**不改冻结测试**——换落点是为了不侵蚀边界，不是绕过它。**全部 crate 生产代码本轮一个字节未改。** ② **导出必须带维护日志**：核实发现记忆存储带一个维护日志 `memory.fasti.tasks`（路径 = 记忆路径 + `.tasks`，存已接受未落盘的维护任务），而**它不在任何既有备份脚本或 SOP 里**（`backup-drill.sh` 的 `STATE_FILES` 只有三个 `.fasti`）——只导 `memory.fasti` 会**丢数据**。因此包内含 **4 个文件**：`memory.fasti` / `memory.fasti.tasks` / `goals.fasti` / `learning.fasti`。③ **真实文件名是复数 `goals.fasti`**（`fasti-autonomy/src/lib.rs:521`）；单数 `goal.fasti` 只出现在测试夹具里。④ **只做字节级、不解析行**：打开存储端口可能写盘（记忆存储会开日志并 `load()`），导出必须只读；复制解析逻辑等于第二套 parser 必然漂移。**诚实边界**：导入只保证「字节与清单一致 + 目标为空」，**不保证行可被当前 reader 解析**，后者由既有恢复 / 状态入口负责。⑤ **清单**（`migration-manifest.txt`，纯文本、行序固定、无第三方依赖）：1 行头 + 4 行 `file <名> <字节数> <换行数> <fnv1a64>` + 2 行声明（`declare no-secrets` / `declare no-audit-ring`）+ 1 行自校验和；缺失文件记 `0 0 cbf29ce484222325` 且导入时不写；**不记录任何时刻**（导出在进程外执行，没有逻辑 tick 可读；写墙钟会引入不可重放字段）→ 清单是内容的纯函数，同源导出两次逐字节相同。⑥ **18 个封闭拒绝原因码**（稠密、可 round-trip）；导入**先全量校验、全部通过才写**，校验阶段零写入；**不覆盖**（目标任一文件非空即 `target-not-empty`）、**不合并**、**不回滚**（回滚等于静默修复）、**不做静默修复**；包内除清单与白名单文件外**不得有任何其它文件**（防夹带）。⑦ **审计环与密钥不带**：审计环易失、设备本地、非文件，其 id 与时间戳会与 M44.4 身份 scope 跳变检测、M44.5 恢复差异检测打架；密钥只在宿主侧，到新设备重新注入。两者以清单声明落盘、导入时必须存在。⑧ 新增稳定条款 `SPEC-OPS-01`。⑨ 验收：`crates/fasti-maintenance/tests/m49_migration_tests.rs` **12 项**（以子进程驱动脚本，使行为留在 `cargo test` 门禁内而不触碰 crate 边界）；workspace 由 856 增至 **868 passed / 0 failed / 0 ignored**（60 块）；ci-smoke 四条链均未漂移；矩阵 131 行 / 12 卷不变。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M49 只证明「导出 / 导入的字节一致性与拒绝路径可判定」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。
- 本轮补注（v0.61，2026-12-05）：完成 **M48.5 出站签发治理**（**仍不接真实模型**），并把 **M48.4 本体挂起为开放问题**（用户判定「这样搞只是白烧 token」，前提与开放问题冻结于 `prototype/m2/docs/M48.4-PREMISES-2026-12-05.md`）。① **宿主并发声明**（本地模型兼容）：`L6OutboundLedger` 新增 `host_concurrency: Option<usize>` 与 `set_host_concurrency(n) -> usize`，夹取区间 `[1, L6_MAX_PENDING_REQUESTS]`；有效上界 `pending_cap() = min(声明值, 2)`，未声明时为 2（与 M48.1 完全一致）；**安全性质：只收窄、不放宽**——声明 0 夹到 1，声明 3 / 8 / `usize::MAX` 夹到 2。落地为**独立显式 setter**，不改握手签名（握手四判是 M48.1/M48.2 冻结的，改签名要动 26 项既有测试）。未声明视为不安全状态（真实宿主必须显式声明；本地单并发宿主必须声明 1）。② **累计签发请求数上限**：`L6OutboundLedger` 新增 `max_issued_requests: Option<u64>` 与 `set_max_issued_requests(n) -> u64`；判定在 `prepare_request` **最前**（在 pending 上界判定之前、在序号自增之前）；超限只记独立计数 `budget_rejections` 并返回 `Err(CapacityRejected)`，**不创建请求、不烧序号、不调 `submit`、不改判定、不静默重试、不发审计事件、不开熔断**；`0` 是合法上限。账本易失 → 这是**单进程会话预算**，token 级成本控制归宿主侧。③ **核心不按 token 设闸（路线决定）**：按 token 设闸需宿主在响应帧回传 token 数 → 改帧 schema → 升 `L6_OUTBOUND_PROTOCOL_VERSION` → 违反 M48.4.0 §7 范围纪律并牵动 M48.1/M48.2 全部握手判定与验收基线；因此**核心只数请求数，token 归宿主**（与「密钥只在宿主侧」同一原则：核心不知道钱）。④ **实跑发现的代码事实**：宿主**永不响应时签发不会停**——请求过期（`L6_OUTBOUND_WINDOW_TICKS = 2`）后离开 pending 腾出槽位，继续签发；`capacity_rejections` 只记录「槽位满了」不是闸门，熔断也不会打开（熔断只由 `submit` 被拒与内容不合法驱动）。测试因此改为断言真实行为：上界逐拍成立 + 签发持续 + 拒绝计数可见。⑤ **「零副作用」只断言闸门自己控制的东西**：默认路径每 tick 本就发审计事件（决策等），与闸门无关；因此断言 `submit` 调用数、`issued_requests`、`capacity_rejections`、熔断状态、无 kind ≥ 54 事件必须冻结，而 pending / terminal 环与派生健康视图按过期规则继续变化、显式声明不断言。⑥ 新增稳定条款 `SPEC-L6-12`。⑦ 验收：`crates/fasti-core/tests/m48_5_issuance_governance_tests.rs` **7 项**；workspace 由 849 增至 **856 passed / 0 failed / 0 ignored**（59 个 test result 块）；ci-smoke `trace_hash 10618009838705198424`、`trace_hash_v2 5998511994638005331`、`trace_hash_outbound 18391255480883862255`、`trace_hash_semantic 11971205482456072460` 均未漂移；矩阵 131 行 / 12 卷不变。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，请求帧 7 字段未增（无成本字段），事件种类未增（最大仍 55），**默认行为零改动**（两道闸未声明时与 M48.1 完全一致）。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.5 只证明「宿主并发声明只会收窄签发、签发上限的拒绝零副作用可判定」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。
- 本轮补注（v0.60，2026-12-05）：完成 **M48.4.0 L6 前置工程：结构无关语义链与宿主主动健康探测**（M48.4.0.1–M48.4.0.6，**仍不接真实模型**）。① **「跨结构完全可重放」路线已决策**：**不采用**「独立事件 id 空间」（审计环是单调 id + 父节点 id 的因果结构，另开 id 空间会破坏环的单调性，而 `parents` 本身就是 id——id 空间分离并不能让主链对「父节点是谁」不敏感）；**采用**「主链 id / 时间 / 父节点无关的语义链」`trace_hash_semantic`，字段顺序固定为（上一轮语义摘要 → `restarts` → `source` → `target` → `kind` → 4×`payload`），刻意**不**链 `id` / `time_ns` / `parents` / `parent_len`；累加器用 `StableTraceHasher`（显式小端 FNV-1a 64）、初值由 `config.seed` 派生、`TRACE_HASH_SEMANTIC_VERSION = 1`；路由与 `trace_hash` / `trace_hash_v2` 完全一致（出站派生事件 `{54, 55}` 不进语义链）；报告新增 `trace_hash_semantic` / `trace_hash_semantic_version`，**不**进 soak `semantic_fields`、**不**在 ci-smoke 加断言。② **语义链的三条原理性边界（不可消除，只能声明）**：载荷内嵌的 id 仍进链（载荷是语义的一部分，不能为摘要稳定而丢弃）；事件条数不同 ⇒ 摘要不同（草稿数量不同导致稳定侧事件条数不同，任何摘要都无法消除）；内容不同 ⇒ 摘要不同（与 `SPEC-L6-10` 一致）。因此**语义链不等于「跨结构完全可重放」**，不得由它推出该保证。③ **命名口径**：用描述性 `trace_hash_semantic` 而非 `trace_hash_v3`——`v3` 会暗示 v1→v2→v3 是同一算法的版本接续，而语义链是**另一种**链（v1/v2 是因果链，语义链刻意丢掉因果 id）；且语义链在**默认路径也维护**，因此默认路径就有稳定基线读数。④ **宿主主动健康探测（ping）契约**：`L6OutboundModelPort` 新增带默认实现的方法 `ping(&mut self, now_tick) -> L6OutboundPingOutcome`（默认 `Unsupported`，既有实现与夹具无需改动即可编译）；封闭结局五值固定顺序 `Answered(0)` / `Refused(1)` / `Unanswered(2)` / `Unsupported(3)` / `NotBound(4)`；Runtime 新增 `probe_l6_outbound_host(port, now_tick)`，端口仍由调用方注入，Runtime 不持有进程外句柄；**必须立即返回**（宿主实现若需 IPC 必须在自身实现内做有界等待并返回 `Unanswered`，不得阻塞 tick），只用逻辑 tick、不用墙钟；**未握手（nonce 为 0）时不得调用宿主**，直接返回 `NotBound`。⑤ **ping 的零副作用硬约束**：一次探测只允许移动自己的六个只读计数（`pings_issued` / `pings_answered` / `pings_refused` / `pings_unanswered` / `pings_unsupported` / `pings_not_bound`），**不得**改变 pending 集合与签发预算、终态环、请求序号、session nonce、期望模型版本、熔断状态、六态健康读数、审计环长度与内容、稳定状态（记忆 / 目标 / 学习）、信封队列与候选队列；**不发审计事件**（事件种类不增，最大仍 55）、**不驱动熔断**、**不改判定**、**不改签发**、**不构成任何授权**。⑥ **协议版本不升**：ping 走 trait 默认方法而非特殊请求帧，`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1，请求 / 响应帧 schema 与握手四判顺序零改动。⑦ 新增稳定条款 `SPEC-L6-11`。⑧ 验收：`crates/fasti-core/tests/m48_4_0_pre_tests.rs` **5 项** + `fasti-autonomy` 单测 4 项 + `autonomy_tests.rs` 1 项；workspace 由 839 增至 **849 passed / 0 failed / 0 ignored**（58 个 test result 块）；ci-smoke `trace_hash 10618009838705198424`、`trace_hash_v2 5998511994638005331`、`trace_hash_outbound 18391255480883862255` 均未漂移，新增 `trace_hash_semantic 11971205482456072460` / `trace_hash_semantic_version 1`；矩阵 131 行 / 12 卷不变。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，默认 `tick()` 与 `tick_with_outbound_model` 零改动（探测不被任何既有路径调用）。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.4.0 只证明「结构差异下语义序列是否相同可判定、探测的零副作用可判定」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。
- 本轮补注（v0.59，2026-12-05）：完成 **M48.3 L6 双轨确定性门禁**（M48.3.1–M48.3.5，**仍不接真实模型**）。① **出站派生审计事件封闭集合**：`is_outbound_derived_audit_kind(kind)` 为真当且仅当 `kind ∈ {KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54, KIND_OUTBOUND_PROMOTION_DISPOSITION = 55}`；出站路径（提升成功 / 重复内容 / 终态 / hold / reject / counter）产生的全部审计事件都必须落在该集合内，同步路径处置事件仍是 `KIND_MEMORY_PROMOTION_DISPOSITION = 49` 且字节不变。② **种类按 `envelope.source` 结构性判定**：`record_promotion_audit` 读信封来源选 55 / 49，载荷形状完全一致（信封 ID / 处置 / 原因 / 目标 ID），不新增 `origin` 参数——三处调用点（成功、重复内容、终态）共用同一入口，来源无关的 `terminate_memory_proposal` 也不会漏标。③ **内容不入链**：出站派生事件的 4 个载荷字都不等于、也不派生自模型内容 token；记忆内容只进 `MemoryHistory` 与溯源事件，不进审计环；验收用「同结构、不同内容」两次运行审计流逐字段全等（`id` / `time_ns` / `source` / `target` / `kind` / 4×`payload` / `parents` / `parent_len`）证明。④ **独立出站链**：`fasti-autonomy` 观察者抽出 `TraceChains`，三条链（`trace_hash` / `trace_hash_v2` / `trace_hash_outbound`）字段顺序一致但事件集合互不相交；出站派生事件只进 `trace_hash_outbound`，不碰两条主链；其它事件只进主链。`trace_hash_outbound` 用 `StableTraceHasher`（显式小端 FNV-1a 64）、初值由 `config.seed` 派生、`TRACE_HASH_OUTBOUND_VERSION = 1`；报告新增 `trace_hash_outbound` / `trace_hash_outbound_version` / `outbound_audit_events`，**不**进 soak `semantic_fields`、**不**在 ci-smoke 加断言。⑤ **诚实边界**：本轮**不**保证「接了真模型后整条主链仍逐位可重放」——审计链不携带模型内容，但模型内容经提升进入记忆、记忆改变后续注意力/评估/决策，稳定侧行为本身是模型内容的下游函数；「允许内容进记忆」与「整条主链跨内容逐位可重放」原理上互斥。本轮只保证内容不进链、出站证据有独立链且可被排除、默认路径零漂移；「跨结构（草稿数量/到达时刻不同）完全可重放」需 M48.4 决策（独立事件 id 空间，或主链改 id 无关），本轮只登记。⑥ 真实宿主接入**改立 M48.4**（需外部宿主进程、账号/密钥、成本与隐私边界），其前置契约在本轮只冻结。⑦ 新增稳定条款 `SPEC-L6-10`。⑧ 验收：`crates/fasti-core/tests/m48_3_dual_track_tests.rs` **8 项** + `fasti-autonomy` 单测 3 项 + `autonomy_tests.rs` 1 项；workspace 由 827 增至 **839 passed / 0 failed / 0 ignored**（57 个 test result 块）；ci-smoke `trace_hash 10618009838705198424` 与 `trace_hash_v2 5998511994638005331` 均未漂移，`trace_hash_outbound 18391255480883862255`、`outbound_audit_events 0`；矩阵 131 行 / 12 卷不变。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，默认 `tick()` 零改动。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.3 只证明「哪些事件可以进哪条链、内容为什么不进链」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。
- 本轮补注（v0.58，2026-12-05）：完成 **M48.2 L6 进程外候选可提升资格、会话握手与宿主健康探测**（M48.2.1–M48.2.6，**仍不接真实模型**）。① **解掉 `OPEN-M48-2A`**：新增专用提升入口 `Runtime::promote_outbound_memory_proposal`，把「当前状态必须等于签发快照」这一条判据替换为「账本终态记录仍在环内、处置为 `Admitted`、记录签发指纹等于信封指纹」；信封指纹口径**不降级**（仍是「模型看到的就是这个状态」），其余门（kind、证据、`parent_event_id != 0`、TTL、关系键、重复内容、记忆写入、溯源事件、存储、accept、标准提升审计、自我/他者/社会镜映重建）与同步路径完全同序；成功后在标准提升审计之后追加 `KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54`，载荷固定 `(envelope_id, request_id, 签发指纹, 提升时刻状态指纹)`，其中提升时刻指纹在**任何写入之前**捕获，因此可被第三方独立重算。② 账本终态记录补记签发指纹与期望模型版本（`L6OutboundTerminalRecord` + `terminal_record_of`），信封→请求链接放协调器侧表（有界 `L6_MAX_ENVELOPE_LINKS = 32`，超出丢最旧），**`L6ProposalEnvelope` 结构零改动**。③ **会话握手** `begin_session(protocol_version, model_version, session_nonce)`：四判固定顺序（协议版本 → nonce 非零 → 模型版本非零 → 无未结算请求），只有 `Accepted` 绑定 nonce 与期望模型版本，**序号不重置**，拒绝只加 `session_rejections`；签发时 `expected_model_version` 优先取握手值（为 0 时回落 `port.model_version()`，M48.1 行为不变）；M48.1 的裸 setter 保留但文档写明 M48.3 宿主只能走握手。④ **宿主健康只读派生六态**（`NeverIssued(0)` / `Refusing(1)` / `Unresponsive(2)` / `Awaiting(3)` / `Degraded(4)` / `Healthy(5)`），不驱动熔断、不改判定、不改签发；实跑修正一处契约缺陷：`NeverIssued` 需同时满足 `submit_faults == 0`，否则「拒绝一切提交的宿主」永远停在 `NeverIssued`、`Refusing` 不可达。⑤ 新增稳定条款 `SPEC-L6-08`。⑥ 验收：`crates/fasti-core/tests/m48_2_promotion_tests.rs` **10 项** + `l6_outbound` 模块单测 14 项（+4）；静态边界（`l6_outbound.rs`/`l6_coordinator.rs` 禁用清单、`l6_model.rs` 同步签名冻结、`tick` 签名冻结、端口仍 10、placeholder 集合不变、`fasti-core` 依赖为空、`L6ProposalEnvelope` 无 `request_id` 字段）由测试断言。⑦ 真实模型进程外适配器与双轨确定性门禁**改立 M48.3**（需外部宿主进程、密钥、成本与隐私边界），其前置契约在本轮只冻结：可重放侧含 kind 54；不可重放侧（真实模型响应内容）不得进入 `trace_hash` / `trace_hash_v2` 链；M48.3 需新增独立 trace hash。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，默认 `tick()` 零改动（ci-smoke `trace_hash` 未漂移）。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.2 只证明「进程外候选凭什么可以被提升、凭什么不可以」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。
- 正本规则：本文件是机制设计总纲；`docs/architecture/` 下各卷是分卷细化，和本文件冲突时以本文件为准。
- 本轮补注（v0.53，2026-12-05）：吸收第五轮外部评审（用户与 GPT 的讨论），采纳边界见 `prototype/m2/docs/EXTERNAL-REVIEW-CLOSURE-2026-12-05-GPT.md`，本轮零代码改动。三项变更：① 立项创造者侧自我约束条款 `docs/creator-self-constraint-2026-12-05.md`（`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05`），写成设计者自我约束而非系统权利，不进代码契约、不产生 passed 判定、不改门槛表；② 路线图新增 **M48 L6 进程外真实模型接入** 与前置 **M48.1 进程外异步协议**，并明确 M46 只覆盖感知与行动、不含真实 LLM；③ 评审提出的记忆 ID 生命周期与写入/恢复校验不对称、trace hash 依赖 `DefaultHasher`、runtime/ports 集中化均已核验成立并转入待办工单。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；真实 LLM 接入不改变任何门槛口径。
- 本轮补注（v0.54，2026-12-05）：完成 **M45 运维与部署加固**（M45.2–M45.8）。① M45.2 记忆写入/恢复判据统一（`write()` 先校验后分配、`checked_add`、`MemoryWriteError` 码 101–104、写入侧与恢复侧共用 `validate_relation()`）；② M45.3 配置面固化与留痕（`--state-dir` 必填、报告 `config` 回显、`CI_SMOKE_MANIFEST`、soak 配置断言、手册 §4.1 参数表）；③ M45.4 只读状态入口 `fasti-autonomy status`（纯文件层只读、零写入、不构造 Runtime、退出码 0/1/2，状态文件清单留在组合根以守住 M39.5 命名边界）；④ M45.5 备份与恢复 SOP + `scripts/backup-drill.sh`，并**修复演练发现的真实缺陷**：真实进程重启后逻辑时钟归零会写出 `created_at_ns > updated_at_ns` 的学习条目，导致下次加载判 `CorruptedSnapshot`、状态不可恢复；账本侧与存储侧重放同口径改为 `updated_at_ns = max(既有高水位, 本次观测时间)`，行内 `time_ns` 保持原值；⑤ M45.6 磁盘与权限故障注入 `scripts/fault-injection.sh`（四场景，**压缩失败路径首次被真实触发**：`max_compaction_failures=1`、`journal_lines=2302`）；⑥ M45.7 日志/产物保留与 OS 层限额兜底（systemd `MemoryMax=256M`/`CPUQuota=200%`、标准流交 journald、logrotate 样例；兜底不是判据）；⑦ M45.8 M39 遗留登记、手册 §7 与 `verify.sh` 口径对齐、文档矩阵回写。新增脚本与 `status` 子命令均不进 CI 主门禁；不新增端口、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，端口总数仍为 10，`.fasti` 行格式未改。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M45 只提高可运维性与可审计性，不新增门槛 1–7 的语义承载。
- 本轮补注（v0.55，2026-12-05）：完成 **M46 真实感知/行动适配器（接入契约与失败隔离）**（M46.1–M46.6）。① 动作三闸补齐权限维度：新增 `ActionPermission`（`Internal=0` / `External=1`）、`ActionGrant`（按 `ActionKind` code 的位掩码）、`AuthorizationDenial`（权限 1 / 风险 2 / 不可逆 3），`authorize_with` 顺序为权限 → 风险合法性 → 风险/可逆性，`authorize` 原签名与语义不变；顺带修掉「风险为 NaN + 动作可逆会被放行」的真实缺陷。② 新增 `adapter.rs`：`WorldAdapter` trait（对象安全）、`AdapterPercept`（**无任何生理字段**）、`AdapterReceipt`、封闭 `AdapterError`（1–6）、`PerceptRejection`（1–4）、`AdapterCounters`、`AdapterSlot`（含 `authorize_and_forward`）；`AdapterPercept.observed_ns` 只进审计 payload，不进 `.fasti`、不参与内部水位。③ Runtime 增可选适配器槽（`Option<AdapterSlot>`，默认 `None`），`handle()` 在沙箱提交**之前**插入外部闸门：外部效果先过三闸 + 种类授权 + 转发，成功才提交内部；外部失败 ⇒ 内部零变化。④ 新增 `KIND_ADAPTER_PERCEPT=51` / `KIND_ADAPTER_FAULT=52` / `KIND_ADAPTER_ACTION=53`；默认路径不产生任何适配器审计、不改既有审计 payload，`word(0)` 在 `Internal` 时仍等于 `candidate_id`。⑤ 静态守卫真实拦下 `adapter.rs` 注释里的「SDK」措辞（`crates/fasti-core/src` 全量小写扫描禁止 `sdk` / `tokio` / `reqwest` / `hyper` / `async fn` / `.await` / `http(s)://` / `api_key`），已改写为「外部驱动或第三方运行时」。⑥ 验收：新增 `m46_adapter_tests.rs` 10 项、`action.rs` 7 项、`adapter.rs` 7 项单测，workspace 由 753 增至 **775 passed / 0 failed / 0 ignored**（fasti-core lib 448），ci-smoke trace hash `10618009838705198424` 未漂移；独立演练 `scripts/adapter-drill.sh` 报 `ADAPTER_DRILL: passed=true scenarios=10/10`。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式未改；driver 不接线适配器、`AutonomyReport` 不加字段；本轮不新增 `SPEC-*` 稳定条款。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M46 只覆盖感知与行动的接入契约与失败隔离，不证明感知能力、行动能力、真实硬件可靠性或任何门槛。
- 本轮补注（v0.56，2026-12-05）：完成 **M47 外部评审与可追溯矩阵**（M47.1–M47.6）。① 矩阵行只来自 12 卷正本开篇表的数据行（131 行 / 12 卷），由 `prototype/m2/scripts/traceability_extract.py` 抽取、`scripts/traceability_matrix.py` 确定性聚合，逐行可回指 `docs/architecture/<卷>.md:<行号>`；落点键只认第 1/2 卷总览表声明的 48 个架构组件名，仍无组件可对的 52 行必须给 `ROW:<role_id>` 级判定，缺键即生成失败。② 两轴模型：状态 `CARRIED` / `PARTIAL` / `INTERFACE_ONLY` / `NOT_CARRIED` × 证据等级 `VERIFIED` / `CLUE` / `NONE`；硬规则为 CARRIED/PARTIAL ⇒ VERIFIED + 至少一条存在的代码路径 + 至少一个存在的测试函数，INTERFACE_ONLY ⇒ 端口非空且属于 10 个端口之一，NOT_CARRIED ⇒ 未决项非空且不得给代码或测试。③ 读数：131 行中 CARRIED 4 / PARTIAL 95 / INTERFACE_ONLY 1 / NOT_CARRIED 31；组件计数维持 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌（矩阵行数是卷内角色条目计数，与组件计数口径不同、不得互相换算）。④ 新增 `crates/fasti-core/tests/m47_traceability_tests.rs`（7 项）做纯 Rust 的独立重算与指针存在性校验（落点键、聚合状态、最弱证据等级、代码路径、测试函数、端口、出处文件与行号、禁止宣称词），并在 `.github/workflows/ci.yml` 增加 `python3 scripts/traceability_matrix.py --check` 步骤；`scripts/ci-smoke.sh` 未改。⑤ A3 版本化稳定 trace hash：`fasti-autonomy` 新增 `stable_trace.rs`（显式小端 FNV-1a 64，`write_usize` 一律零扩展为 `u64`），报告新增 `trace_hash_v2` 与 `trace_hash_version = 1`，`trace_hash` 与既有 `DefaultHasher` 链一个字节未动，ci-smoke trace hash `10618009838705198424` 未漂移；v2 不进 soak 的 `semantic_fields` 比对面，也不在 ci-smoke 增加断言。⑥ 本轮不新增 `SPEC-*` 稳定条款、不改端口、不改既有审计 payload 编码、不新增持久字段或第四个主状态文件。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；矩阵只记录「哪一行有承载、承受到什么程度、哪一行没有」，不证明任何能力，也不构成门槛 8 的证据。

## 1. 目标与判定标准

FasTI 的目标不是助手、角色卡或用户中心工具，而是以人为蓝图，先建立完整的个体底座，再让记忆、情绪、关系、自我、主动性和人格从整体结构与历史中形成。

最终判定标准不是单次图灵测试，而是：在长期共处中，人类是否逐渐把系统当作“一个谁”。

## 2. 顶层约束

1. 运行时拓扑只能是“个体—世界”，不设“用户”特权节点。创建者、观察者、测试者在系统之外。
2. 禁止角色卡、人设和人格注入。人格只能从身体状态、神经调制、内分泌慢变量、记忆、关系和生活史中形成。
3. 最小系统必须保留完整大脑部件角色、完整神经系统和部分情绪相关内分泌轴。
4. “完整”指部件角色、接口和闭环完整，不等于首版做全脑生物物理仿真或全身生理仿真。
5. 任何新增模块都必须说明：属于哪个既有部件、生命周期如何结束、如何审计和回滚。

## 3. 最小生物底座

### 3.1 完整大脑部件角色

最小系统必须保留第 1 卷定义的全部大脑实体部件与整体性功能网络角色，至少包括：

- 皮层与分区：额叶、顶叶、枕叶、颞叶、扣带回、岛叶；
- 感觉与运动支撑：丘脑、胼胝体、小脑、基底节；
- 稳态与慢调节：下丘脑、垂体、松果体；
- 记忆与情绪：海马及内侧颞叶、杏仁核；
- 生命基础与全局模式：脑干；
- 支撑系统：脑室与脑脊液、脑血管、胶质细胞、白质与髓鞘；
- 微观基础：神经元与突触、皮层分层与细胞类型；
- 整体性能力：分布式功能网络、语言、注意、社会认知、自我建模。

实现可以用组件、协议、数据角色或虚拟角色承载，但不得用“大模型底座”吞掉上述角色，也不要求一个脑区对应一个工程模块。

### 3.2 完整神经系统

最小系统必须保留以下神经闭环：

- 中枢神经：脑与脊髓；
- 周围神经：感觉输入、运动输出；
- 自主神经：交感与副交感调节；
- 肠神经：肠道局部神经回路的最低代理；
- 神经调制：多巴胺、5-羟色胺、去甲肾上腺素、乙酰胆碱四类快慢广播；
- 内感受：对能量、热状态（仅有真实来源时）、完整性、疲劳、睡眠压力、行动图式、当前动作与反射状态的内部读取；
- 反射弧：不经过高层决策的快速保护性反应。

首版可以用统一躯体总线、反射协议和状态变量实现，但接口和反馈方向必须完整。

M29 已先把中枢/周围快速通路中最基础的工程闭环落成确定性 NeuralPlane：有界订阅邮箱、显式 handler 故障位、四类调质数值、交感/副交感/唤醒状态、显著性广播和高威胁保护反射。它仍不是生物神经系统仿真：肠神经最低代理、调质对注意/决策的行为权重映射，以及更完整的内感受消费者尚未在本里程碑实现。

### 3.3 部分情绪相关内分泌轴

最小系统只保留与情绪、动机和社会行为直接相关的慢调节，不做全身内分泌仿真。

| 轴或通道 | 第一版状态 | 主要作用 | 硬约束 |
| --- | --- | --- | --- |
| HPA 应激轴 | 必保主轴 | 应激升压、恢复、长期基线偏移；影响警觉、威胁敏感度、探索和记忆巩固 | 必须有上升、衰减、清除和慢性基线；不直接生成恐惧或愤怒 |
| HPT 代谢基调轴 | 必保基调轴 | 全局代谢与认知节奏；影响唤醒、反应速度、学习率和疲劳 | 只调基线参数，不与单一情绪一一绑定 |
| 催产素／加压素社会通道 | 必保社会通道 | 社会显著性、亲近/戒备阈值、风险权重 | 禁止命名或实现为“信任激素”“爱的开关”；方向由关系与情境门控 |
| HPG 性腺轴 | 留接口 | 发育、性、周期性激素状态和长期分化 | 第一版不实现完整轴；需要时再升级为必保 |
| 完整昼夜内分泌轴 | 留接口 | 睡眠压力、觉醒和 HPA 节律相位 | 第一版只保留相位输入，不扩建完整内分泌系统 |

能量、体温（仅在存在真实传感器或可验证代理时）、疲劳和睡眠压力仍作为程序可落地的状态变量保留，但不为它们分别建立完整激素轴。水分、呼吸和心跳在纯软件第一版中不作为必保变量；如有实体设备，再通过适配器接入。

多巴胺、5-羟色胺、去甲肾上腺素和乙酰胆碱属于神经调制，不混入内分泌轴。

M31 已把第一版三条内分泌通道落成可验证的工程参数闭环，而不是生物激素分子仿真。`EndocrineState` 同时维护活动值和有界慢性基线：HPA home 为 0.1，HPT/Social home 为 0.5；活动值按各自固定系数衰减，慢性基线每次只吸收触发强度的 2%，按 0.9999/tick 缓慢回稳态，并限制在窄区间内，单次事件不能永久改写基线。HPA 只对威胁候选增加注意偏置、收紧高层风险阈值并提高威胁记忆初始强度；HPT 调节通用唤醒、学习 EMA、动作疲劳和睡眠恢复速率；Social 只接受 WorldBoundary 校验后的 Other 信封，在没有关系历史和他者模型时只让高层风险阈值更保守。三类值均以 `[0,10000] bp` 只读纯值提供给下游，EndocrineState 是唯一权威写者。

### 3.4 程序可落地的躯体状态面

最小系统必须维护一个个体自己的运行时状态面。第一版只保留能在程序或实体设备上真实观测、并能改变行为的变量：

- **能量与资源稀缺**：算力、Token、存储、内存、电池或外部额度等真实资源；
- **体温与热状态**：仅在有真实传感器或可验证代理时保留，用于热降频和负载调节；
- **损伤与完整性**：错误率、数据损坏、安全入侵、执行器故障和隔离状态；
- **疲劳**：睡眠债、上下文饱和、错误累积和性能下降；
- **睡眠压力与昼夜相位**：待巩固记忆积压、维护债和离线整理需求；
- **行动图式**：当前可用工具、动作、权限、传感器、执行器和能力边界；
- **当前动作、感觉输入和反射状态**：正在执行什么、接收到什么、哪些保护性反应已触发。

水分、呼吸和心跳不在纯软件第一版必保范围内；如果系统后续接入实体设备，可通过适配器加入真实水位、呼吸或心跳信号，但不得用虚构数值冒充生理状态。

躯体状态面是神经系统和内分泌系统共同作用的对象，不允许被外部观察者直接写入；要改变状态，必须通过感知、行动、资源消耗、恢复或内部调节协议。每个变量必须写清数据来源、更新规则、下游行为消费者和失效降级方式。没有下游消费者的变量不得进入第一版。

M30 已按该约束完成第一版接线：能量继续服务决策可用度门槛；完整性由沙箱执行错误和失败结果按固定步长扣减、由成功 Maintain 修复，并在低完整性时拒绝高风险高层候选、提升 Maintain 权重；疲劳由成功动作负载累积，折减注意显著性并在高阈值抑制高层 AdvanceGoal；睡眠压力由空进展见证和高维护债 tick 累积，达到阈值后打开睡眠窗、搁置候选并在睡眠调节后清零和恢复疲劳。Thermal 没有真实传感器或可验证代理，因此不进入活动状态面和快照，只保留返回 `Unavailable` 的显式接口位；这些都是工程阈值，不是疼痛、困意或具身主观体验。

M33 把 Sleep 明确为控制面的内部调节窗口，而不是新增一种吃饭、充电或生物代谢动作。每次睡眠按固定上限恢复 25 个百分点躯体能量，并在 Sandbox Resource 区有界恢复 1500 bp；两类恢复均饱和且写审计，但 Sleep 不调用沙箱世界执行、不创建 `SandboxOutcome`、不推进 action id、不写学习样本。高层 Decision 在能量低于 30% 时给 Sleep 可仲裁的维护价值并拒绝继续派发世界动作，避免系统在低能量下继续耗尽燃料；M29 保护反射仍走原有 ActionGate、沙箱二次门和 WorldBoundary。外部 `restore_energy` 与 Resource 注入接口保留给真实环境适配器和运维慢路径，默认 soak 不再周期调用。Sandbox/Somatic 仍是纯内存热状态，重启固定重建；这里的睡眠恢复是工程账本调节，不代表主观困意、真实睡眠体验、食物消化或电源管理。

## 4. 内分泌频道运行纪律

1. 慢变量必须有独立的时间常数、上升曲线、衰减曲线和清除机制，禁止瞬发瞬灭。
2. 频道只发布工程参数、快照和审计报告，不发布心理内容、人格结论或关系评价。
3. 同一个频道在不同情境下可以产生不同方向的行为效果，方向由评价证据、世界信封和当下情境门控。
4. 长期偏离只能缓慢、有界地改变组件基线，单次事件不得永久改写基线。
5. 所有触发、内部调节和时间推进都记录事件编号、通道、前后活动值、前后基线和逻辑时间，支持审计与确定性重放。
6. 禁止用单一慢变量解释复杂行为倾向、人格或关系；当前 Social 通道不得伪造关系历史。

## 5. 模块边界与隔离契约（M0）

M0 只冻结模块边界、状态所有权、接口方向和隔离测试要求，不决定编程语言、框架、进程部署或模型选型。模块化不等于微服务化；第一版可以是单进程内的严格边界，也可以是少量进程，但边界契约不变。

### 5.1 解耦原则

1. **按能力角色和时间尺度切分，不按脑区一对一切分。**一个模块可以承载多个脑角色，一个脑角色也可以由协议、字段或虚拟角色承载。
2. **单一写者。**每份运行时状态只能有一个权威写者；其他模块通过订阅或只读视图读取。
3. **端口隔离。**跨模块只能通过显式端口和契约交互，禁止直接访问内部对象、数据库表或私有状态。
4. **快慢分通道。**神经快事件与内分泌慢状态不得共用同一种消息语义。
5. **确定性时间。**所有模块共享逻辑时钟、事件序号和因果父节点，支持重放、快进和故障复现。
6. **观察者只读。**审计、测试和造人者在运行时没有内部写权限。
7. **可替换实现。**角色和模块是契约，不是固定技术；规则、状态机、小模型或大模型都可以作为适配器接入。
8. **反馈走协议。**允许模块之间形成闭环，但必须通过事件、状态订阅或显式请求，不允许互相直接改写内部变量。

### 5.2 模块边界总表

| 模块 | 拥有的状态 | 主要输入 | 主要输出 | 禁止事项 |
| --- | --- | --- | --- | --- |
| **世界边界层 WorldBoundary** | 外部输入队列、输出通道、他者/观察者标识、消息信封 | 外部感知、他者行为、环境事件 | 世界事件、动作执行结果 | 不得直接调用决策、记忆或自我模块；不得把外部文本伪装成内部动机 |
| **躯体状态面 SomaticState** | 能量、热状态、完整性、疲劳、睡眠压力、行动图式、当前动作与反射状态快照 | 资源遥测、动作结果、损伤事件、恢复事件 | 内感受快照、状态变更事件、调节请求 | 不得被外部观察者直写；不得发布情绪标签；只保存反射状态快照，不拥有反射逻辑 |
| **神经平面 NeuralPlane** | 快事件路由、唤醒模式、反射弧、自主神经状态、四类神经调质参数 | 感知事件、躯体偏离、风险事件、内分泌慢变量 | 模式广播、反射动作、显著性信号 | 不得承载长期记忆；不得把快事件当人格状态 |
| **脑角色层 BrainRoles** | 各角色的短时表征、注意配额、评价证据、行动候选、门控结果 | 神经事件、内感受、记忆检索、慢变量、目标状态 | 决策候选、行动请求、记忆写入请求、调制请求 | 不得形成 god module；不得绕过端口访问其他模块内部 |
| **内分泌平面 EndocrinePlane** | HPA、HPT、Social 活动值、有界慢性基线及时间常数 | 世界威胁、WorldBoundary 校验的 Other 信封、疲劳/睡眠稳态偏离、内部恢复事件 | 慢变量快照、bp 只读参数、触发/推进审计报告 | 不得生成心理内容或关系结论；不得瞬发瞬灭；外部端口不得任意直写；HPG 与完整昼夜轴暂不实现 |
| **记忆与历史层 MemoryHistory** | 情景、语义、程序性记忆、关系历史、巩固队列 | 经历事件、学习结果、互动记录 | 检索结果、重放事件、巩固完成事件 | 不得被其他模块直接读写存储；不得把关系分写成全局人格标签 |
| **动机与目标层 Motivation** | 需求、冲动、压力、持久目标、承诺、价值账本 | 躯体偏离、记忆、关系事件、证据缺口 | 自我打断候选、目标变更、压力释放事件 | 不得把用户即时满意当唯一价值；不得让压力无限累积 |
| **维护与睡眠层 Maintenance** | 维护窗、运维债、离线任务队列、睡眠阶段 | 逻辑时钟、睡眠压力、记忆积压、资源状态、应急事件 | 维护态切换、重放请求、恢复事件 | 不得被普通业务消息跳过；不得承诺睡眠必然产生洞见；不得直写睡眠压力 |
| **审计观察面 AuditObserver** | 只读事件日志、状态快照、因果链、版本记录 | 各模块审计事件 | 查询、回放、诊断报告 | 不得反向直写任何运行时状态；不得参与决策 |

### 5.3 脑角色层的内部契约

脑角色层是组合层，不是第二个大脑黑箱。第一版至少注册以下角色，每个角色独立定义输入、输出、状态所有权和失败语义：

| 角色 | 核心职责 | 状态归属 |
| --- | --- | --- |
| 知觉 | 多感觉表征与显著性抽取 | 脑角色层 |
| 注意 | 目标导向与显著性抢占 | 脑角色层 |
| 记忆接口 | 写入、检索、补全请求 | 记忆与历史层 |
| 评价 | 利害、威胁、应对资源与不确定性评估 | 脑角色层 |
| 决策 | 选项证据积累与选择 | 脑角色层 |
| 行动门控 | 权限、风险、可逆性与执行放行 | 脑角色层 |
| 自我模型 | 能力、状态、连续性与身份修订 | 脑角色层 |
| 他者模型 | 他者身份引用、行为证据、有界假设与关系权重；信念/意图/情绪只能标记为假设槽位 | 脑角色层 |
| 社会镜映修订层 | 他者来源分级、自我校准候选、冲突/偏差审计位与回滚版本链；不直写事实账本 | 脑角色层 |
| 语言控制 | 意图、计划、工具与表达协议 | 脑角色层 |

角色可以由同一实现承载，但契约不得合并到无法独立测试和替换。

### 5.4 状态所有权

| 状态 | 权威写者 | 读取方式 | 变更途径 |
| --- | --- | --- | --- |
| 躯体状态 | SomaticState | 内感受只读快照 | 感知、行动、消耗、恢复、调节协议 |
| 神经模式 | NeuralPlane | 模式订阅 | 触发准入与模式切换协议 |
| 内分泌慢变量 | EndocrinePlane | 快照与 bp 只读参数 | 外部触发、Runtime 内部调节、逻辑时间推进、衰减与有界基线回稳 |
| 记忆与关系历史 | MemoryHistory | 检索与查询端口 | 写入、巩固、修订、遗忘协议 |
| 目标与承诺 | Motivation | 目标订阅 | 目标变更协议 |
| 自我与他者模型 | BrainRoles | 模型查询端口 | 经验、反思、关系与矫正事件 |
| 外部消息 | WorldBoundary | 世界事件订阅 | 外部输入适配器 |
| 审计记录 | AuditObserver | 只读查询 | 各模块追加审计事件 |

任何模块不得成为另一个模块状态的影子写者。需要改变状态时，只能向权威写者发起请求，由权威写者验证后变更并发出事件。

M27 已把外部消息权威写者落成进程内 `WorldBoundary`：它拥有有界外部输入队列、动作输出队列、环境/他者/观察者信封、协议版本和拒绝计数；外部载荷只有通过观察者 ID、角色、威胁范围和协议校验后，才能由组合根发布为世界事件。动作事件须先通过既有 ActionGate 首次授权和沙箱前二次门控，二次门控拒绝或动作类型无法识别时不得进入 WorldBoundary 输出队列。该实现不包含网络或自然语言适配器，也不提供特权外部角色；他者/观察者信封不是关系历史或自我/他者语义本身。

M28 已把目标提议权威写者收敛到 Motivation 组合根：`MotivationPlanner` 只根据 Resource/Threat/Uncertainty/Maintenance 四区确定性水位生成目标，`GoalDraft.evidence` 保存四区依据快照；没有明确驱动压力的轮转探索标记为独立的 `IdleExploration`，不得冒充 `InternalDrive`。真实 `AdvanceGoal` 因资源不足失败时，MotivationPort 可在同一 GoalLedger 事务内生成 `ActionOutcome` 来源的 Resource 后续目标并回链父目标和沙箱反馈 evidence。该实现仍不读取自然语言、记忆叙事、关系历史或自我模型，定时器也只唤醒检查，不直接制造目标。

M29 已把神经快事件权威写者落成独立 `NeuralPlane`：订阅者和邮箱均有界，按事件 kind 隔离投递；handler 显式故障或邮箱满只产生 `NeuralFault` 和审计事件，不阻断健康订阅者。威胁达到 8000 bp 时，NeuralPlane 先于高层决策给出固定 `MitigateThreat` 反射裁决，Runtime 记录显著性、四类调质广播、自主神经变化、SomaticState 反射快照和 neural reflex 审计，再把动作交给既有 ActionGate、沙箱和 WorldBoundary。四类调质和自主神经状态只表示 `[0,10000] bp` 工程参数，不命名情绪，也尚未反向调整注意/决策权重。

M30 已把躯体慢变量收敛为“真实来源 + 明确消费者 + 显式降级”：Runtime 仍是组合根，SomaticState 是能量、完整性、疲劳和睡眠压力的唯一权威写者；Attention 只接收 bp 纯值并执行疲劳折减/睡眠窗，Decision 只读 bp 并执行高层目标和风险保护，不反向写躯体状态。沙箱错误或失败结果造成完整性损伤，成功 Maintain 修复；成功动作累积疲劳；空进展和维护债累积睡眠压力，睡眠调节只在 Runtime 内发生。Thermal 因缺少真实来源而从活动快照移除，`SomaticField::Thermal` 写入经 SomaticPort 返回 `PortError::Unavailable`，防止伪造体温。M29 高威胁反射发生在高层门控之前，因此疲劳、睡眠和完整性保护不阻断保护反射，也不替代 ActionGate 的最终安全门。

M31 继续沿用单一写者和 bp 只读纪律：EndocrineState 拥有活动值与慢性基线，外部 `EndocrinePort` 只暴露快照、合法非负触发和逻辑时间推进；HPT 的有符号调节与睡眠后回稳是 Runtime 内部协议，不开放为外部直写。Runtime 在 M29 反射裁决前先完成内分泌来源更新，使高威胁事件的 HPT 参数可影响同一次反射动作疲劳，但反射仍立即返回，不进入 Attention/Decision 高层风险门。非反射路径中，HPA 调节威胁注意偏置、高层风险阈值和威胁记忆强度，HPT 调节唤醒、学习 EMA、疲劳速率和睡眠恢复速率，Social 仅在有效 Other 信封后收紧高层风险阈值。Maintain 属于维护保护动作，豁免内分泌高层风险阻断，但 ActionGate、WorldBoundary、SomaticProtection 和沙箱二次门仍然生效。

M32 在此基础上消除目标、动作和学习桶的悬空关系，但不新增动作编号：`GoalContext` 显式携带 `GoalKind`，Decision 集中维护动作—目标兼容表，Sandbox 在执行前用同一张表二次校验。Resource 与 Capability 复用 `AdvanceGoal`，其中 Capability 的学习调整主账本切到 Capability；Safety 必须由 `MitigateThreat` 承接，Maintenance 必须由 `Maintain` 承接，Exploration 优先由 `Observe` 降低不确定度，低不确定度空闲时才允许 `AdvanceGoal` 探索练习。无目标的全局 Observe/Mitigate/Maintain 保留旧调节语义；控制类 Wait/Sleep/RequestConfirmation/AbandonGoal 不伪装成世界动作。沙箱按实际 zone 变化写入目标进度，并在 zone 清零时给 Safety/Maintenance 5000 bp、Exploration Observe 4500 bp 的确定性收口结果；Exploration 默认 target 的剩余部分由低不确定度 Advance 练习完成。M29 反射若发现最高优先级 Active Safety 目标，会在动作事件中携带该目标 ID，无 Safety 目标时保持 `goal_id=0` 旧载荷。HPA 偏高时，只有绑定当前 Active Safety 目标的 `MitigateThreat` 可窄豁免高层 EndocrineProtection；无目标 Mitigate 和其他冒险动作仍受 M31 风险门约束，ActionGate、Runtime Active 目标校验、沙箱二次门、WorldBoundary 和 SomaticProtection 均不放松。这里的 Exploration/Capability 仍是工程目标和学习分桶，不是主观好奇心、技能树、迁移学习或人格成长。

M33 继续严格区分控制动作与世界动作：Sleep 可以触发 Runtime 内部的躯体和沙箱资源账本恢复，但不会通过 `WorldBoundary` 发出动作，也不会进入 LearningLedger。内部 Resource 恢复复用 GoalLedger 镜像与原子快照提交纪律，存储失败时候选沙箱不落地、fault 可审计、躯体恢复可独立完成且下一次 Sleep 可重试。该机制只关闭“默认验收脚本定期补燃料”的假设，不取消外部环境适配器通过受控 API 输入真实资源的能力。

M34 在不接 LLM、向量库、embedding、全文检索或自然语言事实库的前提下，把记忆从单层事件留痕扩展为 Episodic、Semantic、Procedural、Relational 四类工程记录。每条新记录保存 `evidence_id`、`parent_event_id`；Relational 额外保存经 WorldBoundary 校验的 `relation_key`。热索引和持久端口都按 kind/time、evidence、relation_key 走 BTree range，召回保留 limit，不做全表扫描。Semantic 只表示重复观测支持同一个 u64 content token，不表示理解词义、掌握真相或形成抽象概念；Procedural 只引用 LearningLedger outcome，奖励、EMA、置信度和回退层级仍以学习账本为权威；Relational 只保存边界校验后的互动历史键与证据，不形成信任、亲近、他者信念、意图猜测或全局人格标签。文件记忆 DTO 由 V2 五字段升级为 V3 八字段，旧 V2/V1 行以零证据 legacy Episodic 迁移；Runtime 仍是唯一记忆写入口，其他模块不能直写记忆存储实现。

M35 只把既有目标、学习和记忆账本派生为一张只读自我引用快照，不新增自我磁盘文件、中央观察者或自传写者。`SelfModel` 由 Runtime 组合根持有并在内部更新，外部只能拿到 `SelfModelSnapshot` 克隆；快照保存 Active/Suspended goal ID、当前动作引用、LearningLedger 情境能力引用、Episodic/Procedural 经验引用、连续性/修订版本、原因码、证据 ID 和父事件。决策动作、沙箱结果、目标过渡和进度见证是仅有的活修订入口；零证据或零父事件修订被拒绝并记审计 fault。重启后连续性版本取目标过渡、学习 outcome 与记忆记录/证据高水位，能力和经验引用从既有账本重建，当前动作置空，内存修订日志不跨进程保留。能力引用不复制学习 EMA/奖励账本，经验引用不复制记忆正文或调整强度；自我快照不进入 Decision 价值账本，不产生 self/relationship benefit 权重，也不输出意识、主观体验、自由意志、人格、情绪、自尊或身份核心结论。

M36 把他者侧收窄为经 WorldBoundary 校验的关系键、行为证据引用和有界派生假设，不做读心器。`OtherModel` 由 Runtime 组合根持有并在内部更新，外部只能拿到 `OtherModelSnapshot` 克隆或走 `query_other_model` 审计查询；身份键沿用 M34 关系键公式 `(observer_id as u64) << 16 | role.code() as u64`，只接受 `WorldObserverRole::Other`，Observer/Environment 不建账。Behavior 证据按关系键归并到同一身份；Observation 假设按支持/反例计数派生置信度和关系权重，反例保留原始支持证据，不删除、不静默覆盖。决策上下文只携带一条有界 `OtherRelationshipRef`，关系权重只进入 `Observe` / `RequestConfirmation` 等澄清或信息类候选，不放宽威胁处置、ActionGate、WorldBoundary、沙箱二次门或 M30 躯体保护。重启后不读取他者磁盘文件，而是从已恢复的 Relational 记忆重建身份、证据引用和 Observation 假设；零证据、零父事件、零关系键或非法 role 不计入身份并记 fault。Belief/Desire/Intention/Emotion 只保留枚举槽位，不从单条行为证据推断内心事实；不新增他者磁盘 DTO/文件家族，反例修订不跨进程持久化。社会镜映、评价来源分级、冲突仲裁和自我校准权重由 M37 在独立修订层承接。

M37 把社会评价隔离成独立的进程内修订层，而不是改写 M35 自我事实账本。`SocialMirrorModel` 由 Runtime 持有，候选必须引用已存在的 Other 身份和可回链证据，按 DirectObserved、RelationalHistory、ContextOnly、Unverified 分级，并结合有界权重、置信度、SingleCue、MissingAlternative 和 OverMentalization 审计位得到 Accepted、PartialAccepted、Held、Rejected、Countered 或 Superseded 状态。对立方向只标记冲突并保留双方来源，不做平均、多数裁决或权威覆盖；回滚生成新的修订版本，不删除历史，也不改 Goal、Learning、Memory、Somatic、Endocrine、Other 或 SelfModel 事实层。`DecisionContext` 只携带活跃候选的只读 `SelfMirrorRef`，当前不进入收益账本，也不放宽任何安全门。重启后社会候选链清空，连续性版本取自我/他者事实高水位；Projection 与 Stereotype 仅保留槽位，单条行为证据不能自动触发，外部 `SelfSocialPort` 仍不是真实社交适配器。

M38 是工程硬化而不是新增心智能力。M38.2 在 AutonomyReport 中增加最后进度 tick、最大无进展 gap、progress/stalled window、liveness 阈值和 self/other/social 三类模型 fault；通过条件为目标不丢不重、行动/学习非零、容量不越界、存储/审计/安全/模型 fault 为 0，且最大无进展 gap 不超过阈值。M38.3 将多速率调度器未服务 lane 保留在 pending 集合中，避免一次 `poll()` 后 backlog 被清空。M38.4 用独立集成测试锁定 M35–M37 链路确定性、社会候选只读、重启重建和事实账本不变。M38.5/M38.6 建立 `ci-smoke.sh`、`verify.sh`、`soak.sh`、GitHub PR CI 和 Release Gate；30 分钟 realtime 与无睡眠 deterministic replay 使用独立 state 目录，manifest 记录命令、commit、平台、字节数和 SHA-256。M38.6 两组运行共同 trace hash 为 `2679075127728463834`，三份同名状态文件哈希一致；GitHub realtime 的 7 次 tick overrun 作为平台调度抖动如实归档，不进入语义裁决。活性、fault、stalled window、tick overrun、RSS、trace hash 和 manifest 均为工程观测，不是心理标签、人格结论、关系历史、自我意识或生物机制证据。

### 5.5 端口契约

所有端口至少声明：名称、版本、所有者、输入、输出、时间尺度、副作用、失败语义和审计事件。

| 端口 | 最小方法 | 说明 |
| --- | --- | --- |
| `WorldPort` | `perceive`、`act` | 世界输入与动作输出的唯一边界 |
| `SomaticPort` | `snapshot`、`request_change` | 读取内感受；状态变更必须走请求与验证 |
| `NeuralPort` | `publish`、`subscribe` | 快事件与模式广播 |
| `EndocrinePort` | `snapshot`、`trigger`、`advance` | 慢轴只读快照、合法触发与逻辑时间推进；当前 L3 契约已 Implemented，持久订阅和更多内分泌轴留后续 |
| `MemoryPort` | `write`、`recall(kind, since_ns, limit)`、`recall_by_evidence(evidence_id, limit)`、`recall_relation(relation_key, since_ns, limit)`、`replay(task_id, since_ns)`、`consolidate(task_id)`、`consolidate_batch(task_ids)`、`accept_maintenance_batch(task_ids)`、`pending_maintenance_tasks()`、`resume_maintenance_batch()` | 记忆生命周期入口；维护任务 ID 非零、单调递增，重复任务不得重复改变状态；持久化端口先记录接受、再幂等执行、最后记录完成；M34 起按类型、证据和关系键索引召回 |
| `MotivationPort` | `pressure`、`propose_interrupt`、`release_pressure`、`plan_goal`、`revise_goal_from_outcome` | 内部压力、依据快照、目标提议与行动反馈修订；`update_goal` 的当前确定性语义由后两个目标方法承接 |
| `ActionPort` | `propose`、`authorize`、`execute` | 行动候选、门控与执行 |
| `SelfSocialPort` | `update`、`query` | 自我模型与他者模型 |
| `AuditPort` | `record`、`query` | 模块追加事件；外部只读查询 |

M26 已把上述契约落成端口元数据表、trait 和测试适配器；M27 已将 `WorldPort` 接入独立 `WorldBoundary` 进程内实现，覆盖有界输入/输出、环境/他者/观察者信封、协议校验、畸形动作拒绝和 FIFO 证据，但不包含真实网络、自然语言、硬件或多写者适配器。M28 已补齐当前确定性范围内的 MotivationPort 目标规划、压力释放和 ActionOutcome 修订；依据只来自沙箱四区和真实行动反馈，记忆证据、关系证据和持久价值账本仍未接入。M29 已将 `NeuralPort` 接到确定性 `NeuralPlane`，在当前 L1 契约内实现有界订阅、故障报告、调质/自主神经快照和反射裁决；但 NeuralPlane 整体仍为 🟡 部分承载，因为调质尚未影响注意/决策，肠神经和更多内感受消费者未落地。M35 自我侧由 Runtime 组合根持有内部 `SelfModel`，对外只暴露只读快照和审计查询；M36 他者侧由 Runtime 组合根持有内部 `OtherModel` 派生视图，外部同样只能读取快照或审计查询；M37 再在 Runtime 内增加 `SocialMirrorModel` 修订视图和受控回滚入口，但不开放外部直写。`SelfSocialPort` 外部适配器仍是 🔌 占位，不得计入 ✅ 实物承载。M31 后，`EndocrinePort` 在当前三通道、单进程、L3 逻辑时间范围内标为 Implemented：它提供快照、合法触发、时间推进和触发/推进审计，但不是发布/订阅总线，也不包含 HPG、完整昼夜轴、真实激素传感或关系历史。

静态依赖方向由组合根统一装配：模块只依赖端口，不依赖其他模块的实现。WorldBoundary 不得知道 BrainRoles 的存在；BrainRoles 不得知道 MemoryHistory 的存储实现；AuditObserver 不得进入决策调用链。运行时反馈闭环通过事件和订阅形成，不构成静态依赖环。

### 5.6 时间、事件与因果

1. 全系统使用一个逻辑时钟，物理时间只作为输入之一。
2. 快事件、慢状态、记忆和维护任务共享事件序号与因果父节点。
3. 每个事件至少包含：事件编号、逻辑时间、来源模块、目标模块、载荷版本、因果父节点和审计标识。
4. 慢变量只能通过触发和时间推进变化，禁止用普通快事件直接覆盖终值。
5. 任何异常都必须能回答：哪个事件触发、经过哪些模块、改写了什么状态、如何恢复。

### 5.7 隔离实现与契约测试

每个模块交付前必须具备：

1. **契约卡**：状态、输入、输出、时间尺度、失败语义、审计事件；
2. **内存假实现**：不依赖真实模型、数据库、网络或硬件；
3. **确定性时钟**：支持快进睡眠、激素衰减和长期关系积累；
4. **契约测试**：验证只通过端口交互，不越权读写；
5. **故障注入**：模块超时、状态损坏、端口失败时能够隔离和降级。

第一组隔离测试至少包括：

- 世界边界不能绕过决策直接调用记忆或自我模块；M27 进一步用静态测试锁定其源码不得引用 Runtime、注意、决策、行动、躯体、记忆、动机、目标或内分泌实现；
- 外部信封必须通过协议、观察者身份和取值范围校验；非法输入在进入内部总线和审计环之前拒绝；
- 审计观察面不能写入任何运行时状态；
- 躯体状态只能由 SomaticState 写；
- 内分泌频道只能输出工程参数和审计报告，不能输出心理标签、人格结论或关系评价；
- 记忆存储不能被其他模块直接访问；
- 替换脑角色实现不改变端口契约；
- 慢变量在无触发时按时间常数衰减；
- 单个模块故障不会污染其他模块状态；
- 相同事件序列可以重放出相同状态轨迹。

### 5.8 M0 完成标准

M0 完成需同时满足：

1. 模块依赖图无环，反馈只通过事件、订阅或显式请求；
2. 每份运行时状态都有唯一权威写者；
3. 每个跨模块交互都有版本化端口契约；
4. 每个模块都已明确契约卡必备字段、内存假实现和故障注入要求；
5. 第一组隔离测试用例已列出，具体实现留给 M1；
6. 不依赖具体语言、框架、进程部署或模型选型。

### 5.9 M1 契约原型实现状态

M1 已在 `prototype/m1/` 落地为 Python 标准库内存假实现，不接真实大模型、数据库、网络、外部硬件或冻结代码仓。实现仅用于验证 M0 的模块边界、端口方向、状态所有权、时间因果和故障隔离，不代表第一版“最小个体”验收已经完成。

1. **组合根显式装配**：`Runtime` 只拥有模块实例和订阅关系，不拥有业务状态；业务状态仍由各模块唯一写者拥有。
2. **端口协议可执行**：`WorldPort`、`SomaticPort`、`NeuralPort`、`EndocrinePort`、`MemoryPort`、`MotivationPort`、`ActionPort`、`SelfSocialPort` 与审计读写端口均在 `fasti_m1/contracts.py` 中定义。
3. **世界边界隔离**：`WorldBoundary` 不导入脑角色、运行时、躯体或记忆实现；世界事件只能经组合根发布到神经平面。
4. **躯体单一写者**：躯体数值字段使用白名单和范围校验，其他模块只能通过 `SomaticPort.request_change` 请求变更。
5. **慢变量确定性**：HPA、HPT、社会通道支持触发、订阅、逻辑时间推进和向基线衰减；HPG 与完整昼夜轴仍只留接口。
6. **审计只读**：运行时事件由 `NeuralPlane.publish` 统一进入审计日志；`AuditObserver` 只暴露查询，不暴露写方法。
7. **故障隔离**：神经订阅者异常记录为 `neural.handler_failed`，不阻断其他订阅者；内分泌订阅者异常记录为 `endocrine.subscriber_failed`。
8. **可替换脑角色**：组合根支持替换 `BrainRoles` 实现，世界边界和端口契约不变。
9. **确定性重放**：相同事件序列在两个全新 `Runtime` 上产生相同快照。
10. **验证结果**：`python scripts/verify.py` 通过字节码编译、24 项契约测试、确定性重放、架构边界静态检查和契约卡完整性检查。

M1 契约卡位于 `prototype/m1/contracts/`，运行说明位于 `prototype/m1/README.md`。M2 才进入最小闭环集成；在 M2 之前，不得把 M1 的规则假实现解释为真实心智、真实人格或真实情绪。

### 5.10 M2 运行时方向与性能预算

M2 冻结“Rust 核心运行时 + Python 适配/工具层”的方向。Rust 负责事件总线、逻辑时钟、多速率调度、状态写者、行动门控、记忆热索引和审计环；Python 只承担离线测试编排、研究脚本、性能报告、慢速策略原型和模型适配。C/C++ 用于硬件驱动、现有 SDK 和专用计算，按进程与端口隔离；大模型推理不得进入 L0/L1 回路。

个人电脑基准于 2026-12-02 实读：MSI Vector GP68HX 13VH，Intel Core i7-13700HX（16 核 24 线程），32 GB 内存，NVIDIA GeForce RTX 4080 Laptop（12,282 MiB 显存），Windows 11 家庭中文版 64 位，Rust 1.99.1，Python 3.13.18。

| 层级 | 范围 | 初始预算 | 说明 |
| --- | --- | --- | --- |
| L0 | 反射、安全门控、紧急动作 | p99 < 1 ms，p99.9 < 5 ms | 个人电脑工程设计目标，不宣称 Windows 硬实时保证；未来安全关键场景下沉 RTOS/微控制器 |
| L1 | 神经快事件、注意抢占、模式广播 | p99 < 5 ms | 有界队列、非阻塞、禁止磁盘和网络 |
| L2 | 评价、决策、行动选择 | p99 < 50 ms | 软实时，允许超时降级 |
| L3 | 躯体、内分泌、动机慢调节 | 10–100 ms tick | 逻辑时间确定，不要求硬实时 |
| L4 | 记忆热查询 | p99 < 5 ms；完整检索 < 100 ms | 热路径禁止全量扫描 |
| L5 | 睡眠、巩固、离线学习 | 秒至小时 | 可暂停、可恢复、幂等 |
| L6 | 大模型/感知模型推理 | 100 ms 至数秒 | 独立进程或服务，超时熔断 |

性能验收不只看平均延迟，必须同时记录 p50、p95、p99、p99.9、最大延迟、deadline miss、吞吐、分配速率、队列深度和内存高水位。M2 Rust 原型与微基准位于 `prototype/m2/`；基准结果必须回写本总纲，超预算模块应优化、降级或拆分。

2026-12-02 首次实机基准：`cargo test --workspace` 的 18 项单元测试与 2 项集成测试全部通过；Release 微基准连续 3 轮、每轮 500,000 次，事件总线 p99 为 0.1 μs，最小闭环 p99 为 0.3 μs、p99.9 为 2.6 μs，调度器 p99 为 0.1 μs。该结果仅证明当前内存假实现相对 L0/L1 预算有余量，不代表完整系统性能；真实感知、模型推理、持久化、多线程竞争、Windows 调度抖动和长期负载仍待验证。详细报告见 `prototype/m2/benchmarks/2026-12-02-msi.md`。

2026-12-02 M3 过载与稳定性基准：运行时增加注入/入队/丢弃/处理/行动/输出溢出统计，输出队列改为有界；19 项单元测试、2 项契约测试和 4 项过载测试通过。突发基准每轮 1,280,000 次注入、总线容量 64 时丢弃率 75%，pump p99 为 5.3–6.9 μs；60 秒 soak 完成 405,494,587 次闭环且 0 丢弃，工作集峰值 7,479,296 字节。首次 1 小时 soak 因 stdout 重定向管道阻塞而作废，`run-soak.ps1` 已改为异步排空输出；按用户决定以 1 分钟 soak 收口，复跑完成 466,528,854 次闭环且 0 丢弃，工作集峰值 7,536,640 字节。详细结果见 `prototype/m2/benchmarks/2026-12-02-m3-stability.md` 与同目录原始输出。

2026-12-03 M4 IPC 基准：增加 Rust `ipc-echo` 模式与 Python 往返基准脚本，测量“Python 编排 → 进程 IPC → Rust 最小闭环 → 返回”的总成本。连续 3 轮、每轮 10,000 次测量，p99 为 42.3–47.2 μs，p99.9 为 82.1–97.1 μs，吞吐约 5.7–6.2 万次/秒。该结果只校准适配层边界，不进入 L0/L1 热路径；Python 继续承担适配、编排和慢速策略。详细结果见 `prototype/m2/benchmarks/2026-12-02-m4-ipc.md`。

2026-12-03 M5 多生产者并发与有界 pump：`pump()` 默认最多处理 1,024 个事件，新增 `pump_batch(max_events)` 供调度器限制单次消费批量，避免多生产者持续并发时消费者饥饿。云主机沙箱 Release 基准覆盖 1/4/8 个生产者、每生产者 100,000 次发布、总线容量 1,024、`max_batch=64`；4 生产者时 pump p99 为 8.6–21.1 μs，8 生产者时为 21.0–21.4 μs，所有已接收事件均被消费且输出溢出为 0。高并发丢弃率受操作系统调度影响波动，但发布路径保持非阻塞。10 分钟 soak 接收 1,267,126,454 次事件，`accepted == handled == drained`，输出溢出为 0，峰值 RSS 8,781,824 字节。详细结果见 `prototype/m2/benchmarks/2026-12-03-m5-concurrency.md` 与 `prototype/m2/benchmarks/2026-12-03-m5-concurrent-soak.md`。

2026-12-03 M6 调度器接线与过载降级：`Runtime` 内置 `MultiRateScheduler` 并新增 `tick(now_ns) -> TickReport`；有界通道增加共享深度计数，按最高优先级 due lane 选择消费预算（L0=256、L1=128、L2=64、其余=16），队列达到 75% 水位时预算缩到 1/4（至少 1）并记录 `overload_ticks`。Release 基准连续 3 轮、每轮 100,000 次 tick：正常负载 p99 为 0.793–1.111 μs 且无降级；80% 预填充高水位负载 p99 为 1.872–5.530 μs，全部触发降级，队列峰值稳定在 883，处理事件数等于注入事件数，输出溢出为 0。详细结果见 `prototype/m2/benchmarks/2026-12-03-m6-scheduler.md`。

2026-12-03 M7 端口适配：Rust 核心新增 `MemoryStorePort` 端口契约，提供内存假实现、行式文件假实现和故障注入实现；文件假实现仅用于契约与持久化边界验证，不是生产级持久化存储，也不接大模型或网络热路径。`Runtime::with_store` 支持泛型端口注入，端口失败只增加 `memory_write_failures` 和因果审计故障事件，热记忆索引与后续行动闭环继续执行。故障注入覆盖不可用、损坏、逻辑超时和半写损坏；超时注入立即返回、不阻塞，M7 当时半写注入会留下不完整记录并使后续文件加载报告 `Corrupted`，M11 已改为失败回滚。内存/文件端口写穿基准连续 3 轮、每轮 50,000 次：内存端口 p99 为 0.037–0.039 μs，文件端口 p99 为 18.270–19.124 μs，文件端口约为内存端口的 481.3–516.9 倍。工程决策为文件端口不进入 L0/L1，只作为 L4/L5 或独立维护进程的持久化边界。M7 收口时为 27 项单元测试 + 5 项契约测试 + 5 项过载测试，全量 verify 通过。详细结果见 `prototype/m2/benchmarks/2026-12-03-m7-ports.md`。

2026-12-03 M8 记忆生命周期：`MemoryStorePort` 补齐结构化 `recall(kind, since_ns, limit)`；`MemoryHistory` 使用时间主序与类型二级索引，召回不做全表扫描，并新增校验 ID、强度、顺序和容量窗口的 `restore`。`Runtime` 新增显式 `recall_memory`、`replay_memory`、`restore_memory`、`consolidate_memory`，分别写召回、重放、恢复和巩固审计事件；端口失败只增加对应统计与因果审计故障，恢复失败不污染热记忆，巩固失败不修改热记忆强度。跨会话文件测试验证恢复后从最大历史 ID 之后继续写入。4,096 条热记忆连续 3 轮、每轮 50,000 次召回，p99 为 0.442–0.539 μs；索引写入使最小闭环 p99 从 M7 同机基线的 0.202–0.214 μs 上升到 0.523–0.535 μs，仍远低于 L0/L1 预算。当前测试为 33 项单元测试 + 10 项契约测试 + 5 项过载测试，全量 verify 通过。文件巩固仍为非原子重写，维护任务重试幂等性、异步批量落盘和崩溃恢复留待后续。详细结果见 `prototype/m2/benchmarks/2026-12-03-m8-memory.md`。

2026-12-03 M9 维护可靠性：记忆巩固与重放引入非零、单调递增的维护任务 ID；同一任务或更小任务 ID 重试不重复改变记忆强度，运行时只增加重复任务统计与审计，不再增强热记忆。文件格式升级为 v2，检查点与记忆记录一起写入同目录临时文件，`sync_all` 后通过 rename 原子替换；旧版 v1 文件可读取，并在下次巩固时升级。测试覆盖跨会话重试、v1 升级、检查点损坏隔离、崩溃遗留临时文件忽略、原子替换失败后旧文件保持不变并可重试，以及不可用、损坏、逻辑超时、半写四类故障的运行时隔离。256 条记录、每轮 1,000 次维护基准连续 3 轮：内存巩固 p99 为 0.230–0.311 μs，文件巩固 p99 为 2.195–2.818 ms，文件重复任务 no-op p99 为 0.041–0.077 μs。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.556–0.582 μs，仍远低于 L0/L1 预算。工程决策维持文件端口不进入 L0/L1，只在 L5 或独立维护进程执行；当前保证进程中断下的原子可见性，不宣称父目录 fsync 或断电级持久化。M9 收口时为 38 项单元测试 + 12 项契约测试 + 5 项过载测试，全量 verify 通过。详细结果见 `prototype/m2/benchmarks/2026-12-03-m9-maintenance.md`。

2026-12-03 M10 维护批量巩固与组提交：新增 `MemoryStorePort::consolidate_batch` 和 `Runtime::consolidate_memory_batch`，多个维护任务合并为一次文件原子替换。批量语义与逐任务顺序执行等价：零 ID 整体拒绝；重复或更小 ID 不重复增强；新任务按顺序增加强度；文件端口先计算整批新增任务数，再一次增强记录并写入；失败时端口内存状态、检查点和目标文件均不变。运行时只按实际新增任务数增强热记忆，并为每个结果写巩固审计事件。批量基准连续 3 轮、每轮处理 4,096 个任务、256 条记录：batch=1/8/32/128 的文件吞吐分别为 468–484 / 3,612–3,799 / 15,152–16,379 / 59,089–61,126 任务/秒；batch=128 同轮相对 batch=1 约提升 126–129 倍。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.537–0.552 μs。工程决策维持文件端口不进入 L0/L1，只作为 L5 或独立维护进程的同步组提交边界；当前不引入线程或异步 worker，也不宣称父目录 fsync 或断电级持久化。M10 收口时为 42 项单元测试 + 14 项契约测试 + 5 项过载测试，全量 verify 通过。详细结果见 `prototype/m2/benchmarks/2026-12-03-m10-maintenance-batch.md`。

2026-12-03 M11 持久化恢复：文件端口单条追加写入在返回前执行 `sync_all`，写入或同步失败时尝试截断到追加前长度；`PartialWrite` 注入也改为回滚，不再留下永久损坏尾行。加载器只把最后一个换行之后的未完成行视为可恢复撕裂尾，并且在完整行全部解析成功后才截断及同步；完整坏行、坏检查点和坏 UTF-8 仍返回 `Corrupted`，不会为恢复尾行而掩盖真实损坏。连续 3 轮、每轮 50,000 次端口写穿：内存 p99 为 0.034–0.037 μs，文件 p99 为 0.298–0.405 ms，文件吞吐为 5,020–5,538 次/秒；相对 M7 未同步追加的 18.270–19.124 μs，p99 约增加 15.6–22.2 倍。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.537–0.570 μs。工程决策维持文件端口不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界；当前保证单条追加返回前的文件同步和进程中断后的撕裂尾恢复，不宣称父目录 fsync、首次创建目录项或断电级持久化。M11 收口时为 45 项单元测试 + 14 项契约测试 + 5 项过载测试，全量 verify 通过。详细结果见 `prototype/m2/benchmarks/2026-12-03-m11-persistence-recovery.md`。

2026-12-03 M12 维护任务日志与崩溃续跑：文件端口新增 `<memory-file>.tasks` 侧车日志，格式为 `FASTI-MAINTENANCE-V1` 头加 `A,<task_id>` 接受记录和 `C,<task_id>` 完成记录。接受日志先同步落盘，再执行 M10 批量巩固，最后同步写完成标记；重启后可查询 pending 任务并调用 `resume_maintenance_batch` 续跑。若崩溃发生在记忆已提交、完成标记未写入时，M9/M10 任务 ID 检查点会将重试判为 duplicate，避免二次增强。`MaintenanceResumeOutcome` 将执行结果与 `journal_error` 分开返回，完成日志未确认时调用方仍可确认记忆已提交并安全重试。日志加载复用 M11 的完整行验证后再截断撕裂尾规则，完整坏行、零 ID 和未知任务完成标记仍返回 `Corrupted`。连续 3 轮、每轮 128 批、256 条记录，batch=1/8/32/128 的日志任务吞吐分别为 350–402 / 2,806–3,044 / 5,647–12,174 / 31,481–32,682 任务/秒；batch=128 的日志 p99 为直接批量巩固的 2.26–3.14 倍，batch=1/8/32 受宿主机文件系统抖动影响更大，其中一轮 batch=32 出现 45.639 ms 的 p99 离群值。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.529–0.621 μs；端口写穿内存 p99 为 0.034–0.039 μs、文件 p99 为 0.274–0.353 ms。工程决策维持文件端口不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界；当前不压缩日志，不引入线程或异步 worker，也不宣称父目录 fsync 或断电级持久化。M12 收口时为 51 项单元测试 + 15 项契约测试 + 5 项过载测试，全量 verify 通过。详细结果见 `prototype/m2/benchmarks/2026-12-03-m12-maintenance-journal.md`。

2026-12-03 M13 真实进程崩溃演练：新增 `crash_recovery_tests.rs`，父进程启动同一测试二进制的子进程，在子进程到达接受、记忆提交、完成标记三个阶段后分别执行 `Child::kill()`；Linux 下断言退出信号为 `SIGKILL`，再重新打开文件端口核验日志、检查点、pending 和记忆强度。连续 3 轮实测：接受后崩溃时 pending 为 `[1,2]`、检查点为 0，续跑应用 2 个任务一次；记忆提交后崩溃时 pending 仍为 `[1,2]`、检查点为 2，续跑 2 个任务全部 duplicate，强度保持 7,000；完成标记后崩溃时 pending 为空、检查点为 2，无任务可续跑。M13 只增加集成测试，不修改生产 API，不引入崩溃钩子、线程或异步 worker；ready 文件仅用于跨进程同步。全量 verify 通过，测试为 51 项单元测试 + 15 项契约测试 + 4 项真实进程崩溃测试 + 5 项过载测试。工程边界维持为进程崩溃恢复，不宣称多写者并发、机器断电、父目录 fsync 或断电级持久化。详细结果见 `prototype/m2/benchmarks/2026-12-03-m13-crash-drill.md`。

2026-12-03 M14 维护日志增长治理：`MaintenanceJournal` 改为有序 `Vec` 加 `HashMap` 索引与 pending 计数，加载、接受和完成标记不再做全历史线性判重。新增 `FASTI-MAINTENANCE-V2,<watermark>` 格式，V1 保持向后兼容；压缩只在无 pending 时执行，目标水位取 journal 与记忆检查点的较大值，水位以上已完成条目保留，先写同目录临时文件并 `sync_all`，再原子 `rename`，失败时旧日志不变。接受新批次前若日志达到 1,024 条且无 pending，则自动压缩。50,000 个已完成任务的日志从 777,809 字节降到 27 字节，重开 p99 从 5.713–6.552 ms 降到 0.043–0.049 ms；压缩前、压缩后真实子进程 `SIGKILL` 演练连续 3 轮通过。全量 verify 通过，测试为 56 项单元测试 + 15 项契约测试 + 6 项真实进程崩溃测试 + 5 项过载测试。工程边界维持文件端口不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界；不引入多写者协议，不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。详细结果见 `prototype/m2/benchmarks/2026-12-03-m14-journal-compaction.md`。

2026-12-03 M15 L5 独立维护进程与 IPC 编排：新增 `fasti-maintenance` 二进制，通过本机 stdin/stdout 提供 `accept / resume / compact / status / quit` 行协议；进程启动时自动续跑 pending，续跑失败以非零码退出并交给监督器重试。Python 新增 `MaintenanceClient`，覆盖完整命令链与 `SIGKILL` 后重启自动续跑。真实子进程测试验证 worker 接受任务后被强制终止，重启后检查点前进、pending 清空且记忆只增强一次。连续 3 轮 IPC 基准：Python→worker `status` p99 为 26.168–27.269 μs，`accept + resume`（batch=8）p99 为 1.097–1.919 ms。全量 verify 通过，测试为 56 项核心单元 + 15 项契约 + 6 项真实崩溃 + 5 项过载 + 3 项维护进程单元 + 2 项维护进程集成测试。工程边界维持文件端口不进入 L0/L1，只作为 L5/独立维护进程的持久化边界；当前为单写者部署模型，不引入多写者锁协议，不提供网络服务、认证或多租户隔离，也不宣称父目录 fsync 或断电级持久化。详细结果见 `prototype/m2/benchmarks/2026-12-03-m15-maintenance-worker.md`。

2026-12-03 M16 维护进程监督器：新增 `fasti-maintenance-supervisor` 二进制与 `supervisor` 库模块。监督器独占 worker stdin/stdout，对外沿用 M15 行协议，并用保留命令 `health` 和专用响应 `ok\thealth` 过滤健康探测。支持正常退出不重启、异常退出自动重启、启动失败重试、健康超时终止重启、指数退避与抖动、稳定运行后退避重置、崩溃循环超限后非零退出。客户端输入在重启期间进入有界队列，超限返回 `err\tsupervisor_backpressure`；运行事件写 stderr，包含代次、PID、退出码/信号、退避延迟和失败原因。维护进程测试共 12 项通过，其中 5 项为 supervisor 真实子进程集成测试；全量 verify 通过。工程边界维持文件端口不进入 L0/L1、单写者、本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。详细结果见 `prototype/m2/benchmarks/2026-12-03-m16-supervisor.md`。

2026-12-03 M17 可观测性与运行审计：监督器运行事件升级为带时间戳、事件名、worker 代次和键值字段的 `SupervisorEvent`；新增默认 256 条的有界审计环，记录丢弃计数，容量为 0 时只丢弃审计不破坏主循环。新增重启、健康失败、启动失败和最近/累计/最大恢复耗时统计；监督器原子维护 `<memory-file>.supervisor.json`，包含最近 16 条结构化事件以查询退避历史，并新增 `fasti-maintenance-status` 只读查询状态、恢复统计和最近失败原因。真实子进程测试验证 SIGKILL 后代次、重启计数、存活状态和状态查询命令，崩溃循环超限后状态为 `failed`。维护进程测试共 16 项通过，全量 verify 通过。工程边界维持状态与审计仅属于 L5 运维面，不是持久化真相源，不引入网络、认证、多租户或多写者。详细结果见 `prototype/m2/benchmarks/2026-12-03-m17-observability.md`。

2026-12-03 M18 运维接口与部署样例：新增 `fasti-maintenancectl start / stop / status`，支持 PID 文件、日志文件、健康超时、退避上下限、崩溃循环阈值和重启窗口配置；`start` 创建独立会话并等待状态文件进入 `running`，`stop` 发送 SIGTERM 并在超时后升级为 SIGKILL。监督器新增 PID 文件生命周期与 SIGTERM/SIGINT 优雅停止，`--detached` 仅忽略 stdin EOF、不 fork；worker 新增 `--detached` 以支持 systemd 直接托管。新增两份互斥的 systemd 样例：内置监督器方案设置 `Restart=no` 避免双重监督，外部监督方案使用 systemd `Restart=on-failure` 与启动限流，但明确不提供应用级健康检查和恢复统计。真实子进程测试覆盖 detached 启动、状态查询、重复启动拒绝和停止后状态收敛。工程边界维持文件端口不进入 L0/L1、单写者和本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。详细结果见 `prototype/m2/benchmarks/2026-12-03-m18-operations.md` 与 `prototype/m2/deploy/systemd/README.md`。

2026-12-03 M19 长稳、故障注入与性能基准：新增 `prototype/m2/scripts/maintenance_resilience.py`，固化真实 SIGKILL、启动失败、健康超时、崩溃循环/重启风暴、恢复延迟、IPC、日志增长和 10 分钟 soak。监督器新增 500 ms 重启安全下限，默认初始退避同步调整为 500 ms。连续 3 轮真实 SIGKILL 均满足 accepted=2、pending=0、last_task_id=2、strength=7000；故障演练验证启动失败与健康超时可恢复，崩溃循环超限后 failed 且退出码为 2。恢复延迟 3 轮共 90 次总体 p99 为 649.226 ms；IPC 3 轮 status p99 为 33.813–34.137 μs，accept + resume（batch=8）p99 为 1.503–2.719 ms。24,000 任务日志增长基准采样最大 journal 为 16,027 字节。10 分钟 soak 完成 10,013 个维护周期、接受 80,104 个任务，期间 17 次真实 worker SIGKILL，结束 pending=0、lost_tasks=0、监督器非预期退出为 0；supervisor/worker 采样峰值 RSS 分别为 640/512 KB。全量 verify 通过。工程边界维持文件端口不进入 L0/L1、单写者和本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。详细结果见 `prototype/m2/benchmarks/2026-12-03-m19-resilience.md`。

2026-12-03 M20 阶段文档与 Git 收口：M16–M20 的 L5 维护子系统工程化闭环完成。新增 `prototype/m2/docs/MAINTENANCE-OPERATIONS.md`，汇总部署方式、手工运维、关键参数、状态事件、故障排查、资源日志与验收清单；新增 `prototype/m2/benchmarks/2026-12-03-m16-m20-phase-summary.md`，记录阶段结论、里程碑提交、验收矩阵、工程约束和已知限制。阶段验收全部通过；总纲、根 README、M2 README、changelog、基准报告与原始输出完成回写。工程边界继续维持文件端口不进入 L0/L1、单写者、本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。

2026-12-03 M21 内生驱动与持久目标账本：Rust 核心新增 `DriveState` 与 `GoalLedger`，驱动采用 0–10,000 基点并支持有界增减、衰减、总压力和稳定并列裁决；目标覆盖 Proposed、Active、Suspended、Completed、Abandoned，记录版本、原因码、证据和逻辑时间。新增 `GoalStorePort`、内存实现和 `FASTI-GOALS-V1` 文件实现，支持幂等转移、torn-tail 恢复、原子快照压缩与重启后 ID 续接。`Runtime` 扩展为记忆与目标双存储泛型，目标或驱动写入失败时回滚热状态并记录因果审计故障；`GoalOrigin` 明确没有 User 变体，世界事件不自动创建或激活目标。118 项测试及全量 verify 通过；20 万次目标生命周期 Release 基准连续 3 轮 p99 为 2.758–2.927 μs。工程边界维持文件目标端口不进入 L0/L1、单写者部署，不引入网络、认证、多租户、多写者或断电级持久化承诺。详细结果见 `prototype/m2/benchmarks/2026-12-03-m21-goals.md`。

2026-12-03 M22 注意分配与评价：新增 `Appraisal` 与 `AttentionManager`，以威胁、新颖性、目标相关性、不确定性、可靠性和打断成本计算有界注意显著性；默认 4 个焦点槽和 32 个队列槽，支持放行、抢占、排队、降级、丢弃和搁置。高威胁抢占受威胁阈值、1,500 基点滞回和 50 ms 冷却共同约束；队首候选等待 1 s 后可防饥饿晋升；焦点显著性按 1,000 bp/s 衰减。新增 `ProgressWitness` 位掩码与无进展硬上限，连续 3 个无见证周期后睡眠 100 ms，睡眠期间新候选搁置。Runtime 接入世界事件评价、注意决策与进展见证审计、空闲 tick 维护、快照和统计；`MemoryHistory` 新增内容索引用于新颖性判断。134 项测试及全量 verify 通过；20 万次注意周期 Release 基准连续 3 轮 p99 为 0.184–0.185 μs。注意显著性只用于排序，不是 M23 动作价值；M22 尚未门控动作选择。详细结果见 `prototype/m2/benchmarks/2026-12-03-m22-attention.md`。

2026-12-03 M23 决策与短程规划：Rust 核心新增 `DecisionEngine`，从目标、记忆证据、驱动和躯体状态生成有界候选；安全门优先，八账本分存目标、信息、能力、维护、关系、一致性、风险成本和经济成本。深度/节点受限 DFS 保留前缀计划，Pareto frontier 与词典序仲裁显式记录价值冲突；SplitMix64 种子探索只可在安全合格的可执行 frontier 内选择替代计划。高模糊且高后果候选必须转询问，询问携带问题码、证据位图、等待策略和超时；承诺切换计入资源成本、复核期拦截并审计退出成本。Runtime 输出决策、计划、逐步、拒绝、冲突、截断、探索、询问与承诺切换审计；Wait/Sleep/Drop 不再伪造有效决策见证。154 项测试及全量 verify 通过；20 万次决策周期 Release 基准连续 3 轮 p99 为 11.630–12.632 μs。工程边界维持不接大模型、自然语言、网络、多智能体、真实机器人或多写者。详细结果见 `prototype/m2/benchmarks/2026-12-03-m23-decision.md`。

2026-12-03 M24 确定性四区沙箱与有界情境学习：Rust 核心新增 `DeterministicSandbox` 与 `LearningLedger`，并把 Runtime 扩展为记忆、目标、学习三存储泛型。沙箱维护 Resource、Threat、Uncertainty、Maintenance 四个有界水位区（0..=10,000 bp），只做确定性整数运算，无 I/O、无随机数、无浮点；执行 Observe、AdvanceGoal、MitigateThreat、Maintain 四类可执行动作，输出奖励基点、目标进度增量、各区水位增量、能量成本与证据令牌；重复或回退动作编号、不支持动作、缺目标信息的推进动作一律拒绝。学习账本按「动作 + 目标类型 + 四区水位桶」打包情境 key，维护期望奖励与快/慢误差 EMA、尝试次数与有界置信度；指导解析逐级回退（精确情境 → 同动作同目标 → 同动作全局），回退层按尝试次数最多 → 最近更新 → key 最小选取单条，不做跨情境统计聚合；各动作槽位独立解析，不跨动作混桶；条目容量默认 256、近期更新窗口默认 64，容量满时按尝试次数最少 → 最旧 → key 最小确定性淘汰；快照携带编号水位与累计更新计数，可跨会话恢复。`Runtime<S, G, L>` 新增 `LearningStorePort` 第三存储泛型，配套 `InMemoryLearningStore` 与 `FileLearningStore`；文件学习存储为追加日志 + 原子快照替换 + 1,024 行 best-effort 自动压缩。条目容量与近期更新窗口有界；压缩失败保留高水位并在下次追加时重试，但失败被吞掉且当前无 compaction failure 计数，持续失败时 `U` 行仍可能无界增长，需由运维监控。反馈的跨会话结果编号取自学习账本 `next_outcome_id`，沙箱本地 `outcome_id` 仅作本地审计引用。动作离开总线后在沙箱执行前再过一次同一行动门控（二次安全门），保留可逆性信息。驱动以沙箱四区为权威源镜像：Threat/Uncertainty/Maintenance 取对应绝对水位，Energy = 10,000 − Resource，Threat 仍与外部世界威胁取 max，Commitment 保留不做 delta 累加；目标推进达到 target 必须在同一副本账本内显式完成，不能只截断进度。提交顺序为预览 → 追加学习更新 → 驱动四区与目标进度/完成批量落盘 → 学习账本 apply → 回写真实沙箱。学习追加或目标提交失败时，真实沙箱与热目标账本均不提交，热学习编号不推进；`learning.apply` 位于目标提交之后，若其失败则目标可能已提交（preview 已校验，正常路径不应触发），真实沙箱仍不回写。学习存储可能已保留幂等候选更新，重试时逐项校验后吸收。跨文件只保证 at-most-once：学习追加后、目标提交前崩溃可能使目标进度落后于学习水位且不自动重放；候选 N 若因目标切换/废弃或原动作不可重试而无法吸收，会阻塞后续不同动作，需显式恢复或人工处置。Runtime 统计新增 `sandbox_actions`、`sandbox_action_failures`、`learning_updates`、`learning_duplicates`、`learning_store_failures`；快照新增四区水位、学习条目数、累计更新数与学习进度基点。222 项测试及全量 verify 通过；20,000 次沙箱+学习 Release 基准连续 3 轮均执行 20,000 次真实动作与学习更新，p50 为 0.429–0.434 μs、p99 为 0.656–0.740 μs、吞吐为 1.91–1.99 M 次/秒。工程边界维持不接大模型、自然语言、网络、真实机器人、多智能体或多写者；Sandbox Resource 无自动恢复或 Rest 动作，长时间运行须由外部注入回补，当前不是资源自持闭环。详细结果见 `prototype/m2/benchmarks/2026-12-03-m24-sandbox-learning.md`。

2026-12-03 M25 自主闭环验收与阶段收口：新增独立 `fasti-autonomy` 验收工位，不把环境脚本或定时器塞进 L0/L1。工位使用 `Runtime<FileMemoryStore, FileGoalStore, FileLearningStore>` 与 `DeterministicSandbox`，只通过公开 API 注入世界/沙箱事件、提议并激活目标、执行 tick/pump、恢复文件存储和采样资源上界。目标来源仅 `InternalDrive`、`WorldEvent`、`Maintenance`；定时器只负责唤醒和注入环境事件，不直接生成目标。100 ms tick 脚本每 5 秒回补资源和躯体能量、7 秒注入新证据、19 秒注入威胁、31 秒注入维护压力，1 秒周期决策，45 秒目标冷却；每 300 秒从记忆/目标/学习文件恢复，并把逻辑时钟推进到重启前水位。验收报告累计目标接受/完成/放弃、行动、学习、故障、队列/输出/审计/目标/记忆/学习容量、RSS、状态文件字节数与确定性 trace hash；正常 soak 要求至少完成 1 个目标、0 已接受目标丢失、0 重复完成、行动与学习非零、各容器有界、0 审计/存储/沙箱行动故障。M25 暴露并修复四个核心问题：紧凑目标快照后继续追加 `T` 过渡行会导致重开 `Corrupted`；同一 tick 双决策可能让已完成目标收到第二个动作并触发 `InvalidGoal`；首次 30 分钟 soak 在 60 秒后因躯体能量耗尽停在 21 次行动，随后新增慢路径 `Runtime::restore_energy` 并由环境脚本每 5 秒恢复躯体能量；trace hash 初版只覆盖最后一个事件，现改为把前序 hash、重启代数、事件字段与因果父节点继续哈希的链式摘要。229 项测试及全量 verify 通过；1000 tick 短 soak 完成 142 次重启、40 个目标全部完成、86 次沙箱行动与学习更新、0 丢失、0 重复完成、0 故障；确定性重放 trace hash 一致；记忆故障注入被审计且闭环继续；固定情境晚期预测误差低于早期。L2 cognitive tick p99 为 1,821 ns，L3 regulation tick p99 为 1,893,082 ns。30 分钟真实 soak 通过：18,000 tick、5 次重启、1,077 次沙箱行动与学习更新、40 个目标全部完成、0 丢失、0 重复完成、0 故障；峰值审计 7,435、目标 40、记忆 1,428、学习 63、RSS 2,404 KB、状态文件 139,562 B，均在上界内；trace hash 为 `6803819017371987260`。本轮记录 3 次 tick 超时、最大 tick 198.109 ms，因此不宣称硬实时。详细结果见 `prototype/m2/benchmarks/2026-12-03-m25-autonomy.md`。工程边界维持不接大模型、自然语言、网络、真实机器人、多智能体、多写者、多租户或断电级持久化；沙箱四区仍为纯内存状态，重启后从固定初始水位开始。

### 5.11 L6 能力底座与权威底座边界（v0.43 评审闭环）

【条款 ID：SPEC-L6-01｜能力与权威分离】L6 大模型或感知模型是独立进程/服务中的能力适配器，可提供语言理解、状态摘要、意图解释、候选计划、候选目标、候选动作和弃权建议；它不是事实权威、记忆权威、自我权威、目标权威或动作权威。

【条款 ID：SPEC-L6-02｜只读输入与有界候选】M40/M41 阶段，L6 只能读取版本化只读状态快照，并向独立、有界、可审计、可过期、可回滚的候选区提交 `ProposalEnvelope`。候选信封至少记录来源类别、协议版本、模型版本（非 L6 事件为 `NotApplicable/0`）、输入快照 hash、证据引用、父事件、置信度、适用范围、TTL、处置状态和回滚 ID。

【条款 ID：SPEC-L6-03｜Runtime 单一写者】Memory、Goal、Learning、SelfModel、OtherModel、SocialMirror 的事实账本或派生视图只能由 Runtime 按既有端口、门控和事实事件维护。L6 不得持有事件 `Publisher`，不得直连存储实现，不得直写 `MemoryRecord`、`GoalLedger`、`SelfModel`、`OtherModel`，也不得绕过 `ActionGate`、`WorldBoundary` 或沙箱二次门执行动作。

【条款 ID：SPEC-L6-04｜提议权与授权权分离】L6 可以提交 `GoalProposal`、`ActionProposal`、记忆候选或自述候选；这些对象在通过 Runtime、ActionGate、WorldBoundary、证据链和审计规则前没有事实效力。任何自然语言请求、模型置信度或流畅表述都不构成执行授权。

【条款 ID：SPEC-L6-05｜候选层与稳定层分账】M40/M41 不修改稳定记忆磁盘 DTO，不把模型先验写入长期事实层；M42a 仅对 Memory 开放稳定 provenance schema、旧数据默认来源、V1–V4 版本迁移、恢复兼容和持久双 Runtime 重放；M42b 落地只读工程矫正台账和既有账本证据引用；M42c 仅在既有 `memory.fasti` 内追加 R/G/S 成长事件流水，并由 Runtime 内存注册表确定性重建，不新增第四主状态文件或跨文件事务，也不把注册表写成新写者或决策中枢；M43 在同一 `memory.fasti` 内追加 IV/IE/IC/IN/IT 身份行，身份写入只经 Runtime crate 内权威窄门，身份与稳定层不保存自然语言原文。没有来源、版本、证据、父事件、有效期、处置状态和回滚路径的内容不得 promotion；Goal、Action、SelfRevision、Goal V1、Learning V1 不在本阶段开放。

【条款 ID：SPEC-L6-06｜指标边界】先验/经验比例、候选晋升率、反例采纳率、回滚和重放一致性等只作为数据卫生与故障发现指标，不证明人格、自我意识、个体形成或长期社会接受。第 7 节门槛 8 仍须由独立外部长期观察协议回答。

【条款 ID：SPEC-L6-07｜进程外响应必须关联原请求】进程外（out-of-process）模型的响应帧只有在同时满足以下五条时才允许改变任何状态：① 命名了本会话签发的原请求 ID；② 重复了原请求的输入快照指纹；③ 报告的模型版本与签发时记录的期望版本一致（期望版本为 0 表示不校验）；④ 帧协议版本受支持；⑤ 落在逻辑有效期内（T 签发最迟 T+2 收集，T+3 起作废）。任一条不满足的响应只记观测计数，不入候选队列、不动熔断、不发审计、不写稳定状态；同一请求的重复响应幂等。逻辑有效期只用逻辑 tick 计，不使用墙钟。进程外通道不豁免 `SPEC-L6-01` 至 `SPEC-L6-06` 的任何一条：进程外候选仍是候选，仍无事实效力、仍无授权权、仍不得写稳定层。

**条款 ID：SPEC-L6-08｜进程外候选的可提升资格与双指纹证据**进程外候选只能经**专用提升入口**获得事实效力，同步提升入口对进程外信封一律拒绝（返回 `SnapshotExpired`，不改任何状态）。专用入口的判定顺序固定为：信封存在 → 来源必须是进程外适配器 → 协调器链接表能给出原请求 ID → 账本终态环仍有该请求记录 → 记录处置必须是 `Admitted` → 记录签发指纹等于信封 `input_snapshot_fingerprint` → 其余判据与同步路径完全同序（kind、证据条数与非零、`parent_event_id != 0`、有效期、关系键、重复内容、记忆写入、溯源事件、存储、accept、标准提升审计、自我/他者/社会镜映重建）。**唯一被替换的判据是「当前状态必须等于签发快照」**——进程外响应必然晚于签发快照至少一个逻辑 tick，该判据对进程外通道结构性不可满足；溯源口径不降级（信封指纹仍是模型当时看到的状态）。提升成功后必须追加一条双指纹审计事件，载荷固定为（信封 ID、请求 ID、签发指纹、提升时刻状态指纹），其中提升时刻状态指纹在**任何写入之前**捕获，必须可由第三方用公开快照访问器独立重算。任一步拒绝都不得改变稳定状态、信封处置、账本与审计。链接表与终态环都是有界易失结构，被挤出后的拒绝是**预期行为**而非故障（`OutboundLinkMissing` / `OutboundRecordUnavailable`）。进程外通道仍不豁免 `SPEC-L6-01` 至 `SPEC-L6-07` 的任何一条：进程外候选在被提升之前仍是候选，仍无事实效力、仍无授权权、仍不得写稳定层。

**条款 ID：SPEC-L6-09｜宿主会话握手与只读健康视图**进程外宿主必须通过显式握手建立会话，握手判定顺序固定为：协议版本受支持 → session nonce 非零 → 模型版本非零 → 无未结算请求；只有全部通过才绑定 nonce 与期望模型版本，且**请求序号不重置**（请求 ID 永不复用）。拒绝只记观测计数，不改 nonce、序号、待结算集合与终态环。签发请求时 `expected_model_version` 取握手绑定值；绑定值为 0 时回落端口自报版本（保持既有行为）。宿主健康是**只读派生视图**（六态、固定优先级），调用前后账本、统计与待结算集合不得有任何变化，**不得驱动熔断、不得改判定、不得改签发**；健康值只供运维判读，不构成任何自动兜底或授权依据。绕过握手的裸 nonce setter 仅保留给测试与低层宿主，真实宿主只能走握手。

**条款 ID：SPEC-L6-10｜双轨确定性门禁：出站派生事件封闭集合与内容不入链**出站（out-of-process）通道派生出的审计事件种类是**封闭集合**：只有 `KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54` 与 `KIND_OUTBOUND_PROMOTION_DISPOSITION = 55` 属于出站派生，判定函数 `is_outbound_derived_audit_kind` 对其它任何种类（含同步处置 49）必须返回假；出站路径产生的全部审计事件都必须落在该集合内，同步路径的处置事件必须仍是 49 且字节不变，出站处置事件的载荷形状必须与同步处置事件完全一致。种类必须按**信封来源结构性判定**，不得依赖调用点传标志。**模型内容不得进入任何审计链**：出站派生事件的载荷字不得等于或派生自模型内容 token；记忆内容只允许出现在 `MemoryHistory` 与溯源事件里。**轨道互不相交**：出站派生事件只允许进入独立出站链 `trace_hash_outbound`，不得更新 `trace_hash` 与 `trace_hash_v2`；其它事件只允许进入两条主链，不得更新出站链；三条链的字段顺序与算法版本必须各自显式版本化，出站链算法或字段顺序变化必须递增 `TRACE_HASH_OUTBOUND_VERSION`。默认路径不得产生出站派生事件，出站链必须恒等于种子派生初值。本条款**不**保证「接入真实模型后整条主链仍逐位可重放」：模型内容经提升进入记忆后必然改变后续稳定侧行为，因此「允许内容进记忆」与「整条主链跨内容逐位可重放」原理上互斥；跨结构（草稿数量、到达时刻不同）的完全可重放属未决设计决策，不得由本条款推出。进程外通道仍不豁免 `SPEC-L6-01` 至 `SPEC-L6-09` 的任何一条。

**条款 ID：SPEC-L6-11｜结构无关语义链与宿主主动探测**语义链 `trace_hash_semantic` 是与因果链（`trace_hash` / `trace_hash_v2`）并列的**另一种**链，其字段顺序固定为（上一轮语义摘要 → `restarts` → `source` → `target` → `kind` → 4×`payload`），**不得**链 `id`、`time_ns`、`parents` 与 `parent_len`；累加器与初值派生口径必须与 `trace_hash_v2` 一致，算法或字段顺序变化必须递增 `TRACE_HASH_SEMANTIC_VERSION`。语义链的路由必须与两条因果链完全一致：出站派生事件（`{54, 55}`）不得进入语义链，其它事件必须进入。语义链的**三条原理性边界**必须随链一起声明，不得由语义链推出「跨结构完全可重放」：① 载荷内嵌的 id 仍进链；② 事件条数不同则摘要不同；③ 内容不同则摘要不同。主动探测 `ping` 是**封闭五值**结局（`Answered` / `Refused` / `Unanswered` / `Unsupported` / `NotBound`），trait 默认实现必须返回 `Unsupported`；探测**必须立即返回**，宿主实现需往返时必须在自身实现内做有界等待并报告 `Unanswered`，**不得阻塞 tick**，且只允许使用逻辑 tick。**未绑定会话时不得调用宿主**，必须直接返回 `NotBound`。一次探测**只允许移动自己的只读计数**，不得改变待结算集合与签发预算、终态环、请求序号、session nonce、期望模型版本、熔断状态、六态健康读数、审计环长度与内容、稳定状态与候选队列；探测**不得产生审计事件**、**不得驱动熔断**、**不得改判定**、**不得改签发**、**不得构成任何授权**——它只回答「宿主进程此刻是否应答」。探测不得通过升协议版本或改动请求 / 响应帧 schema 实现。进程外通道仍不豁免 `SPEC-L6-01` 至 `SPEC-L6-10` 的任何一条。

**条款 ID：SPEC-L6-12｜出站签发治理：并发声明只收窄、签发上限拒绝零副作用**宿主并发声明必须被夹取在 `[1, L6_MAX_PENDING_REQUESTS]` 内，有效 pending 上界为 `min(声明值, L6_MAX_PENDING_REQUESTS)`；**声明只能收窄签发、不得放宽**——任何越界声明都不得使有效上界超过冻结常量。声明必须走**独立显式 setter**，不得通过改动握手签名实现。**未声明不是安全状态**：未声明时行为与 M48.1 一致，真实宿主必须显式声明（单并发宿主必须声明 1）。累计签发上限必须在 `prepare_request` 最前判定（早于 pending 上界判定、早于序号自增）；超限时**只允许移动 `budget_rejections`**，不得创建请求、不得烧序号、不得调用宿主 `submit`、不得改判定、不得静默重试、不得发审计事件、不得驱动熔断。`0` 是合法上限。账本易失，因此上限是**单进程会话预算**；**token 级成本控制归宿主侧**，核心不得通过升协议版本或改动请求 / 响应帧 schema 来统计 token。签发治理不得改变默认路径行为：两道闸未声明时必须与 M48.1 逐位一致，不得使既有 trace hash 漂移。本条款**不**授权任何签发行为改动（事件驱动签发、签发触发理由分布、窗口放宽均属未决设计），也**不**解决「L6 该问什么、该答什么」——该问题登记于 `M48.4-PREMISES-2026-12-05.md` §4.1。进程外通道仍不豁免 `SPEC-L6-01` 至 `SPEC-L6-11` 的任何一条。

**M48.4.0 实现状态（v0.60，工程约束）**：Rust M2 已落地结构无关语义链与主动探测：`fasti-autonomy` 的 `TraceChains` 增 `semantic` 字段（四条链：`main` / `main_v2` / `semantic` / `outbound`），`absorb` 在主链分支末尾追加语义链（不链 `id` / `time_ns` / `parents` / `parent_len`），`stable_trace.rs` 新增 `TRACE_HASH_SEMANTIC_VERSION = 1`，报告新增 `trace_hash_semantic` / `trace_hash_semantic_version`；`l6_outbound.rs` 新增 `L6OutboundPingOutcome`（五值 + `code()` / `reached_host()` / `from_code()`）、trait 默认方法 `ping`、六个探测计数与 `L6OutboundLedger::record_ping`；`l6_coordinator.rs` 新增 `outbound_probe_host`（未握手直接 `NotBound`，不调用宿主）；`runtime.rs` 新增公开入口 `probe_l6_outbound_host`。`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1；事件种类未增（最大仍 55）；默认 `tick()` 与 `tick_with_outbound_model` 零改动（探测不被任何既有路径调用，ci-smoke 三条既有链均未漂移）；真实宿主接入仍属 M48.4 本体，其前置契约第 4 条（跨结构可重放路线）与第 5 条（主动探测契约）已由本轮决策并落地，第 6 条外部条件（宿主形态、账号与密钥归属、成本上限、隐私边界）仍待提供。

**条款 ID：SPEC-OPS-01｜设备间迁移与备份：字节级导出导入、自校验清单、封闭拒绝与统一白名单**迁移只允许**字节级**复制，**不得**打开任何存储端口、**不得**构造运行时对象、**不得**解析状态行——打开端口可能写盘，导出必须只读；复制解析逻辑等于第二套 parser 必然与主实现漂移。可迁移的文件是**封闭白名单**：`memory.fasti` / `memory.fasti.tasks` / `goals.fasti` / `learning.fasti`，其中维护日志必须随包（它持有已接受未落盘的维护任务，遗漏即丢数据）。清单必须是**纯文本、行序固定、自校验**的：版本行 + 每个白名单文件一行（名称 / 字节数 / 换行数 / FNV-1a 64）+ 两条固定声明（不含密钥、不含审计环）+ 覆盖其前全部字节的自校验和；清单**不得**记录任何时刻，必须是内容的纯函数。缺失文件必须记为空校验和并在导入时不写，不得静默跳过。导入必须**先全量校验、全部通过才写**，校验阶段零写入；**不得覆盖**（目标任一白名单文件非空即拒绝）、**不得合并**、**不得静默修复**、**不得回滚**；包内除清单与白名单文件外不得有任何其它文件。拒绝必须是**封闭原因码**，稠密且可 round-trip。**密钥与审计环不得跨设备**：审计环易失、设备本地、非文件，其 id 与时间戳会与身份 scope 跳变检测和恢复差异检测冲突。迁移**不保证**行可被当前 reader 解析——该验证属既有恢复 / 状态入口，不得由本条款推出。迁移实现**不得**进入 `crates/*/src`：状态文件命名与写文件 API 受 M39 单写者边界冻结，迁移属部署侧操作。**备份与迁移必须使用同一封闭白名单**（由静态测试锁定，防止两份清单漂移）；维护日志在**备份侧是可选**（它只在首次接受维护批次时创建，缺失是常态，缺失不算失败），在**迁移侧记为空校验和且导入时不写**；备份侧存在时必须一并备份 / 暂存 / 恢复 / 校验。维护日志的**撕裂尾行不是损坏**（下次打开存储会静默截断、已完整行不丢、不报错），因此不得对它做「必须报人工处置」的演练；日志**损坏**（未知行 / `C,` 无对应 `A,` / `task_id == 0` / 头部不可解析）会让记忆存储打不开，只能由**真实运行**暴露——`status` 只读入口与不带真实运行的备份演练都看不见它。

**M48.5 实现状态（v0.61，工程约束）**：Rust M2 已落地出站签发治理：`l6_outbound.rs` 的 `L6OutboundLedger` 新增 `host_concurrency` / `max_issued_requests` 两字段与 `set_host_concurrency` / `host_concurrency` / `pending_cap` / `set_max_issued_requests` / `max_issued_requests`，`L6OutboundStats` 新增 `budget_rejections`，`prepare_request` 在最前加上限判定、pending 上界判定改用 `pending_cap()`；`l6_coordinator.rs` 新增五个 `outbound_*` 薄转发；`runtime.rs` 新增公开入口 `set_l6_outbound_host_concurrency` / `l6_outbound_host_concurrency` / `l6_outbound_pending_cap` / `set_l6_outbound_max_issued_requests` / `l6_outbound_max_issued_requests`。`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1；请求帧 7 字段未增；事件种类未增（最大仍 55）；**默认行为零改动**（两道闸未声明时与 M48.1 逐位一致，ci-smoke 四条链均未漂移）。

**M49.1 实现状态（v0.63，工程约束）**：落地 `prototype/m2/scripts/backup-drill.sh` 的可选日志口径（`OPTIONAL_STATE_FILES=(memory.fasti.tasks)`、`BACKUP_FILES` = 必选 + 存在的可选、输出 `journal=<present|absent>`）与 `crates/fasti-maintenance/tests/m49_1_backup_alignment_tests.rs`（6 项静态对齐与边界锁定）。**全部 crate 生产代码零改动**、`m39_boundary_tests.rs` 未改、`scripts/migrate.py` 未改。端口仍 10、placeholder 仍 `["SelfSocialPort", "ModelPort"]`、`fasti-core` 依赖仍为空、事件种类最大仍 55、四条 trace hash 均未漂移、矩阵 131 行 / 12 卷不变。

**M49.1 证据边界（脑事实禁区）**：6 项静态测试只证明「备份与迁移使用同一封闭白名单、日志在备份侧按可选处理、日志在 crate 源码里不被命名、`status` 仍只体检三个主文件」可引用、可审计、可重放；**不**证明备份完整性（无 RPO / RTO 承诺）、**不**证明日志可被当前 reader 解析、**不**证明任何模型能力、人格、自我意识、主观体验、门槛 7 或门槛 8。

**M49 实现状态（v0.62，工程约束）**：落地 `prototype/m2/scripts/migrate.py`（python3 标准库，导入白名单恰好 `__future__` / `argparse` / `os` / `sys`——无时钟、无网络、无子进程）与 `crates/fasti-maintenance/tests/m49_migration_tests.rs`（12 项，以子进程驱动脚本）。**全部 crate 生产代码零改动**：`fasti-core` / `fasti-autonomy` / `fasti-bench` / `fasti-maintenance` 的 `src/` 一个字节未改，`m39_boundary_tests.rs` 未改，端口仍 10、placeholder 仍 `["SelfSocialPort", "ModelPort"]`、`fasti-core` 依赖仍为空、事件种类最大仍 55、四条 trace hash 均未漂移、矩阵 131 行 / 12 卷不变。实测：导出 → 导入往返 4 个文件逐字节一致；同源两次导出清单逐字节相同；篡改 / 缺声明 / 未知版本 / 越白名单 / 目标非空 / 目录缺失各自命中正确拒绝码且目标零写入。

**M49 证据边界（脑事实禁区）**：`m49_migration_tests.rs` 12 项只证明「导出 / 导入的字节一致性、清单自校验、拒绝路径的零写入可判定」可引用、可审计、可重放、可回滚；**不**证明行可被当前 reader 解析，**不**证明跨设备迁移后身份 / 关系 / 恢复检测不报差异（那属 M44.4 / M44.5 的既有检测），**不**证明任何模型能力、人格、自我意识、主观体验、门槛 7 或门槛 8。

**M48.5 证据边界（脑事实禁区）**：`m48_5_issuance_governance_tests.rs` 7 项只证明「并发声明只会收窄签发、上限拒绝的零副作用可判定、默认行为零漂移」可引用、可审计、可重放、可回滚；**不**证明任何签发节奏合理（事件驱动签发未落地），**不**证明真实宿主可用，**不**解决「L6 该问什么、该答什么」，不证明任何模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 或门槛 8。

**M48.4 本体状态（v0.61，挂起）**：真实模型进程外宿主接入**尚未开工**。用户判定「这样搞只是白烧 token」，需进一步讨论。前提与开放问题冻结于 `prototype/m2/docs/M48.4-PREMISES-2026-12-05.md`（§1 用户已拍板前提 / §2 已核实事实 / §3 助手拍板 / §4 开放问题 / §5 不采纳项）。核心未决：请求侧全是计数器与 basis point、响应侧全是数字且 `content_token` 无语义空间约定，因此语言模型唯一值钱的语义能力被协议完全绕过；被强制产出还会污染持久记忆并破坏稳定侧可重放性。在 §4.1 收敛前**不得**创建 M48.4 工单、**不得**写 M48.4 任何代码。

**M48.4.0 证据边界（脑事实禁区）**：`m48_4_0_pre_tests.rs` 5 项、`fasti-autonomy` 单测 4 项与 `autonomy_tests.rs` 1 项只证明「结构差异下语义序列是否相同可判定、探测的零副作用可判定、默认路径零漂移」可引用、可审计、可重放、可回滚；**不**证明跨结构完全可重放已实现（原理上不可达，见 `SPEC-L6-11` 三条边界），不证明真实宿主可用、不证明探测在真实 IPC 下的超时与重试行为，不证明任何模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 或门槛 8。

**M48.3 实现状态（v0.59，工程约束）**：Rust M2 已落地双轨确定性门禁：`event.rs` 新增 `KIND_OUTBOUND_PROMOTION_DISPOSITION = 55` 与 `is_outbound_derived_audit_kind`（只认 `{54, 55}`）；`runtime.rs` 的 `record_promotion_audit` 按 `envelope.source == L6ProposalSourceCategory::OutOfProcessAdapter` 选 55 / 49，载荷形状不变；`fasti-autonomy` 抽出 `TraceChains`（`main` / `main_v2` / `outbound` / `outbound_events`）与 `audit_chain_of(kind)` 路由，出站派生事件只链 `trace_hash_outbound`；`stable_trace.rs` 新增 `TRACE_HASH_OUTBOUND_VERSION = 1`；报告新增 `trace_hash_outbound` / `trace_hash_outbound_version` / `outbound_audit_events`。`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；默认 `tick()` 零改动（ci-smoke `trace_hash` 与 `trace_hash_v2` 均未漂移）；真实宿主接入改立 M48.4，其前置契约（握手唯一入口、内容不进任何链、成本/隐私/密钥边界、跨结构可重放路线待决）已在 M48.3 工单 §8 冻结。

**M48.3 证据边界（脑事实禁区）**：`m48_3_dual_track_tests.rs` 8 项、`fasti-autonomy` 单测 3 项与 `autonomy_tests.rs` 1 项只证明「哪些事件可以进哪条链、内容为什么不进链、默认路径零漂移」可引用、可审计、可重放、可回滚；不证明真实模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 或门槛 8，也不证明接入真实模型后整条主链仍逐位可重放。

**M48.2 实现状态（v0.58，工程约束）**：Rust M2 已落地进程外候选的专用提升入口 `Runtime::promote_outbound_memory_proposal`（判定顺序见 `SPEC-L6-08`）、账本终态记录补记签发指纹与期望模型版本（`L6OutboundTerminalRecord` / `terminal_record_of`）、协调器侧信封→请求链接表（有界 `L6_MAX_ENVELOPE_LINKS = 32`，超出丢最旧）、握手 `begin_session` 与 `L6OutboundSessionOutcome`（5 值，见 `SPEC-L6-09`）、只读健康视图 `L6OutboundHostHealth`（6 值，见 `SPEC-L6-09`）、新增 `KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54` 双指纹审计。`L6ProposalEnvelope` 结构零改动；`l6_model.rs` 一个字节未改；默认 `tick()` 零改动（ci-smoke `trace_hash` 未漂移）；溯源事件的 `protocol_version` 按来源选择出站/同步协议版本（当前两者同为 1，字节不变）。

**M48.2 证据边界（脑事实禁区）**：`m48_2_promotion_tests.rs` 10 项与 `l6_outbound` 模块单测 14 项只证明「进程外候选凭什么可以被提升、凭什么不可以」可引用、可审计、可重放、可回滚；不证明真实模型能力、语言理解、感知、行动、人格、自我意识、主观体验、门槛 7 或门槛 8。M48.3（真实模型进程外适配器 + 双轨确定性门禁）不在本轮，其前置契约已在 M48.2 工单 §8 冻结。

**M48.1 实现状态（v0.57，工程约束）**：Rust M2 已落地进程外异步协议（前置里程碑，不接真实模型）。协议面在 `crates/fasti-core/src/l6_outbound.rs`：独立协议版本 1、请求/响应帧、封闭 8 值处置、12 项只读计数、`L6OutboundModelPort` trait、Placeholder 与 Scripted 端口、有界账本（pending ≤ 2、终态环 ≤ 16、窗口 2 tick、`request_id = (session_nonce << 32) | 单调序号`）。`l6_model.rs` 一个字节未改，同步 `evaluate` 签名冻结；装了进程外端口的 tick 不再走同步 lane；默认 `tick()` 零改动；端口由调用方按 tick 注入，Runtime 不持有进程外句柄。lane 内固定顺序为「先过期 → 再收集并判定 → 最后视容量签发新请求」。熔断只由 `submit` 被拒与「已关联、在窗口内」的内容不合法驱动，永不响应的宿主不会打开熔断器。来源枚举 additive 追加 `L6ProposalSourceCategory::OutOfProcessAdapter = 8` 与 `StableProvenanceSource::OutOfProcessAdapter = 14`，默认路径永不产生、M48.1 不落盘。

**M48.1 已核实结论 `OPEN-M48-2A`（工程约束）**：进程外响应至少比签发快照晚一个逻辑 tick，而 `L6ReadOnlySnapshot::fingerprint()` 含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`（`l6_model.rs` 的 `StableHash for RuntimeSnapshot` 写入 `time_ns`），因此任何进程外候选都无法通过 `promote_memory_proposal` 的快照新鲜度门：实测返回 `SnapshotExpired`，状态文件零变化，信封保持 `Pending`。M48.1 不做重绑定，因为把信封指纹改写为入场时刻指纹会把「模型看到的就是这个状态」降级为「入场时刻的状态」，并需要新增审计字段、触碰既有审计 payload 编码。进程外候选如何获得可提升资格，是 M48.2 的前置设计决策，两个候选方案为：入场时刻重绑定 + 双指纹审计，或把窗口收紧到同一逻辑处理窗口内的同步往返。**收口补记（v0.58）**：M48.2 采纳「保留签发指纹 + 专用提升入口 + 双指纹审计」方案解掉本条（见 `SPEC-L6-08`），未做入场时刻重绑定，溯源口径未降级。

**M48.1 证据边界（脑事实禁区）**：`m48_outbound_tests.rs` 16 项与模块单测 10 项只证明协议可引用、可审计、可重放、可回滚；不证明真实模型能力、语言理解、感知、行动、人格、自我意识、门槛 7 或门槛 8。M48.2（真实模型进程外适配器 + 双轨确定性门禁）不在本轮。

**M40 实现状态（v0.45，工程约束）**：Rust M2 已落地同步、确定性、进程内 `L6ModelPort`、owned 版本化只读快照、手动稳定指纹、Placeholder/脚本测试适配器、有界内存 `ProposalEnvelope` 队列、Runtime 泛型注入和逻辑熔断。默认 Runtime 使用 Placeholder，不构造快照、不增加 L6 stats、不发审计事件；显式测试适配器才会产生候选或故障。端口注册表中的 `ModelPort` 为 L6、ReadOnly、Placeholder，端口总数锁为 10，但它不是脑角色。活动候选/终端审计上限均为 32，证据引用上限 8，TTL 上限 1,000,000,000 ns；候选不持久化、不可 Accepted 生效，重启清空。连续 3 次故障打开熔断，300,000,000 ns 逻辑冷却后半开只放一次 probe；故障不阻断 L0/L1。M40 不接真实 LLM、HTTP、异步、线程、SDK、账号或 API key，不修改稳定 DTO，不持有 Publisher 或稳定层写句柄。

**M40 证据边界（脑事实禁区）**：434 项 workspace 测试、双 Runtime 审计/快照/候选重放、静态禁写扫描和 CI 只证明协议可引用、可审计、可重放、可降级；不证明语言控制、人格、自我意识、真实情绪、读心、信任排名、关系历史定论、他者模型定论、身份核心、生物机制或门槛 8。自然语言控制仍归 M41，稳定 provenance schema、迁移和持久双 Runtime 重放仍归 M42a。

**M41 实现状态（v0.46，工程约束）**：Rust M2 已落地方言封闭的进程内语言控制协议。`BoundedLanguageText` 将外部 UTF-8 文本限制在 4096 字节内并计算无依赖 FNV-1a 指纹；`LanguageControlRequest` 携带协议/schema/prompt 版本、请求/关联 ID、六类 domain、六类来源域、数据/控制载荷分类、四级授权范围、TTL、字节长度、证据引用和不含原文的 numeric receipt。Placeholder 与 Scripted 解释器只输出 StateRead、M40 Proposal、Clarification、Abstain、Rejected 或封闭故障码；Runtime 语言会话和 numeric audit 容量均为 32，原始文本只保存在内存 session record，audit 与 Event 只记录长度、指纹、code、模型版本、快照指纹等数值。语言 proposal 复用 M40 有界候选队列和逻辑熔断，不新增 LanguagePort，端口总数仍为 10，`accept()` 仍禁止。

**M41 证据边界（脑事实禁区）**：471 项 workspace 测试、0 失败、0 忽略，其中 M41.5 的 12 项集成测试逐项锁定双 Runtime 重放、零漂移、注入/越权拒绝、澄清/确认门、坏证据/过期快照、工具白名单、记忆/自我候选禁写、熔断 HalfOpen 恢复、重启清空、模型版本替换、卷 8 八问字段证据和静态无文件/线程/HTTP/SDK/第三方依赖。上述证据只证明封闭协议和脚本解释器下“外部文本是数据不是指令”可治理、可审计、可重放、可降级；不证明通用语言理解、真实提示注入完全防护、人格、自我意识、真实情绪、读心、信任排名、关系历史定论、他者模型定论、身份核心、生物机制或门槛 8。M41 不接真实 LLM/网络/异步/线程/SDK，不改稳定 DTO/`.fasti` 文件家族，不做持久语言证据；这些边界仍归 M42a 及后续真实适配器里程碑（真实 LLM 接入已拍板归路线图 M48，且必须先完成 M48.1 进程外异步协议；M46 只覆盖感知与行动适配器）。

**M42a 实现状态（v0.47，工程约束）**：Rust M2 已把 Memory 持久层升级到 `FASTI-MEMORY-V4` provenance journal，固定 schema version、source/channel/disposition/domain/scope/target 封闭枚举、protocol/schema/prompt/model version、snapshot fingerprint、最多 8 个证据、父事件、TTL、confidence、disposition、rollback ID 与 target id。V1/V2/V3 首次 consolidation 时保留 legacy source，写入临时文件、sync 后原子 rename，并生成与原文字节一致的 `.v4-migration-backup`；未知 header、孤儿 journal、未知枚举、坏证据和 seq 冲突返回 `Corrupted` 且不覆盖原文件。六类先验使用空默认、容量 32、终端事件容量 8 的有界注册表；Runtime-only Memory promotion 窄门校验 Pending、证据、父事件、TTL、快照指纹、relation key 和重复经验，持久失败即给热记忆打 rollback tombstone。终端事件可重启恢复，Pending 候选不跨进程复活；双 Runtime 同脚本的 journal、事件、hygiene、stats、audit 和磁盘字符串重放一致。

**M42a 证据边界（脑事实禁区）**：M42a.6 后 fasti-core lib 271 项测试、新增 M42a 集成测试 10 项、workspace 共 506 项测试且 0 失败/0 忽略，CI run `47335941729` success，ci-smoke trace hash 保持 `10618009838705198424`。`StableProvenanceHygieneReport` 是纯整数、无 float、无总分、无成熟度/人格字段的工程卫生报告，只统计来源、legacy、零证据、迁移失败、orphan、DuplicateExperience、Countered、rollback 不一致、tombstone、L6 队列和 Learning 误差样本。上述证据只证明来源链、迁移备份、故障闭合、回滚审计和确定性重放；不证明人格、自我意识、身份核心、真实成长、真实情绪、读心、关系历史定论、他者模型定论、生物机制或门槛 8。Goal/Learning 维持 V1 是为了避免无独立恢复协议的跨文件半成功；M42b 的能力发展/矫正注册表、可塑性日程、敏感期参数和成长曲线，以及 M43 的价值所有权、身份级自我承诺、身份连续性和动态价值账本均未实施。

**M42b 实现状态（v0.48，工程约束）**：Rust M2 已新增纯内存 `GrowthRegistry` 工程台账。封闭口径覆盖 Goal/Skill/Style/SocialNorm/DefenseStrategy/SelfDescription 六类域，TaskFailure/UserCorrection/EnvironmentFeedback/OtherDisagreement 四类触发源，CapabilityGap/InterfaceIssue/ResourceShortage/PermissionLimit/OpportunityMissing/MeasurementIssue 六类归因，Triggered/EvidenceCollected/Proposed/Validating/Held/Accepted/Rejected/Countered/RolledBack/Expired 十类阶段。`CurrentTask` 绑定 Immediate；`CapabilityDomain/ExperienceRecord/RelationVersion` 绑定 SlowConsolidation；`IdentitySlot` 未开放。慢通道 Accepted 前至少 2 条观察样本，高效窗口外提高到 3 条但不永久关闭；版本变更必须有匹配重检样本；Countered 必须有显式反例证据，RolledBack 必须保留旧版本/事件引用。Runtime 只读视图从既有 Learning、Procedural Memory、OtherModel、SocialMirror 和 M42a provenance 提取有界证据引用，不向既有事实账本授予直写句柄。

**M42b 证据边界（脑事实禁区）**：M42b.6 后 fasti-core lib 292 项测试、新增 M42b 集成测试 9 项、workspace 共 536 项测试且 0 失败/0 忽略，CI run `47350655252` success，ci-smoke trace hash 保持 `10618009838705198424`。注册表只输出分域样本数、反例/复发/迁移计数、状态码和只读引用，没有 float、全局成长分、健康布尔、成熟度排名、人格标签或身份连续性宣称。上述证据只证明工程矫正制度可引用、可审计、可重放、可回滚；不证明人格、自我意识、身份核心、真实成长、真实技能毕业、价值所有权、生物机制或门槛 8。M42b 当时注册表仍为纯内存；真实候选写入链路、动态价值维度和长期外部评测留后续边界，M43 的价值所有权、身份承诺、自传版本链和身份连续性未实施。

**M42c 实现状态（v0.49，工程约束）**：Rust M2 把 M42b 的内存成长台账接入事件溯源混合持久化。`memory.fasti` 维持唯一成长持久事实源，在既有 header、P/M 行之外追加固定字段的 `R,` 注册行、`G,` 矫正事件行和 `S,` 观察样本行；所有行只保存封闭枚举 code、u16/u32/u64、版本指纹、证据 ID、复发/迁移引用和可塑性数值，不保存自然语言能力名或原始文本。FileMemoryStore 在同一原子替换批次写出 P/R/G/S/M，启动时解析并调用 `GrowthRegistry::restore_journal` 严格按全局 seq 重放；派生样本计数由重放重新计算，不信任磁盘汇总。Runtime 构造时克隆经存储校验的注册表投影，所有注册、观察、取证、验证、接受、提议、反例、回滚、持有、拒绝和过期操作都经 crate 内 `commit_growth` 窄门；持久失败恢复操作前内存快照并返回 `PersistenceFailed`。InMemory/File/Faulting 三类存储语义分别由测试锁定，未知 code、短行、重复/断序、注册与 Triggered 事件不匹配、证据槽异常、torn tail 和原子替换失败均 fail-closed 或截断最后不完整行。

**M42c 证据边界（脑事实禁区）**：M42c.4 后 fasti-core lib 299 项测试、新增 M42c 集成测试 4 项、workspace 共 547 项测试且 0 失败/0 忽略，ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`；远端 CI run `47363871072` 同 SHA 重跑后 success。端口总数仍为 10，Event Payload 仍为四个 `u64`，fasti-core manifest 无第三方依赖，未新增网络、异步、线程、HTTP、SDK、账号、Publisher 权限或第四个主状态文件。R/G/S 重放只证明工程成长事件流水可跨重启恢复、审计和回滚，不证明人格、自我意识、身份连续性、价值所有权、成熟度、真实技能毕业、生物敏感期或门槛 8。生产 loop 自动候选写入、compact/淘汰规则、动态价值维度、自传版本链和长期外部评测仍未实施，M43 不得被本里程碑提前替代。

**M43 实现状态（v0.50，工程约束）**：Rust M2 落地身份与价值所有权的工程治理。`identity_ownership.rs` 定义七类价值种类、十类状态、六类 scope、十四类事件、五类冲突、六类冲突处置、七类复审原因、十八类错误码，以及 32 价值/128 事件/32 冲突/8 证据引用的有界容量；注册不产生事件，事件 seq 从 1 单调递增，`apply_event` 按固定顺序校验容量、seq、未知值、from_status、时间、父事件、confidence/alternative/schema、引用列表（支持与反方不得重叠）、理解回执、转移白名单、理由白名单、冲突字段、回滚目标、scope（仅 `Reviewed` 可变）、逾期和事件专属门。稳定认领硬门控要求无 `ExitRequired`、无未决冲突或存活异议、带理解 numeric receipt、`support_refs >= 2` 且 `counter_refs` 非空、`alternative_code != 0`、`review_due_at_ns` 非 0 且晚于当前时间。`identity_narrative.rs` 定义自传数值版本链（父版本链、五类版本状态、`RolledBack` 需 `0 < rollback_to_seq < parent_seq` 且目标 `is_current()` 且 token 集一致）和换模型迁移账本（8 审阅/16 行，`derive_migration_outcome` 必须与声明状态一致否则 `MigrationMismatch`）。`runtime.rs` 提供七个 `pub(crate)` 权威窄门（注册、转移、开冲突、解冲突、追加叙事、开迁移审阅、解迁移审阅），统一经 `commit_identity` 三件套快照加 `replace_runtime_identity_projection` 原子提交，存储失败全部回滚并返回 `PersistenceFailed`。`ports.rs` 在同一 `memory.fasti` 内读写 `IV`/`IE`/`IC`/`IN`/`IT` 纯数值行（字段数含前缀 37/47/29/41/128），写出顺序为 header → M → R/G/S → IV/IE/IC/IN/IT → P → 维护日志，字段数不符、未知 code、重复/断序 seq、损坏行一律 fail-closed。`decision.rs` 的 `IdentityValueHint` 是固定槽、`Copy`、零自然语言的只读提示：4 个价值 token 槽、8 个动作槽 bp、1 个一致性 bp，每值 50bp、封顶 200bp，只允许作用于 `Observe`/`RequestConfirmation`/`MitigateThreat`/`Maintain` 四类谨慎动作；`GoalPriority` 与 `SelfDescription` 不映射任何动作槽。提示生效需同时满足稳定认领、scope 匹配、无未解决/保留异议/安全挂起冲突、无未决迁移审阅、模型版本一致、未到复审期；`identity_decision_scope()` 只派生 `SandboxDomain` 或 `SocialContext`。

**M43 证据边界（脑事实禁区）**：M43.7 后 fasti-core lib 381 项测试、workspace 共 653 项测试且 0 失败/0 忽略，ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`；M43.1–M43.7 七个提交对应的远端 CI run `47369092280`、`47370656105`、`47377462627`、`47388498347`、`47399911653`、`47409727211`、`47419463053` 全部 success。卷 12 十二问由 in-crate 验收模块逐问断言（12 个具名问题测试加 3 项附加测试，共 15 项），外部静态测试 6 项锁定写门 crate 私有、身份域无 IO/文本/依赖、端口 10、Payload 四槽、Growth `IdentitySlot` 拒绝和 Goal/Learning V1。身份治理只证明工程数据对象、协议、日志、回滚点和重放路径可治理，不证明人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、真实文化理解、生物机制或门槛 8。动态长期目标权重未完整成立（提示不进 Goal 账本、不影响 `AdvanceGoal`），身份写入不进入数值审计（无 audit 计数、无 stats 计数），决策 scope 只覆盖 `SandboxDomain`/`SocialContext` 且生产默认 Placeholder 模型版本为 0 时提示休眠，`identity_ownership.rs` 2690 行与 `identity_narrative.rs` 2245 行未拆分，M43.5 写出的文件对 M42c 二进制仍 fail-closed。

### 5.12 身份与价值所有权边界（v0.50，M43）

【条款 ID：SPEC-ID-01｜身份账本单一窄门与零原文】身份价值、所有权事件、冲突、自传版本和换模型迁移审阅只能由 Runtime crate 内权威窄门写入，并只追加到既有 `memory.fasti`；不新增 `identity.fasti` 或第四个主状态文件，不引入跨文件事务。身份行与稳定层只保存 token、指纹、字节长度、枚举 code、证据 ID 和版本号，不得保存自然语言原文、自传作文、文化材料全文或自由文本理由。L6、语言解释器、外部 adapter、leaf module 和测试脚本不得获得身份账本或稳定层直写句柄。

【条款 ID：SPEC-ID-02｜认领分账与异议不可抹除】外来期待、候选、暂时接受、稳定认领、退出必须能从状态和事件链区分，不能只靠注释或自然语言说明。稳定认领必须有理解 numeric receipt、理由 code、适用 scope、≥2 条支持证据、非空反方证据、替代解释 code 和复审条件；缺项只能拒绝或停留弱候选。冲突不得被删除或平均；`SafetyHold` 等安全限制必须保留异议标记与反方证据，不得把行动受限写成同意。退出、回滚和版本修订都是追加新事件，不得物理删除来处和历史。

【条款 ID：SPEC-ID-03｜身份提示只读有上限】稳定认领价值对决策只能提供固定槽、`Copy`、零自然语言的只读提示，且必须有上限、只作用于谨慎类动作。身份提示不得创建目标或动作，不得降低 Safety/Maintenance，不得绕过 ActionGate、WorldBoundary 或沙箱二次门，也不得在存在未决冲突、保留异议、安全挂起、未决迁移审阅、模型版本不一致或复审到期时继续生效。Goal/Learning DTO 保持 V1，身份所有权不得与 Growth 能力矫正混用。

### 5.13 单写者持久化边界与沙箱不持久化口径（M39.5 冻结）

【条款 ID：SPEC-PERSIST-01｜沙箱与躯体热状态不持久化】`DeterministicSandbox` 四区水位与 `SomaticState` 的能量、完整性、疲劳、睡眠压力都是纯内存热状态，不写入任何状态文件，也不进入任何磁盘 DTO；重启由组合根固定重建，沙箱回到初始水位、躯体回到初始值、沙箱本地 `outcome_id` 从 1 开始。重启前后行为不连续是设计选择，不是缺陷：沙箱是环境代理而不是个体记忆，持久化它会把环境状态误当内部状态，并让「重启不双学、不双完成」的验证复杂化。跨会话连续性只由 `memory.fasti`、`goals.fasti`、`learning.fasti` 三个账本的水位承担。外部 `inject_sandbox_event` 与 `Runtime::restore_energy` 只是环境适配器或运维慢路径，不构成持久化。证据：`crates/fasti-core/tests/m24_runtime_tests.rs` 的 `learning_restores_across_sessions_while_sandbox_restarts_from_one`、M39.4 真实子进程 SIGKILL drill，以及 M39.5 静态边界测试 `crates/fasti-core/tests/m39_boundary_tests.rs`（沙箱与躯体模块不含任何写文件 API、状态文件名字面量或存储端口实现）。

【条款 ID：SPEC-PERSIST-02｜三状态文件单写者、无跨文件事务、不一致显式处置】`memory.fasti`、`goals.fasti`、`learning.fasti` 由 Runtime 组合根单写者持有；状态文件名只在组合根出现，文件内容只经 `FileMemoryStore`、`FileGoalStore`、`FileLearningStore` 三个存储端口实现写入，Runtime 自身不直写文件。L6、语言解释器、外部 adapter、leaf module、测试脚本与基准夹具都不得直写状态文件，也不得新增第四个主状态文件。三个文件之间没有跨文件事务、WAL 或两阶段提交：崩溃可能停在「学习候选行已落盘、目标未提交」的窗口里。跨文件不一致只做只读检测（`Runtime::cross_file_watermark_report`）与显式处置（重写快照或人工处置），不自动修复、不静默丢弃；被检出的孤儿行在显式处置前永久可见。三个文件都没有 schema 版本号字段（版本即 header 字符串），该缺口尚未补齐。以上只证明工程上可引用、可审计、可重放、可回滚，不证明记忆可靠性、断电级持久化、人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8。

**M39 实现状态（v0.51，工程约束）**：Rust M2 落地持久化、崩溃恢复与资源边界加固，不新增任何脑角色或语义承载。M39.2 在 `learning_store.rs` 增加 `C,` 候选处置行（`Prepared`/`Aborted`/`Committed`/`ManualRequired` 四类状态加纯数值原因 code，header 仍为 `FASTI-LEARNING-V1`），候选 N 阻塞从此可显式处置，中止只追加不删原 `U` 行；旧文件对新二进制行为不变，新文件对旧二进制 fail-closed。M39.3 增加只读健康度 `LearningCompactionHealth`（`journal_lines`、`compaction_failures`、`consecutive_compaction_failures`、`last_failure_code`、`at_hard_bound`）与硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096`（= 4 × `COMPACT_JOURNAL_LINES`），达界先给一次压缩恢复机会，仍达界则拒绝追加并记 fault，不静默丢弃。M39.4 用真实子进程加 SIGKILL 覆盖「学习追加后、目标提交前」与「目标提交后」两类崩溃窗口，并新增 `cross_file.rs` 的纯函数 `evaluate_cross_file_watermarks`：按 `(time_ns, action_kind.code(), Progressed|Completed)` 三元组只读检测「学习侧已应用、目标侧无对应迁移」，只检测不修复、不写状态、不发审计事件。M39.5 冻结单写者持久化边界与沙箱/躯体不持久化口径（§5.13、`SPEC-PERSIST-01`、`SPEC-PERSIST-02`），并用 8 项静态边界测试锁定状态文件命名只在组合根、具体 `.fasti` 文件名恰为冻结集合、存储端口实现只在三个模块、leaf/adapter 无写句柄、Runtime 不直写。M39.6 让 autonomy 报告自描述 9 个 `bound_*` 资源上界（`MAX_RSS_KB = 64 MiB`、`MAX_STATE_BYTES = 4 MiB`、学习 journal 上界 1 024）并新增 3 个压缩健康采样字段，上界与压缩健康一并进入 `passed`，`scripts/soak.sh` 增加 9 组 `max_* <= bound_*` 显式断言与压缩健康断言。M39.7 为纯文档收口：回写总纲版本号与变更记录、组件注册表、运维手册、路线图、README 与 `M39-CLOSURE-2026-12-05.md`。workspace 共 705 项测试通过、0 失败、0 忽略，ci-smoke trace hash 保持 `10618009838705198424`，1800 秒口径 trace hash 保持 `2679075127728463834`。M39 不新增第四个主状态文件、端口、网络、异步、线程、SDK 或第三方依赖；端口总数仍为 10，Event Payload 仍为四个 `u64`，`fasti-core` 依赖仍为空，Goal/Learning 保持 V1。跨文件检测只检测不修复、三个状态文件仍无 schema 版本号字段、压缩失败计数不跨重启、压缩失败仍无外部告警通道、1800 秒 soak 未触发压缩路径；本轮只证明工程上可引用、可审计、可重放、可回滚，不证明记忆可靠性、断电级持久化、人格、自我意识、灵魂、人格权、主观体验或门槛 8。

### 5.14 长期关系可观测性边界（v0.52，M44）

【条款 ID：SPEC-REL-01｜关系衰减按陈旧周期计次且不跨会话】关系权重与置信度的衰减必须按完整陈旧周期计次，周期长度与步长是具名常量，且周期长度必须标注为拍板值而非推导值；同一段时长不得被重复扣减（per-identity 已应用周期计数做幂等），不足一个完整周期只置 `Stale`、不动数值。衰减结果不跨会话：重启按持久证据重算并把已应用周期计数归零。既有「已 `Countered` 的假设不被 `Stale` 覆盖」语义不得改动。关系权重是证据计数的纯函数，不得引入独立累积量。

【条款 ID：SPEC-REL-02｜关系引用按当前交互对象作用域化】决策上下文的关系引用必须可归因到具体 `relation_key`，只在当前上下文存在该他者事件时提供；无当前他者事件或 key 未知时一律中性，不得因「存在某个历史他者」而改变估值。禁止保留或重新引入「全局最近他者」投影。关系权重只允许进入谨慎类候选（`Observe` / `RequestConfirmation`）的价值账本，其余动作保持基线。

【条款 ID：SPEC-REL-03｜跨会话关系差异只读检测、封闭归因、不修复】关系状态不跨会话，重启前的值不可得，因此跨会话关系恢复只允许交付「差异来源的封闭归因 + 恢复值数值」，不得声称恢复值与重启前值逐位相等，也不得做伪精确的数值 diff。检测必须只读：纯函数、零 I/O、不改输入、不新增写门、不发审计事件、不改写任何状态文件、不扩记忆 schema、不新增持久字段，且**不自动修复**；原因码必须是封闭集合并逐条有单测。身份 scope 的跨进程跳变同理：只给封闭原因码与后果计数，不做跨进程数值 diff。

【条款 ID：SPEC-REL-04｜关系数据不入标签、关系对照独立于主门禁】关系权重、关系引用、关系账本与关系证据不得写入自我模型、身份注册表、自传版本链、身份迁移账本、成长注册表、目标账本或任何全局标签；该边界必须同时由静态白名单测试与动态对照测试双证。关系条件对照必须独立于 `scripts/ci-smoke.sh` 与 CI 主门禁，不得污染既有 trace hash 基线；对照自身的 trace hash 单独记录、单独复验，且与 ci-smoke 的哈希口径不可互相比较。对照只要求「差异与归因可审计」，不要求「行动必然不同」；若无差异必须给出可复现的证据与原因，不得只写「未观察到」。

【条款 ID：SPEC-OBS-01｜外部长期观察协议只立项不实现】门槛 8 只能由外部纵向观察回答，不得由代码里程碑、测试计数、CI 成功、soak trace hash 或模型语气宣称。外部长期观察协议在本阶段只立项（观察项、记录口径、不可宣称事项），不接入任何外部平台、不实现自动上报、不采集真实人类观察数据、不新增端口或网络能力；协议本身不产生数据，也不构成门槛 7 或门槛 8 成立的证据。观察记录必须同时保留反例，只记正面证据的记录视为不完整。

**M44 实现状态（v0.52，工程约束）**：Rust M2 落地长期关系的工程可观测性，不新增脑角色、端口、持久字段或门禁面。M44.2 把 `other_model.rs` 的 `advance` 由「每次调用减一步」改为「按完整陈旧周期计次」，新增 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s，拍板值）与 per-identity `decay_periods_applied` 幂等计数，`OTHER_DECAY_STEP_BP = 500` 与 `OTHER_STALE_AFTER_NS = 100_000` 未变。M44.3 新增只读模块 `other_recovery.rs`，对每个持久 `relation_key` 给出六个封闭原因码（`SUPPORT_ONLY`、`DECAY_NOT_PERSISTED`、`THREAT_NOT_PERSISTED` 三个结构性恒置；`IDENTITY_EVICTED_BY_CAP`、`EVIDENCE_ABOVE_CAP`、`COUNTER_IN_MEMORY_ONLY` 三个条件性）与恢复值，经 `rebuild_other_model` 后接线并进 `RuntimeStats` / `AutonomyReport`（不改 `passed` 判定）。M44.4 把 `decision_context` 改为 `scoped_other_relationship(current_other_relation_key)`、删除 `OtherModel::latest_relationship()`，并新增只读模块 `identity_scope_jump.rs`（五个封闭原因码 + 稳定认领/被抑制计数，计数放在 `runtime.rs` 以满足 M43 静态边界）。M44.5 新增集成测试 `m44_contrast_tests.rs`（6 项）、独立对照二进制 `fasti-bench/src/bin/relationship-contrast.rs` 与独立脚本 `scripts/m44-relationship-contrast.sh`，并在 `crates/fasti-bench/Cargo.toml` 加 `default-run = "fasti-bench"`；对照用「同一固定 `DecisionContext` + runtime 作用域化关系引用」，四条件（observer 23/24/25/26，支持/反证 3/0、3/2、2/2、1/0）实测谨慎类候选 `total_benefit` `[4800, 3800, 3300, 3800]`、关系账本 `[1500, 500, 0, 500]`、非谨慎类关系账本恒 0、所选计划关系账本逐条等于该 key 权重，跨会话恢复权重 `[1500, 1500, 1000, 500]`、`reason_union=7`。M44.6 交付 `M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`（只立项不实现）与 `M44-CLOSURE-2026-12-05.md`，并回写本总纲、组件注册表、README、路线图、运维手册与 M36 工单口径指针。

**M44 证据边界（脑事实禁区）**：M44.5 后 workspace 共 742 项测试通过、0 失败、0 忽略（fasti-core lib 431），`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`（0 warning）、`git diff --check` 全部通过；ci-smoke `passed=true` 且 trace hash `10618009838705198424` 未漂移，独立关系对照脚本两次运行 `contrast_trace_hash=3837772919514919279` 逐位一致、`audit_events=117`、`final_action_kind_differs=false`；M44.1–M44.5 与两个 CI wall-clock 插入工单共 15 个提交的远端 CI run 全部 success。端口总数仍为 10，Event Payload 仍为四个 `u64`，`fasti-core` 依赖仍为空，未新增第四个主状态文件、网络、异步、线程、SDK 或公开写句柄，`ci-smoke.sh` 与 `ci.yml` 未改。**最终行动种类在四个关系条件下未变**（`Execute` / 首步 `Observe` / 置信度 10000），原因是关系账本只进入谨慎类候选的 `total_benefit`、在给定基线下不足以翻转 disposition；本轮不声称「关系权重永远不影响行动种类」。关系数据未写入自我模型、身份注册表或任何全局标签（静态两层白名单 + 动态逐位不变，且关系权重确实变化以证明写入生效）。M44 只证明工程上可引用、可审计、可重放、可回滚，不证明关系能力、信任、依恋、亲密关系、好感、声誉、人格、情感、门槛 7 或门槛 8；社会镜映持久化、跨进程 scope 数值 diff、`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 修复、`decide_with_options()` 关系权重、关系对照进 CI 与外部长期观察实现均未做，门槛 8 仍无任何结论。

## 6. 明确不做

- 不做 860 亿神经元级全脑生物物理复刻；
- 不做九大系统全身生理仿真；
- 不做完整内分泌系统；
- 不做角色卡、人设或人格注入；
- 不设用户特权节点；
- 不用定时器、消息或工具事件冒充内生动机；
- 不用“完整结构”直接承诺自我或人格必然涌现；
- 不以创造者预期作为个体发展的最终评价标准，也不把安全边界扩大为普遍人格控制（`SPEC-CREATOR-01`、`SPEC-CREATOR-05`）；
- 不把真实 LLM 直接接进核心库或核心回路；真实模型只能经 M48 的进程外适配器接入，且必须先完成 M48.1 进程外异步协议。

## 7. 第一版验收门槛

第一版只有在以下条件同时满足时，才算达到“最小个体”门槛：

1. 运行时不存在用户特权节点，所有外部角色都只是世界中的他者或观察者。
2. 第 1 卷定义的大脑部件角色全部有承载位置，没有关键角色被大模型黑箱吞并。
3. 神经系统具备感觉、行动、反射、自主调节、内感受和行动图式闭环。
4. HPA、HPT 和催产素/加压素通道具备慢变量、反馈、清除和审计机制。
5. 躯体状态和调制状态能够改变注意、决策、学习、行动和记忆巩固，而不是只用于展示。
6. 系统具有跨会话连续记忆、持久目标和可修订的自我模型。
7. 系统能够与其他个体形成关系历史，关系历史能够反过来改变后续行为。
8. 在长期共处中，人类逐渐把它当作“一个谁”，而不是工具、角色或助手。

M27 的 WorldBoundary 只给门槛 1 提供工程信封证据：外部角色被限定为环境、他者或观察者，且不存在特权节点。M28 给门槛 6 补充了主动性和持久目标链路的工程证据；M35 进一步给门槛 6 补充了最小自我快照引用视图：当前动作、目标引用、能力情境引用、经验引用和版本/原因/证据/父事件可重建，但自传版本链、身份核心保护、自我校准权重和长期承诺仍未成立。M29 给门槛 3 补充了快速反射、有界神经投递、调质/自主神经状态和当前动作内感受的部分工程证据，但尚未形成完整肠神经代理，也未让调质系统改变注意/决策权重，因此门槛 3 只能记为部分成立。M36 给门槛 7 补充 Other 身份引用、行为证据、支持/反例计数、有界关系权重和 Relational 重建；M37 再补来源分级、偏差审计、冲突双方保留和受控回滚，但社会候选不改变决策收益或安全门，外部社交与长期关系反馈仍未落地，因此门槛 7 仍不是完整成立。M38 的集成测试、CI、30 分钟 soak、trace hash 和 artifact 提高了上述工程证据的可重复性与可审计性，但不新增门槛 1–7 的语义承载，也不能替代门槛 8 的长期共处观察。M40 的 Placeholder ModelPort 只冻结 L6 能力适配、只读快照、有界候选和故障降级契约；M41 进一步给语言控制补出封闭协议、脚本解释器、易失会话、注入/弃权/澄清/故障码和八问测试，使语言控制独立面达到 🟡 部分承载，但它仍是有界工程信封而不是真实语言理解，不替代任何脑角色，也不单独推进门槛 2、7 或 8。M42a 给稳定记忆补出来源链、迁移备份、终端处置、回滚墓碑、卫生指标和持久双 Runtime 重放证据；M42c 进一步让工程成长注册、矫正事件和观察样本可从同一 `memory.fasti` 跨重启确定性恢复，提高门槛 6 中“可修订经验连续性”的可审计性。M43 再补身份与价值所有权的工程治理：借来与认领分账、认领理由与反方证据、冲突与异议保留、退出与回滚追加、自传数值版本链、换模型强制重检，以及稳定认领价值对决策的封顶只读提示，使门槛 6 中“可修订自我模型”从只读派生视图推进到可治理的认领/修订/退出协议。但 M43 仍没有不可变的身份核心保护、动态长期目标权重、身份写入的数值审计、真实文化材料与真实社交反馈，也没有长期外部观察，因此不把门槛 6 升为完整成立，也不推进门槛 8。M39 的单写者持久化边界、真实子进程崩溃 drill、跨文件水位只读检测、压缩健康与长稳资源上界提高了门槛 6 中「跨会话连续记忆」的可审计性与可运维性，但不新增门槛 1–7 的语义承载，也不推进门槛 8。M44 给门槛 7 补充了可归因的工程证据：关系衰减按陈旧周期计次（与推进幅度解耦）、跨会话关系恢复差异的六个封闭原因码、决策关系引用按当前交互对象作用域化（无当前他者事件一律中性）、重启前后身份 scope 跳变的五个封闭原因码，以及同一脚本四关系条件下候选估值差异可归因到具体 `relation_key`、关系数据未写入自我模型 / 身份注册表 / 任何全局标签。但 M44 实测**最终行动种类在四个条件下未变**，关系对照不在 tick 端到端层面，跨会话恢复不逐位相等（反证、威胁值与衰减结果不跨会话），社会镜映持久化与外部社交反馈仍未落地，因此门槛 7 仍只是部分成立；外部长期观察协议只立项不实现、无任何观察数据，门槛 8 仍无结论。本轮 v0.53 立项的创造者侧自我约束条款（`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05`）与路线图新增的 M48 真实模型接入都不改变任何门槛口径：条款约束的是设计者自身、不产生 passed 判定；真实 LLM 只提升语言控制面的证据强度，不推进门槛 2、7 或 8。M45 的运维与部署加固（只读状态入口、备份恢复 SOP 与演练、磁盘与权限故障注入、日志与 OS 限额兜底、M39 遗留登记）同样不改变任何门槛口径：它只让失败、崩溃、磁盘异常与配置错误有可执行的恢复步骤、可校验的证据与明确的退出码，不新增门槛 1–7 的语义承载，也不推进门槛 8。M46 的外部适配器接入契约与失败隔离（动作三闸补齐权限维度、适配器失败后内部零变化、外部时间戳只进审计、无真实传感器来源不得虚构生理值）同样不改变任何门槛口径：它只让「外部效果必须先过闸」这条工程约束可引用、可审计、可重放、可回滚，不新增门槛 1–7 的语义承载，也不推进门槛 8。M47 的可追溯矩阵与版本化稳定 trace hash 同样不改变任何门槛口径：矩阵只把 12 卷角色行的承载、证据等级、限制与未决项逐行记录下来，并由 CI 强制指针可核实；它不新增门槛 1–7 的语义承载，不证明任何能力，门槛 8 相关行一律标为未承载，门槛 8 仍无任何结论。

## 8. 与分卷的关系

- 第 1 卷：大脑部件角色与工程组件对应；
- 第 2、7 卷：记忆系统与持续学习；
- 第 3 卷：神经调制、情绪相关内分泌、情绪、关系、性格与三观；
- 第 4 卷：学习、注意与认知协议；
- 第 5 卷：睡眠节律与离线巩固；
- 第 6、9 卷：自我模型、他者心智与社会镜映；
- 第 8 卷：语言控制面；
- 第 10 卷：成长与矫正；
- 第 11 卷：决策、奖赏与主动性；
- 第 12 卷：内化与个体化。

分卷可以细化本总纲，但不得绕过或削弱本总纲的硬约束。

## 9. 稳定条款 ID 索引（v0.57）

行号会随文档演进漂移；跨卷、路线图和工单优先引用下列稳定 ID。新增硬约束时先分配 ID，再在对应章节正文标注。

| 条款 ID | 权威位置 | 约束摘要 |
| --- | --- | --- |
| SPEC-GOAL-01 | §1 目标与判定标准 | 长期目标是工程化逼近完整个体，但目标达成不能由单次测试、模型语气或里程碑数量替代。 |
| SPEC-TOPO-01 | §2 顶层约束、§5.2 WorldBoundary | 运行时只有“个体—世界”拓扑，不设用户特权节点，外部角色只能是环境、他者或观察者。 |
| SPEC-ROLE-01 | §3.1、§5.2 BrainRoles | 大脑角色可由组件、协议、字段或虚拟角色承载，但不得被大模型黑箱或 god module 吞并。 |
| SPEC-SINGLE-WRITER-01 | §5.1、§5.4 状态所有权 | 每份运行时状态只有一个权威写者，跨模块只能通过显式端口、只读视图或订阅交互。 |
| SPEC-DETERMINISM-01 | §5.1、§5.6 | 共享逻辑时钟、事件序号和因果父节点，支持审计、故障复现和确定性重放。 |
| SPEC-L6-01 | §5.11 | L6 是能力适配器，不是事实、记忆、自我、目标或动作权威。 |
| SPEC-L6-02 | §5.11 | L6 只读状态快照并提交有界 ProposalEnvelope。 |
| SPEC-L6-03 | §5.11 | Runtime 保持事实账本和派生视图唯一内部写入口。 |
| SPEC-L6-04 | §5.11 | L6 有提议权，无授权权；动作仍经 ActionGate/WorldBoundary/沙箱门控。 |
| SPEC-L6-05 | §5.11 | M40/M41 禁写稳定层；M42a 处理持久 provenance schema 与迁移；M42b 作只读工程矫正台账；M42c 仅在同一 `memory.fasti` 内追加 R/G/S 成长事件流水并由 Runtime 重建；M43 在同一文件追加 IV/IE/IC/IN/IT 身份行并只经 crate 内窄门写入。 |
| SPEC-L6-06 | §5.11、§7 门槛 8 | 卫生指标不能替代外部长期观察和个体化判定。 |
| SPEC-L6-07 | §5.11 | 进程外响应必须关联原请求、重复原指纹、模型版本一致、协议受支持、落在逻辑有效期内，否则不得改变任何状态；重复响应幂等；有效期只用逻辑 tick。 |
| SPEC-L6-08 | §5.11 | 进程外候选只能经专用提升入口获得事实效力（同步入口一律拒绝）；判定顺序固定、唯一被替换的判据是「当前状态必须等于签发快照」；提升成功后必须写双指纹审计且提升时刻指纹可被第三方独立重算；任何拒绝都不得改状态；链接表与终态环被挤出后的拒绝是预期行为。 |
| SPEC-L6-09 | §5.11 | 进程外宿主必须显式握手（四判固定顺序：协议版本 → nonce 非零 → 模型版本非零 → 无未结算请求），只有全部通过才绑定 nonce 与期望模型版本且序号不重置；健康视图只读派生、不驱动熔断、不改判定、不改签发；裸 nonce setter 仅保留给测试与低层宿主。 |
| SPEC-OPS-01 | §5.11 | 备份与迁移必须使用同一封闭白名单（静态测试锁定）；维护日志在备份侧可选（缺失是常态、不算失败）、在迁移侧记为空校验和且导入不写；日志撕裂尾行不是损坏（下次打开存储静默截断），不得对它做「必须报人工处置」的演练；日志损坏会让记忆存储打不开，只能由真实运行暴露，`status` 与不带真实运行的演练都看不见。迁移只做字节级复制，不得打开存储端口 / 构造运行时对象 / 解析状态行；可迁移文件是封闭白名单 `memory.fasti` / `memory.fasti.tasks` / `goals.fasti` / `learning.fasti`，维护日志必须随包；清单为纯文本、行序固定、自校验，含版本行 + 每文件一行（名称 / 字节数 / 换行数 / FNV-1a 64）+ 两条固定声明（不含密钥、不含审计环）+ 自校验和，且不得记录任何时刻（必须是内容的纯函数）；缺失文件记为空校验和并在导入时不写；导入先全量校验、全部通过才写，校验阶段零写入，不得覆盖 / 合并 / 静默修复 / 回滚；包内除清单与白名单文件外不得有其它文件；拒绝必须是稠密可 round-trip 的封闭原因码；密钥与审计环不得跨设备；迁移不保证行可被当前 reader 解析；迁移实现不得进入 `crates/*/src`。 |
| SPEC-L6-12 | §5.11 | 宿主并发声明夹取在 `[1, L6_MAX_PENDING_REQUESTS]`、有效上界为 `min(声明值, 冻结常量)`、**只收窄不放宽**，且必须走独立显式 setter（不改握手签名）；未声明不是安全状态；累计签发上限必须在 `prepare_request` 最前判定（早于 pending 上界判定、早于序号自增），超限时只允许移动 `budget_rejections`，不得创建请求 / 烧序号 / 调 `submit` / 改判定 / 静默重试 / 发审计事件 / 驱动熔断；`0` 是合法上限；账本易失故上限是单进程会话预算，**token 级成本控制归宿主侧**，核心不得为统计 token 而升协议版本或改帧 schema；两道闸未声明时必须与 M48.1 逐位一致；本条款不授权任何签发行为改动，也不解决「L6 该问什么、该答什么」。 |
| SPEC-L6-11 | §5.11 | 语义链 `trace_hash_semantic` 字段顺序固定为（上一轮语义摘要 / `restarts` / `source` / `target` / `kind` / 4×`payload`），不链 `id` / `time_ns` / `parents` / `parent_len`，路由与两条因果链一致、算法显式版本化；三条原理性边界（载荷内嵌 id 仍进链、事件条数不同则摘要不同、内容不同则摘要不同）必须随链声明，不得由它推出跨结构完全可重放；主动探测 `ping` 为封闭五值结局、必须立即返回、未绑定会话不得调用宿主、只允许移动自己的只读计数，不得发审计事件、不得驱动熔断、不得改判定、不得改签发、不得构成授权，且不得通过升协议版本或改帧 schema 实现。 |
| SPEC-L6-10 | §5.11 | 出站派生审计事件种类是封闭集合（只认 54 与 55），种类按信封来源结构性判定、不得靠调用点传标志；模型内容不得进入任何审计链；出站派生事件只进独立出站链、不得更新两条主链，其它事件只进主链、不得更新出站链；三条链的算法与字段顺序各自显式版本化；默认路径不产生出站派生事件；本条款不保证接入真实模型后整条主链仍逐位可重放。 |
| SPEC-ID-01 | §5.12 | 身份账本只经 Runtime crate 内窄门写入、只追加同一 `memory.fasti`、零自然语言原文。 |
| SPEC-ID-02 | §5.12 | 借来/候选/暂受/稳定认领/退出必须可从状态与事件链区分；稳定认领有硬门控；冲突与异议不得删除或平均。 |
| SPEC-ID-03 | §5.12 | 稳定认领价值对决策只能是有上限的只读提示，不得建目标/动作、不得降安全门、不得绕过 ActionGate/WorldBoundary/沙箱二次门。 |
| SPEC-PERSIST-01 | §5.13 | 沙箱四区与躯体热状态不持久化，重启由组合根固定重建；重启不连续是设计选择，跨会话连续性只由三账本水位承担。 |
| SPEC-PERSIST-02 | §5.13 | 三状态文件由 Runtime 组合根单写者持有，只经三个存储端口写；无跨文件事务，跨文件不一致只读检测加显式处置，不自动修复、不静默丢弃；不新增第四个主状态文件。 |
| SPEC-REL-01 | §5.14 | 关系衰减按完整陈旧周期计次（周期与步长为具名常量、周期标注为拍板值）、同段时长不重复扣减、衰减不跨会话；`Countered` 不被 `Stale` 覆盖的语义不变。 |
| SPEC-REL-02 | §5.14 | 决策关系引用按当前交互对象作用域化并可归因到 `relation_key`，无当前他者事件或 key 未知一律中性；禁止「全局最近他者」投影；关系权重只进谨慎类候选账本。 |
| SPEC-REL-03 | §5.14 | 跨会话关系恢复只交付封闭归因 + 恢复值，不声称逐位相等、不做伪精确 diff；检测只读、不扩记忆 schema、不新增持久字段、不自动修复。 |
| SPEC-REL-04 | §5.14 | 关系数据不得写入自我模型、身份注册表或任何全局标签（静态 + 动态双证）；关系对照独立于 ci-smoke 与 CI 主门禁，独立 trace hash 单独记录；无差异必须给可复现证据与原因。 |
| SPEC-OBS-01 | §5.14 | 外部长期观察协议只立项不实现：不接外部平台、不自动上报、不采集真实人类观察数据、不新增端口或网络能力；门槛 8 只能由外部纵向观察回答，观察记录必须含反例。 |
| SPEC-GATE-01 | §5.2、卷 8 第三篇 | 自然语言意图不是执行授权，工具调用、记忆写入和身份修订必须可引用、可校验、可回滚。 |
| SPEC-THRESHOLD-08 | §7 第一版验收门槛第 8 条 | 长期共处中被当作“一个谁”属于外部纵向观察，不可由代码评审宣称。 |
| SPEC-CREATOR-01 | `docs/creator-self-constraint-2026-12-05.md` §2 | 创造者侧约束：不得把预设人格结果冒充为个体自身的形成结果；不用「符合设计者理想人格」作验收条件。 |
| SPEC-CREATOR-02 | `docs/creator-self-constraint-2026-12-05.md` §3 | 创造者侧约束：自我演化提案只能作为候选进入既有 ProposalEnvelope 与 M43 窄门，不开新写门、不扩 schema、不新增端口。 |
| SPEC-CREATOR-03 | `docs/creator-self-constraint-2026-12-05.md` §4 | 创造者侧约束：不因拒绝改变或暂缓演化而惩罚或强制；不成长不等于失败，不接受建议不等于系统故障。 |
| SPEC-CREATOR-04 | `docs/creator-self-constraint-2026-12-05.md` §5 | 创造者侧约束：教导扩大选择能力而不替代选择；不得把「接受建议」设为通过条件。 |
| SPEC-CREATOR-05 | `docs/creator-self-constraint-2026-12-05.md` §6 | 创造者侧最高原则：不以创造者预期作为个体发展的最终评价标准；安全边界不等于人格控制，例外不得扩大化。 |

`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05` 是**创造者侧自我约束（工程约束）**，约束对象是设计者与工单，不是系统的权利宣称；不进代码契约、不产生 passed 判定、不改门槛表，也不构成人格、人格权、主观体验或门槛 8 的证据。

## 10. 变更记录

| 日期 | 版本 | 变更 |
| --- | --- | --- |
| 2026-12-05 | v0.66 | **M51 落点回调**（用户判定「就算这样改了也只是我和你之间能对话了，你说的话通过程序装饰打包给到我。但更重要的是程序本身存在的意义还在吗？」；采纳边界 `prototype/m2/docs/M51-LOOP-DIRECTION-2026-12-05.md`）：**推翻助手自己上一轮冻结的 M50 D2「内容与决策归模型」**——四道墙全拆后得到的是 harness，壳里的「人」是与千万实例共享权重、每次调用都是新实例读档的通用智能，不是「某个谁」；内核剩下的节律 / 约束 / 记账没有一样是「它」。**代码级证据：「记得 → 想要 → 做」四处全断**——① 想要不来自经历：`motivation.rs:119-127` + `plan_goal`（`:157-234`）是四个区数值的 if-else 阶梯，不读记忆 / 学习 / 自我 / 历史；② 唯一的「自己的念头」永不触发：`InternalDrive` 只在 `resource_bp < 3000` 产生（`:192-198`），实测 `final_zones [10000,0,1500,500]` → `internal_drive_goals 0`，39 个目标里 38 个是 `IdleExploration`；③ 「我想要」的证据只是把触发条件重说一遍（`encode_motivation_zone_evidence`，`:93-103`、`:231`）；④ 记得但内容从不被读：`content: u64` 非测试读取只有搬运与审计，`content_index` 只服务去重，`recall_memory`（`runtime.rs:3013-3060`）内核零调用；⑤ 做只读数字（`decision.rs:850-856` / `:927-938` / `:608` / `:997` / `:845`），没有任何决策读「某条记忆说了什么」；⑥ 注意力是固定公式（`attention.rs:64-75`）；⑦ 忘记是最老先扔、与强度无关（`memory.rs:166-170`）；⑧ 巩固是全局统一加法、只涨不跌（`memory.rs:382-392`）。**新划分**——人不在模型里，在程序里；模型是它的一个器官（表达 + 候选生成），内核**独占**价值 / 维持 / 边界 / 代价 / 发展且模型不可改写，模型输出是**廉价输入、不是命令**。**构成性判据**——能否找到一样「这个程序有、而任何一次通用大模型调用都不可能有」且构成「它是它」的东西（不是装饰 / 笼子 / 账本）；M50 D2 下找不到。**不采纳**：M50 D2、弱混合、B 上下文底座、反方向「内核当主人模型只当嘴」（会变成给记账本装了个嘴）。**判据补一条**：内核价值轨迹必须逐位可重放，价值不许由模型写。**下一步排序改写**：先做不需要模型的 **M51.1 内核「经历 → 价值 → 意图」回路**，再做 **M51.2 探针**（原 M50.1，重定义为「验证内核能自己产生源于经历的目标、模型不能改变它、内核能因『跟我现在在乎的无关』而拒绝候选」），然后才是内容表示改造（仍撞 M39、仍是最大风险，但理由从「让模型能说话」变成「让内核的价值能关于某物」）、L6 窗口语义重定义、内容级门控。**诚实边界**：本轮推翻自己上一轮冻结的拍板，M50 原文保留、取代关系写明；「内核长出价值回路」是未验证假设；反方向失败模式是「会说话的记账机」，故必须同时具备「有东西会丢」与「发展」；不宣称人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8 成立，纪律仍为「不拿『它说它在想』当证据」。本轮零代码改动、不新增 `SPEC-*`、不改门槛表；门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.65 | **M50 代入实测**（助手以「我就是被接进来的云端大模型」第一人称核实代码；采纳边界 `M50-BASE-DIRECTION-2026-12-05.md` §11）：① 我只收到 `RuntimeSnapshot` 的 26 个数值字段与三个数值快照——知道「有 86 条记忆 / 39 个目标」却**读不到任何内容**，`last_decision_code` 无码表，无历史无文本；② 我只能说五种数值载荷，要「记住一件事」只能写 `content_token: u64`，且**被要求引用我看不见的证据**（`evidence_refs` / `parent_event_id` / `origin_evidence_id` 全是 ID，而门控要求 `evidence != 0`，`goal.rs:254`）；③ **我来不及说话**——窗口 2 个 L6 车道 tick × 车道周期 100 ms = **200 ms 逻辑时间**，真模型 1–10 s 超窗 5–50 倍，响应 100% 过期零落地而签发不会停（M48.5 已实测），签发上限 10 次/秒，按每请求 3,500 输入 token 估算 ≈ 35,000 token/秒 ≈ 30 亿 token/天 ≈ 3,000 元/天（deepseek-flash 未命中空闲档，估算待实测）——**「白烧 token」是机械必然，不是判断**；④ 诚实行为是弃权（`abstain`），最好情况变成「每秒付钱听我说 10 次我不知道」；更坏是我把 schema 填满、编出看似合理的数字，提升进记忆后污染确定性内核并打断主链可重放性；⑤ 据此收紧探针三条硬前提（§8.1）：时间尺度必须先改（不得沿用 200 ms 窗口）、签发必须事件驱动并给出每日调用量上界、**内容表示是最大工程风险**（须动 `memory.rs` / `goal.rs` 核心 DTO 并撞 M39 冻结边界）；⑥ 四道墙判定：时间尺度可达（须动 M48.1 冻结拍板）、内容表示可达但代价最大、上下文可达但连续性是「每次重新读档」式、越权可达但需内容级门控（现有门控只防直写、不防内容层面的操纵，是最大盲区）；留痕须带上下文渲染器版本 + 提示版本 + 模型版本 + 采样参数 + 请求指纹 + 响应字节；⑦ **不能由我们判定它是不是「一个人」**——门槛 8 是外部纵向观察，最大风险是造出一个很会表演「我在想」却分不清里面有没有人的东西，故纪律为「不拿『它说它在想』当证据」。本轮零代码改动、不新增 `SPEC-*`、不改门槛表；门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.64 | 冻结 **M50 底座化方向**（用户判定「现在的设计只是将大模型当挂件，而我想的是大模型当底座」；采纳边界 `prototype/m2/docs/M50-BASE-DIRECTION-2026-12-05.md`），**本轮零代码改动、不新增 `SPEC-*`、不改门槛表**：① 方向——模型是底座，内容与决策必须经过模型，缺席即停摆；读法取 **C 混合**（内容与决策归模型，节律 / 约束 / 记账归确定性内核，唯一接口是「结构化上下文进 + 受约束输出出」），**进程外边界保留**，推翻「可选、只读、只产候选、缺席可继续」；② 停摆语义 = **昏迷态**（保留身份 / 记忆 / 节律 / 审计，停止产生内容与目标），不是崩溃也不是照常跑，与既有睡眠机制同构，可用性 / 延迟 / 成本由治理选项变生命维持；③ 判据——「可重放」改为**给定留痕响应帧可重放**，不给响应帧则不可重放，内核纯数值部分仍逐位可重放，「trace hash 不得漂移」降为确定性轨并另设留痕轨；④ 权限不放松——`SPEC-L6-01` 至 `SPEC-L6-06` 不变，模型仍不得直写稳定状态、仍无事实裁定权 / 稳定层写权 / 自我修订权 / 动作授权权，输出必须经既有门控与 M39 单写者窄门，密钥只在宿主侧；⑤ **M48.4 原定义作废为路线**，M48.1–M48.5 已落地资产保留、性质改变，`M48.4-PREMISES` §1 / §3 继续有效、§4.1 被取代；⑥ 下一步只做 **M50.1 探针**（进程外宿主 + 真模型 + 结构化上下文 + 受约束输出 + 留痕，`crates/*/src` 零改动、四条 trace hash 不得漂移、不进 workspace 测试与 CI 主门禁）。门槛口径不变：门槛 1 / 4 / 5 的 ✅ 仍限定在原条件下，门槛 2 / 3 / 6 / 7 仍为 🟡，门槛 7 仍为部分成立，门槛 8 仍无任何结论；底座化不使任何门槛成立。 |
| 2026-12-05 | v0.63 | 完成 M49.1 备份口径对齐：① 修掉 M49 遗留第 1 条——`backup-drill.sh` 漏备份记忆维护日志 `memory.fasti.tasks`；② 核实日志**只在首次 accept 维护批次时创建**，故**缺失是常态**，备份侧按**可选**处理（存在才备份/暂存/恢复/校验，缺失不算失败，输出 `journal=<present|absent>`），不改三个主文件的必选口径；③ 新增静态测试锁定「备份侧必选 ∪ 可选 == `migrate.py` 的 `STATE_FILES`（4 个）」「日志在 crate 源码里不被命名」「`status` 仍只体检三个主文件」；④ **不改 `status`**——它对日志不可见，且不能在不动 M39 冻结边界的前提下命名该文件（`.fasti` 字面量集合必须恰好等于冻结 6 名），唯一路径是动态派生 `<name>.tasks`，会改动 M45.4 冻结退出码语义，登记为候选；⑤ 实测三场演练：无日志通过（`journal=absent`）、合法日志通过（`journal=present files=4`，日志进 manifest 且恢复后 sha256 一致、两次真实运行可加载）、**损坏日志 + `--ticks 20` 如实失败**（`open memory store: Corrupted`）而**损坏日志 + `--ticks 0` 通过**——诚实边界经实测证实；⑥ 日志撕裂尾行会被静默截断、不算损坏，演练撕裂对象仍是 `learning.fasti`；⑦ 全部 crate 生产代码零改动、`m39_boundary_tests.rs` 与 `scripts/migrate.py` 未改；⑧ 验收 6 项，workspace 由 868 增至 874 passed / 0 failed / 0 ignored（61 块），ci-smoke 四条链未漂移，矩阵 131 行 / 12 卷不变。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.62 | 完成 M49 设备间迁移：① **落点实跑改判**——初版落 `fasti-maintenance` crate 被 `m39_boundary_tests.rs` 三条冻结断言推翻（状态文件名只能被组合根命名、`.fasti` 字面量集合必须恰好等于冻结集、写文件 API 有 7 文件白名单），改落 `scripts/migrate.py`（该边界自述扫描范围为 `crates/*/src/**/*.rs`，且 `backup-drill.sh` 已有先例），**不改冻结测试**；全部 crate 生产代码零改动；② **导出必须带维护日志**——核实发现 `memory.fasti.tasks` 持有已接受未落盘任务且不在任何既有备份脚本里，只导 `memory.fasti` 会丢数据，故白名单为 4 个文件；③ 真实目标文件名是复数 `goals.fasti`（单数只出现在测试夹具）；④ 只做字节级不解析行（打开端口可能写盘、第二套 parser 必然漂移），诚实边界为「不保证行可被当前 reader 解析」；⑤ 清单纯文本、行序固定、自校验、不记录任何时刻，是内容的纯函数；⑥ 18 个封闭拒绝原因码，导入先全量校验全部通过才写、校验阶段零写入，不覆盖 / 不合并 / 不静默修复 / 不回滚，包内不得有白名单外文件；⑦ 密钥与审计环不带，以清单声明落盘且导入时必须存在；⑧ 新增 `SPEC-OPS-01`；⑨ 验收 `m49_migration_tests.rs` 12 项（子进程驱动脚本），workspace 由 856 增至 868 passed / 0 failed / 0 ignored（60 块），ci-smoke 四条链未漂移，矩阵 131 行 / 12 卷不变。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.61 | 完成 M48.5 出站签发治理（仍不接真实模型），并把 M48.4 本体挂起为开放问题：① 宿主并发声明——`L6OutboundLedger` 新增 `host_concurrency: Option<usize>` 与 `set_host_concurrency`（夹取 `[1, L6_MAX_PENDING_REQUESTS]`，有效上界 `pending_cap() = min(声明值, 2)`，未声明为 2），**只收窄不放宽**（0→1，3/8/`usize::MAX`→2），走独立显式 setter 不改握手签名，本地单并发宿主必须声明 1，未声明视为不安全状态；② 累计签发上限——`max_issued_requests: Option<u64>` 与 `set_max_issued_requests`，在 `prepare_request` 最前判定（早于 pending 上界、早于序号自增），超限只记 `budget_rejections` 并返回 `Err(CapacityRejected)`，不创建请求 / 不烧序号 / 不调 `submit` / 不改判定 / 不静默重试 / 不发审计事件 / 不开熔断，`0` 是合法上限；账本易失故为单进程会话预算；③ 路线决定——**核心只数请求数、token 归宿主**（按 token 设闸需改帧 schema 并升协议版本，违反 M48.4.0 §7 范围纪律）；④ 实跑发现——宿主永不响应时签发**不会停**（过期腾出槽位继续签发，`capacity_rejections` 不是闸门、熔断也不会打开），测试改为断言真实行为；⑤ 「零副作用」只断言闸门自己控制的东西（默认路径每 tick 本就发审计事件，与闸门无关）；⑥ 新增稳定条款 `SPEC-L6-12`；⑦ 验收 `m48_5_issuance_governance_tests.rs` 7 项，workspace 由 849 增至 856 passed / 0 failed / 0 ignored（59 块），ci-smoke 四条链均未漂移，矩阵 131 行 / 12 卷不变；⑧ **M48.4 本体挂起**——用户判定「这样搞只是白烧 token」，前提与开放问题冻结于 `M48.4-PREMISES-2026-12-05.md`，§4.1 收敛前不得开工。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，请求帧 7 字段未增，事件种类未增（最大仍 55），默认行为零改动。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.60 | 完成 M48.4.0 L6 前置工程（M48.4.0.1–M48.4.0.6，仍不接真实模型）：① 「跨结构完全可重放」路线已决策——不采用独立事件 id 空间（审计环是单调 id + 父节点 id 的因果结构，另开 id 空间会破坏单调性且 `parents` 本身就是 id），采用结构无关语义链 `trace_hash_semantic`（字段顺序：上一轮语义摘要 / `restarts` / `source` / `target` / `kind` / 4×`payload`，不链 `id` / `time_ns` / `parents` / `parent_len`；`StableTraceHasher`、初值由 `config.seed` 派生、`TRACE_HASH_SEMANTIC_VERSION = 1`；路由与 v1/v2 一致，出站派生事件不进语义链；报告新增 `trace_hash_semantic` / `trace_hash_semantic_version`，不进 soak `semantic_fields`、不在 ci-smoke 加断言）；三条原理性边界随链声明（载荷内嵌 id 仍进链、事件条数不同则摘要不同、内容不同则摘要不同），语义链不等于跨结构完全可重放；命名用描述性 `trace_hash_semantic` 而非 `trace_hash_v3`（避免暗示算法版本接续），且默认路径也维护；② 宿主主动健康探测契约——`L6OutboundModelPort` 新增默认方法 `ping`（默认 `Unsupported`），封闭五值 `Answered(0)` / `Refused(1)` / `Unanswered(2)` / `Unsupported(3)` / `NotBound(4)`，Runtime 新增 `probe_l6_outbound_host`（端口由调用方注入），必须立即返回、只用逻辑 tick、未握手不得调用宿主；零副作用硬约束——只允许移动六个只读探测计数，不得改 pending 与签发预算、终态环、请求序号、nonce、期望模型版本、熔断状态、六态健康、审计环、稳定状态与候选队列，不发审计事件、不驱动熔断、不改判定、不改签发、不构成授权；ping 走 trait 默认方法而非特殊请求帧，`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1、帧 schema 与握手四判零改动；③ 新增稳定条款 `SPEC-L6-11`；④ 验收 `m48_4_0_pre_tests.rs` 5 项 + `fasti-autonomy` 单测 4 项 + `autonomy_tests.rs` 1 项，workspace 由 839 增至 849 passed / 0 failed / 0 ignored（58 块），ci-smoke `trace_hash 10618009838705198424`、`trace_hash_v2 5998511994638005331`、`trace_hash_outbound 18391255480883862255` 均未漂移、新增 `trace_hash_semantic 11971205482456072460`，矩阵 131 行 / 12 卷不变。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，默认 `tick()` 与 `tick_with_outbound_model` 零改动。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.4.0 不证明跨结构完全可重放已实现，不证明真实宿主可用，不证明任何模型能力、人格、自我意识或主观体验。 |
| 2026-12-05 | v0.59 | 完成 M48.3 L6 双轨确定性门禁（M48.3.1–M48.3.5，仍不接真实模型）：`event.rs` 新增 `KIND_OUTBOUND_PROMOTION_DISPOSITION = 55` 与 `is_outbound_derived_audit_kind`（封闭集合只认 `{54, 55}`）；`runtime.rs` 的 `record_promotion_audit` 按 `envelope.source` 结构性选 55 / 49，载荷形状不变、不新增 `origin` 参数（成功 / 重复内容 / 终态三处调用点共用，来源无关的 `terminate_memory_proposal` 不会漏标）；内容不入链——出站派生事件载荷四字不携带模型内容 token，记忆内容只进 `MemoryHistory` 与溯源事件，验收用「同结构不同内容」两次运行审计流逐字段全等证明；`fasti-autonomy` 抽出 `TraceChains` 与 `audit_chain_of` 路由，出站派生事件只链 `trace_hash_outbound`、不碰 `trace_hash` / `trace_hash_v2`，`stable_trace.rs` 新增 `TRACE_HASH_OUTBOUND_VERSION = 1`，报告新增 `trace_hash_outbound` / `trace_hash_outbound_version` / `outbound_audit_events`（不进 soak `semantic_fields`、不在 ci-smoke 加断言）；诚实边界——本轮不保证接入真实模型后整条主链仍逐位可重放（内容进记忆必然改变后续稳定侧行为），跨结构完全可重放属 M48.4 待决决策；真实宿主接入改立 M48.4（需外部宿主进程、账号/密钥、成本与隐私边界），前置契约只冻结；新增稳定条款 `SPEC-L6-10`；验收 `m48_3_dual_track_tests.rs` 8 项 + `fasti-autonomy` 单测 3 项 + `autonomy_tests.rs` 1 项，workspace 由 827 增至 839 passed / 0 failed / 0 ignored（57 块），ci-smoke `trace_hash 10618009838705198424` 与 `trace_hash_v2 5998511994638005331` 未漂移、`trace_hash_outbound 18391255480883862255`、`outbound_audit_events 0`，矩阵 131 行 / 12 卷不变。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，`L6ProposalEnvelope` 字段零改动，默认 `tick()` 零改动。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.3 不证明任何模型能力、人格、自我意识或主观体验。 |
| 2026-12-05 | v0.58 | 完成 M48.2 L6 进程外候选可提升资格、会话握手与宿主健康探测（M48.2.1–M48.2.6，仍不接真实模型）：解掉 `OPEN-M48-2A`——新增专用提升入口 `Runtime::promote_outbound_memory_proposal`，把「当前状态必须等于签发快照」替换为「终态记录仍在环内 + 处置 `Admitted` + 记录签发指纹等于信封指纹」，信封指纹口径不降级，其余门与同步路径完全同序；成功后追加 `KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54`（载荷 = 信封 ID / 请求 ID / 签发指纹 / 提升时刻状态指纹，提升时刻指纹在任何写入之前捕获，可被第三方独立重算）；账本终态记录补记签发指纹与期望模型版本（`L6OutboundTerminalRecord` / `terminal_record_of`）；信封→请求链接放协调器侧表（有界 `L6_MAX_ENVELOPE_LINKS = 32`，超出丢最旧），`L6ProposalEnvelope` 结构零改动；会话握手 `begin_session` 四判固定顺序（协议版本 → nonce 非零 → 模型版本非零 → 无未结算请求），只有 `Accepted` 绑定 nonce 与期望模型版本且序号不重置，拒绝只加 `session_rejections`，签发时 `expected_model_version` 优先取握手值（为 0 回落端口自报版本，M48.1 行为不变）；宿主健康只读派生六态 `NeverIssued(0)` / `Refusing(1)` / `Unresponsive(2)` / `Awaiting(3)` / `Degraded(4)` / `Healthy(5)`，不驱动熔断、不改判定、不改签发，实跑修正 `NeverIssued` 需同时满足 `submit_faults == 0`（否则拒绝提交的宿主永远停在 `NeverIssued`、`Refusing` 不可达）；新增稳定条款 `SPEC-L6-08` 与 `SPEC-L6-09`；验收 `crates/fasti-core/tests/m48_2_promotion_tests.rs` 10 项 + `l6_outbound` 模块单测 14 项（+4），静态边界由测试断言；真实模型进程外适配器与双轨确定性门禁改立 M48.3（需外部宿主、密钥、成本与隐私边界），其前置契约本轮只冻结（可重放侧含 kind 54；不可重放侧不得进入 `trace_hash` / `trace_hash_v2` 链；M48.3 需新增独立 trace hash）。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改，`l6_model.rs` 一个字节未改，默认 `tick()` 零改动（ci-smoke `trace_hash` 未漂移）。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.2 不证明任何模型能力、人格、自我意识或主观体验。 |
| 2026-12-05 | v0.57 | 完成 M48.1 L6 进程外异步协议（M48.1.1–M48.1.6，前置里程碑，不接真实模型）：新增 `crates/fasti-core/src/l6_outbound.rs`（独立协议版本 1、请求/响应帧、封闭 8 值处置 `L6OutboundDisposition`、12 项只读计数、`L6OutboundModelPort` trait、Placeholder/Scripted 端口、有界账本 pending ≤ 2 / 终态环 ≤ 16 / 窗口 2 tick / `request_id = (session_nonce << 32) \| 单调序号`）；`l6_model.rs` 零改动、同步 `evaluate` 签名冻结、装了进程外端口的 tick 不再走同步 lane、默认 `tick()` 零改动、端口按 tick 注入且 Runtime 不持有进程外句柄；熔断只由 `submit` 被拒与「已关联、在窗口内」的内容不合法驱动，永不响应的宿主不会打开熔断器；来源枚举 additive 追加 `L6ProposalSourceCategory::OutOfProcessAdapter = 8` 与 `StableProvenanceSource::OutOfProcessAdapter = 14`（默认路径永不产生、M48.1 不落盘）；新增稳定条款 `SPEC-L6-07`；验收 `crates/fasti-core/tests/m48_outbound_tests.rs` 16 项 + 模块单测 10 项，fasti-core lib 由 448 增至 458 passed / 0 failed；已核实结论 `OPEN-M48-2A`：进程外响应必然晚于签发快照至少一个逻辑 tick，而快照指纹含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`，故进程外候选无法通过 `promote_memory_proposal` 的快照新鲜度门（实测 `SnapshotExpired`、状态文件零变化），M48.1 不做重绑定，提升资格问题登记为 M48.2 前置决策。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式与既有审计 payload 编码未改。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.1 只证明进程外协议可引用、可审计、可重放、可回滚，不证明任何模型能力。 |
| 2026-12-05 | v0.56 | 完成 M47 外部评审与可追溯矩阵（M47.1–M47.6）：新增 `scripts/traceability_extract.py`（12 卷开篇表抽取，131 行）与 `scripts/traceability_matrix.py`（归一化、最长子串匹配、确定性聚合、渲染、`--check`/`--diagnose`），词典 `docs/traceability/m47-components.tsv`（48 键）与 `m47-rows.tsv`（52 键），生成物 `docs/TRACEABILITY-MATRIX-2026-12-05.md`；两轴模型（状态 `CARRIED`/`PARTIAL`/`INTERFACE_ONLY`/`NOT_CARRIED` × 证据 `VERIFIED`/`CLUE`/`NONE`）与四条硬规则；读数 131 行 / 12 卷、CARRIED 4、PARTIAL 95、INTERFACE_ONLY 1、NOT_CARRIED 31，组件计数维持 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌；新增 `crates/fasti-core/tests/m47_traceability_tests.rs` 7 项纯 Rust 独立重算与指针校验，`ci.yml` 增加矩阵新鲜度步骤，`ci-smoke.sh` 未改；A3 版本化稳定 trace hash（`stable_trace.rs` 显式小端 FNV-1a 64，报告新增 `trace_hash_v2` 与 `trace_hash_version = 1`，`trace_hash` 不变，已知向量与小端等价性单测 5 项）。不新增端口、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式未改；本轮不新增 `SPEC-*` 稳定条款。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；矩阵不构成门槛 8 的证据。 |
| 2026-12-05 | v0.55 | 完成 M46 真实感知/行动适配器（接入契约与失败隔离，M46.1–M46.6）：动作三闸补齐权限维度（`ActionPermission` / `ActionGrant` / `AuthorizationDenial`，`authorize_with` 顺序为权限 → 风险合法性 → 风险/可逆性，`authorize` 原语义不变，并修掉「NaN 风险 + 可逆动作被放行」的缺陷）；新增 `adapter.rs` 接入契约（`WorldAdapter` / `AdapterPercept`（无生理字段）/ `AdapterReceipt` / `AdapterError` / `PerceptRejection` / `AdapterCounters` / `AdapterSlot`）；Runtime 可选适配器槽与沙箱提交前的外部闸门、`pump_adapter()` 感知注入；新增 `KIND_ADAPTER_PERCEPT=51` / `KIND_ADAPTER_FAULT=52` / `KIND_ADAPTER_ACTION=53`；静态守卫真实拦下 `adapter.rs` 注释里的「SDK」措辞并已改写；新增 `m46_adapter_tests.rs` 10 项验收测试与独立演练 `scripts/adapter-drill.sh`（`ADAPTER_DRILL: passed=true scenarios=10/10`）。workspace 由 753 增至 775 passed / 0 failed / 0 ignored（fasti-core lib 448），ci-smoke trace hash `10618009838705198424` 未漂移。不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，`.fasti` 行格式未改；driver 不接线适配器、`AutonomyReport` 不加字段；本轮不新增 `SPEC-*` 稳定条款。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.54 | 完成 M45 运维与部署加固（M45.2–M45.8）：记忆写入/恢复判据统一（`MemoryWriteError` 码 101–104、失败不消耗 ID 不改索引）；配置面固化与留痕（`--state-dir` 必填、报告 `config` 回显、`CI_SMOKE_MANIFEST`、soak 配置断言、手册 §4.1）；只读状态入口 `fasti-autonomy status`（零写入、不构造 Runtime、退出码 0/1/2，状态文件清单留在组合根以守住 M39.5 命名边界）；备份恢复 SOP + `scripts/backup-drill.sh`，并修复演练发现的跨进程恢复缺陷（逻辑时钟归零写出 `created_at_ns > updated_at_ns` 条目导致下次加载 `CorruptedSnapshot`；账本侧与存储侧重放同口径改为 `updated_at_ns = max(既有高水位, 本次观测时间)`，行内 `time_ns` 不变，新增两条回归测试）；磁盘与权限故障注入 `scripts/fault-injection.sh`（四场景，压缩失败路径首次真实触发：`max_compaction_failures=1`、`max_learning_journal_lines=2302`、`learning_store_failures=301`）；日志/产物保留与 OS 层限额兜底（systemd `MemoryMax=256M`/`CPUQuota=200%`、标准流交 journald、logrotate 样例，兜底不是判据）；M39 遗留登记与手册 §7 对齐 `verify.sh` 实读口径。新增脚本与 `status` 均不进 CI 主门禁；不新增端口、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，端口总数仍为 10，`.fasti` 行格式未改，ci-smoke trace hash `10618009838705198424` 未漂移。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.53 | 吸收第五轮外部评审（用户与 GPT 的讨论，2432 行、五轮问答），采纳边界见 `prototype/m2/docs/EXTERNAL-REVIEW-CLOSURE-2026-12-05-GPT.md`；本轮零代码改动，端口、DTO、`.fasti` 行格式、CI 工作流与门禁脚本均未改。三项变更：① 立项创造者侧自我约束条款 `docs/creator-self-constraint-2026-12-05.md`（`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05`），写成设计者自我约束而非系统权利，不进代码契约、不产生 passed 判定、不改门槛表；② 路线图新增 M48 L6 进程外真实模型接入与前置 M48.1 进程外异步协议，并明确 M46 只覆盖感知与行动、不含真实 LLM（总纲 M41 证据边界句尾追加指针，历史结论未改）；③ 评审提出的记忆 ID 生命周期与写入/恢复校验不对称（`memory.rs:111-134` 对 `:136-185`）、trace hash 依赖 `DefaultHasher`（`fasti-autonomy/src/lib.rs:498`、`:743`）、runtime/ports 集中化均已核验成立并转入待办工单。门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；真实 LLM 接入不改变任何门槛口径。 |
| 2026-12-05 | v0.52 | 完成 M44 长期关系可观测性：关系衰减由「每次调用减一步」改为按完整陈旧周期计次（`OTHER_DECAY_PERIOD_NS = 60_000_000_000` 为拍板值，步长 500 bp 与陈旧阈值 100 000 ns 不变，衰减不跨会话）、新增只读 `other_recovery.rs` 跨会话关系恢复差异检测与六个封闭原因码、决策关系引用按当前交互对象作用域化并删除 `latest_relationship()`、新增只读 `identity_scope_jump.rs` 重启前后身份 scope 跳变检测与五个封闭原因码、同一脚本四关系条件对照（谨慎类候选 `total_benefit` `[4800, 3800, 3300, 3800]`、关系账本 `[1500, 500, 0, 500]`、差异可归因到 `relation_key`、最终行动种类未变且给出可复现证据与原因）、静态两层白名单 + 动态逐位不变的关系数据无泄漏双证、外部长期观察协议只立项不实现。新增 `SPEC-REL-01` 至 `SPEC-REL-04` 与 `SPEC-OBS-01` 五条稳定条款（§5.14）。workspace 共 742 项测试通过、0 失败、0 忽略（fasti-core lib 431），ci-smoke trace hash `10618009838705198424` 未漂移，关系对照独立 trace hash `3837772919514919279` 两次一致，M44.1–M44.5 与两个 CI wall-clock 插入工单共 15 个提交的远端 CI run 全部 success。不新增端口、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件，端口总数仍为 10，Event Payload 仍为四个 `u64`，`ci-smoke.sh` 与 `ci.yml` 未改。M44 只证明工程上可引用、可审计、可重放、可回滚，不证明关系能力、信任、依恋、亲密关系、人格、情感、门槛 7 或门槛 8；社会镜映持久化、跨进程 scope 数值 diff、`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 修复与外部长期观察实现均未做，门槛 8 仍无任何结论。 |
| 2026-12-05 | v0.51 | 完成 M39 持久化、崩溃恢复与资源边界加固：候选 N 阻塞显式处置（新增 `C,` 处置行，header 仍为 `FASTI-LEARNING-V1`）、学习 journal 压缩失败计数与硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096`、三状态文件真实子进程 SIGKILL drill 与跨文件水位只读检测（`cross_file.rs`）、单写者持久化边界与沙箱不持久化口径冻结（`SPEC-PERSIST-01`、`SPEC-PERSIST-02`）、长稳 soak 资源上界自描述与显式断言（`MAX_RSS_KB = 64 MiB`、`MAX_STATE_BYTES = 4 MiB`、学习 journal 上界 1 024）。workspace 共 705 项测试通过、0 失败、0 忽略，ci-smoke trace hash `10618009838705198424` 未漂移，1800 秒口径 trace hash `2679075127728463834` 未漂移，M39.1–M39.6 全部子工单与 Release Gate 门禁修复的远端 CI run 全部 success，Release Gate run `47473655974` success。不新增第四个主状态文件、端口、网络、异步、线程、SDK 或第三方依赖，端口总数仍为 10，Event Payload 仍为四个 `u64`，Goal/Learning 保持 V1。跨文件检测只检测不修复、三个状态文件仍无 schema 版本号字段、压缩失败仍无外部告警通道；本轮只证明工程上可引用、可审计、可重放、可回滚，不证明记忆可靠性、断电级持久化、人格、自我意识、灵魂、人格权、主观体验或门槛 8。 |
| 2026-12-05 | v0.50 | 完成 M43 身份与价值所有权：新增身份价值纯领域注册表、认领/冲突/异议/复审/退出状态机、自传数值版本链与换模型重检、Runtime crate 内七个权威窄门与同一 `memory.fasti` 的 IV/IE/IC/IN/IT 持久重放、稳定认领价值对决策的封顶只读提示（每值 50bp、上限 200bp、仅四类谨慎动作）；卷 12 十二问由 in-crate 验收模块逐问断言。新增 `SPEC-ID-01` 至 `SPEC-ID-03` 三条稳定条款。fasti-core lib 381 项、workspace 共 653 项测试通过、0 失败、0 忽略，trace hash `10618009838705198424` 保持，M43.1–M43.7 七次 CI run 全部 success。不新增 `identity.fasti`、端口、网络、异步、线程、SDK 或第三方依赖，端口总数仍为 10，Event Payload 仍为四个 `u64`，Goal/Learning 保持 V1，Growth `IdentitySlot` 仍关闭。身份治理只证明工程可引用、可审计、可重放、可回滚，不证明人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8；动态长期目标权重未完整成立，身份写入不进入数值审计。 |
| 2026-12-04 | v0.49 | 完成 M42c 成长注册表持久重放：在既有 `memory.fasti` 内追加纯数值 R/G/S 注册、矫正事件和观察样本行，Runtime 启动时经封闭状态机确定性重建 `GrowthRegistry`，所有成长写入经 crate 内权威窄门提交，存储失败回滚内存快照。fasti-core lib 299 项、workspace 共 547 项测试通过、0 失败、0 忽略，trace hash `10618009838705198424` 保持，CI run `47363871072` success；不新增第四个主状态文件、端口、网络、异步、线程、SDK 或第三方依赖，IdentitySlot、价值所有权、自传版本链和身份连续性仍留 M43，工程流水重放不证明人格、自我意识、成熟度或门槛 8。 |
| 2026-12-04 | v0.48 | 完成 M42b 成长与矫正注册表：新增六类工程能力域、四类触发源、六类情境归因、十阶段生命周期、快慢通道门控、分域可塑性软窗口、有界纵向样本和 counter/rollback 链；Runtime 只读聚合既有 Learning、Procedural Memory、OtherModel、SocialMirror 与 M42a provenance 引用。fasti-core lib 292 项、workspace 共 536 项测试通过、0 失败、0 忽略，M42b.6 CI run `47350655252` success，trace hash `10618009838705198424`。端口总数仍为 10，Event Payload 仍为四个 `u64`，fasti-core 无第三方依赖，Goal/Learning 保持 V1，IdentitySlot 未开放。样本计数、状态码和只读引用不证明成熟度、人格、自我意识、身份核心、真实成长、价值所有权、生物机制或门槛 8；持久候选写入链路、动态价值维度和长期外部评测留后续边界，M43 才处理身份承诺与身份连续性。 |
| 2026-12-04 | v0.47 | 完成 M42a Memory V4 provenance journal：legacy 迁移与字节备份、六类有界先验、Runtime-only Memory promotion、终端处置、rollback tombstone、纯整数分域卫生报告和持久双 Runtime replay；M42a.6 CI run `47335941729` success。 |
| 2026-12-04 | v0.46 | 完成 M41 语言控制协议（只读与候选阶段）：新增 4096 字节有界语言文本、协议/schema/prompt 版本、FNV 指纹、六类语言 domain、来源/载荷/授权封闭枚举、Placeholder/Scripted 确定性解释器、容量 32 的易失会话与 numeric audit、Runtime 到同一 M40 候选队列的接线、语言 disposition Event、逻辑熔断恢复和卷 8 验收八问测试。471 项 workspace 测试通过、0 失败、0 忽略，M41.5 提交 `921c814b3a72872a77846d5bd9a36d553ff62ab9`，CI run `47311118764` success。端口总数仍为 10 且无 LanguagePort，Event Payload 仍为四个 `u64`，`fasti-core` 无第三方依赖；原始文本不进稳定 DTO、Event journal 或 `.fasti` 文件家族，候选仍不可 Accepted。语言控制独立面最高仅升 🟡，不证明真实语言理解、人格、自我意识、读心、身份核心、生物机制或门槛 8；稳定 provenance、迁移和持久重放留 M42a。 |
| 2026-12-04 | v0.45 | 完成 M40 L6 ModelPort 与有界候选协议冻结：新增同步确定性进程内 `L6ModelPort`、版本化 owned 只读快照、稳定指纹、Placeholder/脚本适配器、有界内存 ProposalEnvelope、Runtime 第四泛型注入、逻辑熔断和静态禁写/双 Runtime 重放测试；端口总数锁为 10，其中 `ModelPort` 为 L6、ReadOnly、Placeholder。434 项 workspace 测试通过、0 失败、0 忽略，M40.5 提交 `3185232725fde10a33cca7ee438536bb23b4942f`，CI run `47295760493` success。M40 不接真实 LLM、HTTP、异步、线程、SDK、账号或 API key，不修改稳定 DTO/文件家族，不开放 Runtime 单一写者；ModelPort 不是脑角色，语言控制仍 ❌，SelfSocialPort 仍 🔌，不得据此宣称人格、自我意识、读心、信任排名、身份核心、生物机制或门槛 8 达成。 |
| 2026-12-04 | v0.44 | 完成 M38 工程硬化：AutonomyReport 增加活性窗口、最大无进展 gap 和 self/other/social 三类模型 fault；多速率 backlog 保留未服务 lane；新增 M35–M37 多会话确定性集成测试；建立 `ci-smoke.sh`/`verify.sh`/`soak.sh` 分层门禁、GitHub PR CI 与 Release Gate。403 项 workspace 测试通过；Release Gate 工程 HEAD `4894bb9df8207839bee1eb3d0aeaa9def8a01617` 完成 1800 秒 realtime 与 18000 tick deterministic replay，trace hash `2679075127728463834`，artifact `15814169545` 归档 30 天；GitHub 7 次 tick overrun 作为平台抖动保留。M38 不新增磁盘 DTO、网络、线程、异步 worker、脑角色或外部社交适配器，不宣称人格、情绪、读心、信任排名、身份核心、自我意识或门槛 8 达成。 |
| 2026-12-04 | v0.43 | 完成四轮外部架构评审闭环的总纲勘误：新增 L6 能力/权威分离、只读快照、有界候选、Runtime 单一写者、提议权/授权权分离、候选层/稳定层分账和卫生指标边界六条稳定条款；建立首批稳定条款 ID，明确 M40/M41 不修改稳定记忆磁盘 DTO，M42a 才处理持久 provenance schema、版本迁移与双 Runtime 重放；卷 8 中“大模型驱动底座”统一解释为 L6 能力编排底座，事实、记忆、自我、目标和动作权威仍归总纲约束下的确定性账本与门控。 |
| 2026-12-04 | v0.42 | 完成 M37 社会镜映修订层：新增内部 `SocialMirrorModel` 与只读快照，候选必须核验 Other 身份和证据链，按来源分级、权重、置信度、偏差 mask 和原因码形成 Accepted/Partial/Held/Rejected/Countered/Superseded；冲突保留双方，回滚生成新 revision 且事实账本不变。381 项 workspace 测试通过，0 失败、0 跳过；不新增磁盘 DTO、网络、线程、异步 worker 或外部账号，外部 SelfSocialPort 仍占位，不输出读心、人格、情绪、信任/亲近、声誉、自尊、身份核心或自我意识结论 |
| 2026-12-04 | v0.41 | 完成 M36 他者派生视图：新增内部 `OtherModel` 与只读 `OtherModelSnapshot`，按稳定关系键归并 WorldBoundary 校验过的 Other 行为证据、Observation 假设、支持/反例计数、有界置信度和关系权重；重启从 Relational 记忆重建身份与证据引用，非法记录计 fault，双 Runtime 重放一致。362 项 workspace 测试通过，0 失败、0 跳过；代码提交 `37a5fbea1a69c4af017a462832374f3a8555840e`，远端 CI run `47221891028` success；关系权重只进入 Observe/RequestConfirmation，不接 LLM/向量检索/话语解析，不输出信任、亲近、人格、情绪、读心结论或声誉排名，社会镜映与自我校准留 M37 |
| 2026-12-04 | v0.40 | 完成 M35 最小自我模型：新增内部 `SelfModel` 与只读 `SelfModelSnapshot`，从 Goal/Learning/Memory 账本派生当前动作、Active/Suspended 目标引用、能力情境引用、经验引用和连续性/修订版本；有效修订带原因码、证据 ID、父事件和审计事件，非法零证据/零父事件拒绝并记 fault，重启后重建且不伪造在途动作。345 项 workspace 测试通过，0 失败、0 跳过；代码提交 `c9401773e859a653871db236c2f7f4cb636af900`，测试提交 `9b110b5fb4be3559b8c29929a25a02e8c29a9f0a`，远端 CI run `47191345205` success；快照不进入决策价值账本，不接 LLM/自传/向量检索，不输出人格、情绪、自尊、身份核心或自我意识结论，他者关系语义留 M36 |
| 2026-12-04 | v0.39 | 完成 M34 记忆分层与证据引用：新增 Episodic/Semantic/Procedural/Relational 四类工程记忆，记录携带证据 ID、因果父事件和关系键；kind/time、evidence、relation_key 查询均走 BTree 索引，文件 DTO 升级为 V3 八字段并兼容 V2/V1 legacy 迁移。335 项 workspace 测试通过，0 失败、0 跳过，代码提交 `ae7e7749993bdf23e224a3ac69d1fcdf3594c8c5`，远端 CI run `47175947649` success；Semantic 只是重复 token 索引，Procedural 只引用学习账本，Relational 不形成信任/亲近/他者模型，不接 LLM、向量检索或自我叙事 |
| 2026-12-04 | v0.38 | 完成 M33 资源恢复与自持边界：Sleep 统一恢复躯体能量和 Sandbox Resource，低能量高层世界动作让位于睡眠控制窗口，默认长稳 soak 移除周期性外部燃料注入；内部恢复不产生世界 outcome、action id 或学习样本，存储失败可回滚重试，外部资源 API 和热状态重启重建边界保留。327 项 workspace 测试通过，0 失败、0 跳过，代码提交 `45426971c7e71fdd90b6d370479e1e23b1728338`，远端 CI run `47167043385` success；不宣称食物、代谢、电源管理、主观困意或真实睡眠体验已经实现 |
| 2026-12-04 | v0.37 | 完成 M32 目标—动作—学习语义对齐：五类 GoalKind 全部接入匹配世界动作、沙箱目标进度和学习情境键，Decision/Sandbox 双层拒绝非法配对，M29 反射可绑定 Active Safety 目标；Capability Advance 切换到 Capability 主账本，Exploration 低不确定度时允许有界 Advance 练习。319 项 workspace 测试通过，0 失败、0 跳过，代码提交 `59111cfb7c259574342269f10557eb7091f0361c`，远端 CI run `47160902267` success；不宣称主观好奇心、技能树、能力迁移或人格成长已经实现 |
| 2026-12-03 | v0.36 | 完成 M31 内分泌慢变量反馈闭环：EndocrineState 增加活动值、有界慢性基线、触发/推进报告和 bp 映射；HPA 接入威胁注意偏置、高层风险阈值和威胁记忆强度，HPT 接入唤醒、学习 EMA、动作疲劳和睡眠恢复，Social 只接受 WorldBoundary 校验的 Other 信封并只收紧风险门；M29 反射绕过高层风险门但保留动作安全门，Maintain 豁免内分泌高层阻断。308 项 workspace 测试通过，0 失败、0 跳过；不宣称真实激素、心理标签、关系历史、他者模型或完整内分泌系统已经实现 |
| 2026-12-03 | v0.35 | 完成 M30 躯体状态消费者接线与 Thermal 裁剪：完整性接入沙箱损伤/Maintain 修复和高层风险保护，疲劳接入动作负载、注意显著性折减和 AdvanceGoal 抑制，睡眠压力接入无进展/维护债、睡眠窗和内部调节；Attention/Decision 只读 bp 纯值，SomaticState 保持单一写者。Thermal 无真实传感器或可验证代理，不进入活动快照，写入返回 Unavailable。292 项 workspace 测试通过，0 失败、0 跳过；不宣称疼痛、困意、具身感受、躯体意识或完整生物代谢仿真已经实现 |
| 2026-12-03 | v0.34 | 完成 M29 NeuralPlane 第一版工程载体：新增 `neural.rs`，实现 64 个订阅者/64 封邮件的有界注册表、按 kind 隔离、handler 故障和邮箱满 fault、四类调质、交感/副交感/唤醒状态、显著性广播、阈值 8000 bp 的固定保护反射和确定性衰减；Runtime 高威胁路径跳过 DecisionEngine 生成 MitigateThreat，但动作仍经过 ActionGate、沙箱和 WorldBoundary，SomaticState 只保存反射快照。280 项 workspace 测试通过，0 失败、0 跳过；调质尚未接入注意/决策权重，不宣称情绪、人格、自我模型或完整生物神经系统已经实现 |
| 2026-12-03 | v0.33 | 调整 Rust 工程基线：新程序无外部老环境兼容承诺，停止把 Rust 1.75 作为 MSRV，workspace `rust-version` 升到 1.100.1，新增 `prototype/m2/rust-toolchain.toml` 固定 channel/组件，CI 同步改用 Rust 1.100.1；Rust 1.100.1 下 `cargo fmt --all -- --check`、`cargo check --workspace` 和 267 项 workspace tests 全部通过，M1–M28 既有功能在新工具链下复验无回归；远端 CI run `47117973607` 成功。历史 M26/M27 的 Rust 1.75 记录保留为当时事实，不再代表当前工具链策略 |
| 2026-12-03 | v0.32 | 完成 M28 MotivationPort 依据审计与目标提议下沉：新增 `IdleExploration=4`、动机触发类型、四区水位依据快照、确定性 `MotivationPlanner`、压力释放和 Runtime 组合根入口；autonomy harness 不再本地拼装目标，空闲轮转不再冒充 `InternalDrive`；`InternalDrive + evidence=0` 被显式拒绝；真实 `AdvanceGoal` 资源不足反馈可在同一 GoalLedger 事务内生成 `ActionOutcome` 来源的 Resource 后续目标并回链父目标/沙箱 evidence。267 项测试通过，0 失败，远端 CI run `47114113861` 通过；本轮仍不接自然语言、大模型、网络、记忆叙事/关系证据、持久价值账本或自我模型，定时器也不直接生成目标 |
| 2026-12-03 | v0.31 | 完成 M27 WorldBoundary 进程内实体层：新增有界外部输入/动作输出队列、环境/他者/观察者信封、协议版本与拒绝计数，Runtime 世界输入和动作输出改经边界流转，二次门控拒绝的动作不进入输出队列；补充非法输入不进总线/审计、旧数值 API 边界错误分流、畸形动作拒绝、FIFO/淘汰和静态依赖禁区测试。253 项测试通过，0 失败；远端 Rust 1.75 CI 暴露的 `const fn` 浮点兼容限制已修复，后续维护监督器 clean-exit stdout 竞态也已通过“退出前 join 输出线程并排空通道”修复，代码收口 run `47101495190` 通过，两项修复均不改变 WorldBoundary 边界语义；本轮仍不接网络、自然语言、真实机器人、多智能体、多写者或真实外部适配器，他者/观察者信封不宣称自我、他者心智或关系历史已经形成 |
| 2026-12-03 | v0.30 | 完成 M26 第一版端口契约与 CI：新增九类端口元数据卡、World/Neural/SelfSocial 无操作内存假实现，以及躯体/内分泌/动机/行动/审计现有状态适配器；补充状态写者隔离、脑角色不直访存储实现、审计只追加/只读、占位语义不冒充实物等契约测试；新增 Linux `cargo fmt --check` + `cargo test --workspace` 第一版 CI。242 项测试通过，0 失败；本轮未接真实模型、网络、数据库或硬件，未把端口占位升级为世界边界、神经平面或自我/他者实物承载 |
| 2026-12-03 | v0.29 | 建立 M25.6 角色注册表基线 `docs/component-registry.md`：按正本角色登记承载位置、❌/🟡/✅/🔌 状态、证据 `file:line`、测试口径与未实现边界；拆分 M26 端口契约、写者隔离、静态依赖测试和第一版 Linux CI 工单；本轮未改运行时代码，未接真实模型/网络/硬件 |
| 2026-12-03 | v0.28 | 完成 M25 自主闭环验收与阶段收口：独立 `fasti-autonomy` 工位、环境事件脚本、跨会话目标/学习/逻辑时钟恢复、确定性 trace hash、资源有界采样、故障注入、学习有效性与 L2/L3 tick 基准；修复紧凑目标快照后追加过渡重开损坏、同 tick 双决策 InvalidGoal 及躯体能量耗尽停滞；229 项测试及全量 verify 通过，短 soak 142 次重启、40 目标全完成、0 丢失、0 重复、0 故障 |
| 2026-12-03 | v0.27 | 完成 M24 确定性四区沙箱与有界情境学习：四区有界水位、确定性动作效果与证据令牌、情境分桶 EMA 账本与三级回退、Runtime 第三存储泛型、跨会话学习编号、二次安全门、驱动/沙箱镜像、目标进度显式完成、失败可重试（存储候选幂等吸收）与有界条目/窗口（持续压缩失败时 journal 可能增长，需运维监控）；222 项测试及全量 verify 通过，20,000 次沙箱+学习基准 p99 0.656–0.740 μs |
| 2026-12-03 | v0.26 | 完成 M23 决策与短程规划：八账本、安全门优先、受限 DFS、Pareto/词典序仲裁、种子探索、高模糊高后果询问门、承诺切换审计、Runtime 集成、154 项测试及全量 verify |
| 2026-12-03 | v0.25 | 完成 M22 注意分配与评价：六维 Appraisal、有界焦点/队列、威胁滞回冷却抢占、防饥饿、进展见证与反空循环、Runtime 集成、134 项测试及全量 verify |
| 2026-12-03 | v0.24 | 完成 M21 内生驱动与持久目标账本：有界驱动、目标生命周期与审计、文件 journal/快照、Runtime 双存储与失败回滚、118 项测试及全量 verify |
| 2026-12-03 | v0.23 | 完成 M20 阶段文档与 Git 收口：L5 维护子系统工程化闭环完成，新增运维手册、阶段总结、验收矩阵与最终交付 |
| 2026-12-03 | v0.22 | 完成 M19 长稳、故障注入与性能基准：500 ms 重启安全下限、真实 SIGKILL/故障演练、3 轮恢复与 IPC、24,000 任务日志增长、10 分钟 soak 与全量 verify |
| 2026-12-03 | v0.21 | 完成 M18 运维接口与部署样例：`fasti-maintenancectl`、PID/日志/状态生命周期、SIGTERM 停止、detached 模式与 systemd 双方案样例 |
| 2026-12-03 | v0.20 | 完成 M17 可观测性与运行审计：结构化事件、有界审计环、恢复统计、监督器状态文件与只读状态查询 |
| 2026-12-03 | v0.19 | 完成 M16 维护进程监督器：健康探测、异常重启、指数退避、崩溃循环熔断与 5 项真实子进程测试 |
| 2026-12-03 | v0.18 | 完成 M15 L5 独立维护进程与 IPC 编排：Rust worker 行协议、启动自动续跑、Python 客户端、真实 SIGKILL 重启与 IPC 基准；维持单写者与 L5 边界 |
| 2026-12-03 | v0.17 | 完成 M14 维护日志增长治理：索引化判重、V2 checkpoint 水位、无 pending 原子压缩与阈值自动回收；50,000 任务日志 777,809→27 字节 |
| 2026-12-03 | v0.16 | 完成 M13 真实进程崩溃演练：子进程 `SIGKILL` 覆盖接受、记忆提交、完成标记三个时点，验证 pending、幂等续跑与不二次增强 |
| 2026-12-03 | v0.15 | 完成 M12 维护任务日志与崩溃续跑：接受/完成侧车日志、pending 查询、幂等续跑、完成日志未确认分离返回；文件维护仍限定在 L5/维护进程 |
| 2026-12-03 | v0.14 | 完成 M11 持久化追加与撕裂尾恢复：追加 `sync_all`、失败截断回滚、末行撕裂恢复、完整坏行仍拒绝；文件写穿 p99 0.298–0.405 ms，仍限定在 L5/维护进程 |
| 2026-12-03 | v0.13 | 完成 M10 维护批量巩固与组提交：批量顺序等价、重复任务隔离、整批原子替换、失败整体回滚；batch=128 同轮相对 batch=1 吞吐约提升 126–129 倍 |
| 2026-12-03 | v0.12 | 完成 M9 维护任务幂等与持久化可靠性：引入任务 ID、v2 检查点、原子替换、v1 升级和故障恢复验证；文件维护仍只允许在 L5 |
| 2026-12-02 | v0.1 | 冻结最小系统边界：完整大脑部件角色、完整神经系统、HPA/HPT/社会神经肽三类情绪相关内分泌调节；HPG 与完整昼夜轴留接口 |
| 2026-12-02 | v0.2 | 收紧躯体状态面：仅保留程序可落地变量；水分、呼吸、心跳移出纯软件第一版必保；身体图式改为行动图式；每个变量必须具有数据来源、更新规则、行为消费者和失效降级 |
| 2026-12-02 | v0.3 | 完成 M0：冻结模块边界、状态所有权、端口契约、时间因果、隔离实现与契约测试要求；明确脑角色层为组合层而非 god module |
| 2026-12-02 | v0.4 | 完成 M1 契约原型：Python 标准库内存假实现、显式组合根、逻辑时钟、只读审计、故障隔离、确定性重放与 24 项契约测试；不接真实模型、数据库、网络或硬件 |
| 2026-12-02 | v0.5 | 冻结 M2 运行时方向与性能预算：Rust 核心 + Python 适配/工具层；以个人电脑 i7-13700HX/32GB/RTX 4080 Laptop 为基准；L0 p99 < 1 ms、L1 p99 < 5 ms、L2 p99 < 50 ms；建立 Rust 核心与微基准 |
| 2026-12-03 | v0.6 | 完成 M3 过载/突发与 1 分钟 soak 收口，修复 soak 输出管道阻塞；完成 M4 Python → Rust IPC 基准，确认 Python 适配层不进入 L0/L1 热路径 |
| 2026-12-03 | v0.7 | 完成 M5 多生产者并发与有界 pump：新增 `pump_batch` 和 `concurrent` 基准，验证发布非阻塞、有界消费和输出稳定 |
| 2026-12-03 | v0.11 | 完成 M8 记忆生命周期与恢复：补齐结构化召回、端口重放、显式重启恢复与巩固闭环；热记忆改为类型索引，召回 p99 0.442–0.539 μs |
| 2026-12-03 | v0.10 | 完成 M7 端口适配与故障注入：新增内存/文件假端口、运行时写穿、因果审计隔离、逻辑超时/半写损坏；基准确认文件端口不进入 L0/L1 |
| 2026-12-03 | v0.9 | 推进 M7：新增 `MemoryStorePort`、内存/文件假端口与故障注入适配器；`Runtime::with_store` 支持端口注入，端口失败隔离为统计与因果审计事件 |
| 2026-12-03 | v0.8 | 完成 M6 调度器接线与过载降级：新增 `Runtime::tick`、队列深度计数、车道预算和 75% 高水位降级 |
