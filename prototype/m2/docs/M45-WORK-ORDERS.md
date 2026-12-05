# M45 工单：运维与部署加固

- 冻结时间：2026-12-05
- 开工 HEAD：`02bc939`（第五轮外部评审吸收回写；远端 CI run `47497252999` success）
- 主线位置：阶段 F 第二站；M44 长期关系可观测性已收口；M46 真实感知/行动适配器的前置；M39 遗留缺口归本里程碑
- 主要范围：配置、健康检查、备份恢复、资源限额、日志保留、监督器、观测面板
- 范围纪律：保持单写者部署模型；不接网络、认证、多租户、多写者锁或 fencing；不新增第四个主状态文件；不把 Runtime 变成常驻守护进程；只交付可引用、可审计、可重放、可回滚的**运维契约**，不推进任何门槛

## 1. 大白话目标

现在这套系统「能跑、能测、能重放」，但**不能被运维**。具体说：

1. 出事的时候没有可执行的恢复步骤——手册里有排查顺序，没有「先停什么、再校验什么、怎么确认恢复成功」的 SOP。
2. 没有备份。唯一的备份是记忆文件 V1–V3 升 V4 时的一次性迁移备份，运维侧一份都没有。
3. 配置一半是隐形的：`AutonomyConfig` 有 16 个字段，命令行只暴露 9 类；容量类参数（总线、审计环、记忆容量、活性阈值）**根本没有入口**，而 M39.6 的手册却写着「容量配置调整后必须重新复核上界」。
4. `--state-dir` 默认是相对路径 `fasti-autonomy-state`，门禁全部显式传参，所以这个默认值从来没在门禁里露过脸——但生产部署忘传参数就会把状态写在当前目录，直接踩单写者纪律。
5. 「健康检查」和「监督器」确实存在，但它们属于 L5 维护子系统（`fasti-maintenance` worker + supervisor），**不监督 Runtime**。Runtime 本身是一次性验收 harness，没有健康检查、没有状态入口、没有进程级监督。
6. 手册 §7 的验证命令和 `verify.sh` 实际跑的不一致：手册列了 7 条 `maintenance_resilience.py` 命令，release gate 只跑其中 1 条（`self-test`）。

一句话：**M45 不做「把它部署成常驻服务」，只做「让它在失败、崩溃、磁盘异常、配置错误时，有可执行的恢复步骤、可校验的证据和明确的退出码」。** 常驻部署形态留到 M46/M48 之后另议。

## 2. 现状实读（M45.1）

### 2.1 路线图与正本要求

1. 路线图 `M26-ROADMAP-2026-12-03.md:395-398` 定义 M45：「配置、健康检查、备份恢复、资源限额、日志保留、监督器、观测面板；保持单写者模型，除非另行设计多写者协议」，验收为「崩溃、磁盘/端口故障、长稳 soak 有运维手册和恢复步骤」。
2. 路线图 §10 依赖段写「M45 依赖 M39」。
3. `M39-CLOSURE-2026-12-05.md` §6 明确十项未成立事项，其中与 M45 直接相关的有六项：三状态文件无 schema 版本号字段（第 2 条）、压缩失败无外部告警通道（第 3 条）、1800 秒 soak 未触发压缩路径（第 4 条）、资源上界余量是拍板值且容量调整后必须复核（第 5 条）、撕裂尾行由写半行 + SIGKILL 构造（第 6 条）、静态扫描不覆盖运行时动态拼接路径（第 7 条）、1800 秒是单次采样不是长稳结论（第 8 条）。
4. 路线图 §12 要求每个里程碑回写：契约卡或端口定义、实现与测试、故障注入/边界/soak 证据、基准数值与资源上界、总纲段落与 changelog、README/运维手册必要段落、Git 提交与交接件、未实现边界清单。
5. 总纲 §6「明确不做」与 `SPEC-PERSIST-01`/`SPEC-PERSIST-02` 约束：不新增第四个主状态文件、不接网络、不做多写者；`SPEC-SINGLE-WRITER-01` 要求每份状态只有一个权威写者。

### 2.2 当前代码与文档证据（已核实）

1. **Runtime 是验收 harness，不是服务**：`crates/fasti-autonomy/src/lib.rs:5` 注释写明 "It is an acceptance harness, not a ..."；`crates/fasti-autonomy/src/main.rs:13-25` 的 usage 只有 `soak` 与 `bench` 两个子命令，**没有 `health`、`status` 或守护模式**。
2. **`restarts` 是进程内模拟重启，不是崩溃恢复**：`AutonomyConfig::restart_ticks()`（`lib.rs:89-94`）按 `restart_interval / tick_interval` 折算 tick 数，到点后在同一进程内重建 Runtime。真实进程崩溃恢复只有 M39.4 的子进程 SIGKILL drill（`crates/fasti-core/tests/m39_crash_drill_tests.rs`，6 项）。
3. **配置面一半不可见**：`AutonomyConfig` 共 16 个字段（`lib.rs:41-57`）；`main.rs:52-77` 只暴露 `--state-dir`、`--duration-sec`、`--tick-ms`、`--restart-sec`/`--restart-ms`、`--decision-ms`、`--goal-cooldown-sec`/`--goal-cooldown-ms`、`--progress-sec`、`--ticks`（bench 另有 `--iterations`）。**未暴露**：`seed=42`、`bus_capacity=256`、`audit_capacity=8_192`、`memory_capacity=4_096`、`require_completion=true`、`liveness_window_ticks`、`max_allowed_progress_gap_ticks`。
4. **参数校验几乎为零**：`main.rs:86` 只校验 `--tick-ms > 0`；其余参数无范围校验、无互斥校验、无配置文件、无配置版本。
5. **`--state-dir` 默认值是相对路径**：`lib.rs:70` 为 `PathBuf::from("fasti-autonomy-state")`。`scripts/ci-smoke.sh` 用 `mktemp -d`、`scripts/soak.sh` 用 `$ARTIFACT_DIR/state-realtime` 与 `state-deterministic`，**门禁全部显式传参，默认值风险从未被门禁覆盖**。
6. **无运维备份**：全仓唯一备份是记忆文件 V1–V3 升 V4 的一次性迁移备份 `MEMORY_V4_BACKUP_SUFFIX = ".v4-migration-backup"`（`crates/fasti-core/src/ports.rs:106`，实现在 `:1536-1566`，先写临时文件再 `rename`，已存在则不覆盖）。运维手册全文 grep「备份」**零命中**。
7. **无恢复 SOP**：手册 §14.4 有重启与恢复**排查**顺序，§15.2 有跨文件不一致的显式处置口径（`cross_file_watermark_report()` 只读检测、只检测不修复、孤儿行永久可见），但**没有**「停写 → 校验 → 替换 → 重启 → 复核」的可执行恢复步骤与成功判据。
8. **健康检查与监督器只覆盖 L5 维护子系统**：手册 §1–§5 描述 `fasti-maintenance`（行协议 `accept/resume/compact/status/health/quit`）、`fasti-maintenance-supervisor`（健康探测、重启退避、崩溃循环熔断、状态文件）、`fasti-maintenance-status`（只读 JSON）、`fasti-maintenancectl`（`start/stop/status`）。手册 §1 明确 `GoalStorePort`/`LearningStorePort`「当前由 Runtime API 使用，**未接入 `fasti-maintenancectl` 命令**」。systemd 样例 `deploy/systemd/fasti-maintenance-internal.service` 的 `ExecStart` 指向 `--memory-file /var/lib/fasti/memory.txt`，即 L5 维护协议文件，**不是三状态文件目录**。
9. **资源限额只有报告自描述，没有 OS 层兜底**：报告自带 9 个 `bound_*` 字段并进 `passed`（`MAX_RSS_KB = 64 MiB`、`MAX_STATE_BYTES = 4 MiB`、`bound_learning_journal_lines = 1_024`），`scripts/soak.sh` 有 9 组 `max_* <= bound_*` 断言、压缩健康断言与 manifest 的 `resource_bounds`/`compaction_health`/`files`（逐文件字节数 + SHA-256）。systemd 样例只有 `LimitNOFILE=65536`、`ProtectSystem=strict`、`ReadWritePaths`、`NoNewPrivileges`、`PrivateTmp`，**没有 `MemoryMax` 或 `CPUQuota`**；脚本层无 `ulimit`。
10. **日志无轮转**：监督器 stderr 日志 `<memory-file>.supervisor.log`（手册 §3 派生物表）无大小上界、无轮转；soak artifact 保留 30 天（`.github/workflows/release-gate.yml` 的 `retention-days: 30`）；审计环 8 192 与学习 journal 1 024/4 096 是内存/文件内有界，不是保留策略。
11. **无观测面板**：`grep -rln "prometheus|metrics|exporter|dashboard|/healthz" crates/ scripts/ deploy/` 只命中 `crates/fasti-core/src/growth_registry.rs` 的内部字段名。现有可观测产物只有 JSON 报告与 soak manifest。
12. **手册验证命令与门禁不一致**：手册 §7 列 `cargo test --workspace` 加 7 条 `maintenance_resilience.py` 命令（`self-test`、`sigkill --rounds 3`、`fault-drills`、`recovery-bench`、`ipc-bench`、`log-growth`、`soak`）；`scripts/verify.sh` 只跑 `maintenance_resilience.py self-test`，其余 6 条不在任何工作流里。CI（`.github/workflows/ci.yml`）只跑 fmt、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 与 `./scripts/ci-smoke.sh`，**不跑 verify.sh、soak.sh 或任何 maintenance 脚本**；release gate 每日 18:00 UTC 与手动触发，跑 `verify.sh` + `soak.sh` + artifact 上传。
13. **零网络**：M39/M40/M41/M44 均声明不接网络、异步、线程、SDK，`fasti-core` 零第三方依赖（`fasti-maintenance` 另依赖 `signal-hook` 与 `libc`）。因此路线图验收条里的「端口故障」在当前架构下**没有对应物**。
14. **磁盘/权限故障无实测**：手册 §16.4 只在排查顺序里提到「按 `last_failure_code` 查磁盘只读挂载、空间不足或权限抖动」，没有故障注入证据；且 `soak.sh` 断言 `max_compaction_failures == 0`、`learning_at_hard_bound is False`，而 1800 秒实测 journal 峰值 866 < 1 024，**压缩成功/失败/硬上界路径在长跑里从未被真实触发**。
15. **长稳口径未定**：M39.6 明确「1800 秒是单次采样不是长稳结论」，wall-clock 量（`tick_overruns`、`max_tick_us`、`wall_duration_ms`）不进语义一致性比对。

### 2.3 按七项范围逐项核对

| 范围项 | 现状 | 缺口 |
| --- | --- | --- |
| 配置 | 16 字段、9 类 CLI、仅 1 条校验、默认值相对路径 | 容量与活性参数无入口、无参数表、无留痕（除 soak manifest 记命令行）、默认值有单写者风险 |
| 健康检查 | L5 worker 有 `health` 行协议与 supervisor 探测 | Runtime 无健康检查、无只读状态入口、无退出码语义文档 |
| 备份恢复 | 仅 V4 迁移一次性备份 | 无运维备份流程、无保留份数、无恢复 SOP、无恢复演练 |
| 资源限额 | 报告自描述 9 个 `bound_*` 并进 `passed`，soak 有断言与 manifest | 无 OS 层兜底（无 `MemoryMax`/`CPUQuota`/`ulimit`）；容量不可调导致「调整后复核上界」无法执行 |
| 日志保留 | 审计环与 journal 有界；artifact 保留 30 天 | 监督器日志无轮转；失败现场保留规则未成文；无保留策略表 |
| 监督器 | `fasti-maintenance-supervisor` 完整（退避、熔断、状态文件、审计） | **不监督 Runtime**；Runtime 无进程级监督与自动重启；两种部署方案都只覆盖 L5 worker |
| 观测面板 | JSON 报告 + soak manifest | 无面板、无指标导出、无只读汇总入口 |

### 2.4 按三类验收逐项核对

| 验收条 | 现状 | 缺口 |
| --- | --- | --- |
| 崩溃 | M39.4 子进程 SIGKILL drill 6 项覆盖三状态文件的撕裂恢复与 fail-closed | 无「Runtime 进程崩溃后如何重启、如何确认恢复正确」的运维步骤与校验清单；`restarts` 是进程内模拟，不能当崩溃恢复证据 |
| 磁盘/端口故障 | 端口：零网络，**不适用**；磁盘：只有排查顺序 | 无只读挂载/空间不足/权限抖动的故障注入证据；压缩失败与硬上界路径从未在长跑触发 |
| 长稳 soak | 1800 秒 realtime + 18 000 tick deterministic replay，含 manifest 与 artifact | 「长稳」判定口径未定；1800 秒被明确标为单次采样；无更长口径或显式声明 |

## 3. 自主拍板

### 3.1 部署形态：不做常驻守护进程

M45 **不**把 Runtime 变成常驻服务。理由：常驻化会引入进程生命周期管理、并发写者风险、健康端点（需要网络或本地 socket）、以及与「验收 harness」定位的冲突，而当前单写者纪律要求「同一状态目录不得同时运行两个 Runtime」。M45 的「部署加固」定义为：**让一次性验收运行在失败、崩溃、磁盘异常、配置错误时有可执行的恢复步骤、可校验的证据与明确的退出码**。常驻部署形态留 M46/M48 之后另议。

### 3.2 「端口故障」不适用，改为磁盘与权限故障

系统零网络，端口故障没有对应物。M45 验收条改为「**崩溃 / 磁盘与权限故障 / 长稳 soak** 三类」，并在手册里显式写明「本系统不提供网络端口，因此不存在端口故障场景；不得为了凑验收条引入网络监听」。

### 3.3 记忆写入/恢复判据统一排在第一个实现子工单

第五轮外部评审的 A1（`memory.rs` 写入用 `wrapping_add` 且不校验、恢复用 `checked_add` 且严格校验）已核验为**判据不对称**；可达性方面，L6 提升路径有 `validate_memory_envelope` + `validate_evidence_refs`（拒空、拒超过 8 条、拒 0、拒重复）+ `parent_event_id != 0` 守卫，事件与沙箱路径用非零 `event.id` / `outcome.outcome_id`，因此**当前生产路径不可达**，属防御性加固。但它正好是 M45 备份恢复 SOP 的判据基础：**先修判据，再写手册**，否则手册会把假不变式固化进运维契约。工单第一步必须先出 `write()` 签名变更的影响面清单。

### 3.4 配置面：先成表与留痕，再谈可配

不新增配置文件（避免第二份配置源与漂移）。做三件事：① 手册新增 Runtime 参数表（全部 16 个字段的默认值、取值范围、影响、上界复核要求），未暴露字段明确标注「不可配置，修改须改代码并复核上界」；② `--state-dir` 改为**必填**，缺省即报错退出（消除相对路径默认值）；③ 配置留痕扩展到 ci-smoke（当前只有 soak manifest 记命令行）。

### 3.5 健康检查：只读状态入口，不加网络端点

给 `fasti-autonomy` 增加只读 `status` 子命令（或等价只读入口）：读状态目录的三状态文件水位、`cross_file_watermark_report()`、`learning_compaction_health()` 与最近一次报告，零写入、零审计事件、零网络；并把退出码语义写进手册（0=可继续、1=需要人工处置、2=状态损坏 fail-closed）。**不加** HTTP/socket 健康端点。

### 3.6 备份恢复：SOP + 演练脚本，严禁自动修复

定义三状态文件的备份方式（停写 → 原子复制 → SHA-256 清单 → 保留份数）、恢复步骤（停写 → 校验清单 → 替换 → 重启 → 跑跨文件水位报告与压缩健康 → 一次 ci-smoke 级校验）与成功判据。恢复演练只在临时目录的副本上做，**不动生产状态**。沿用 M39 口径：**只检测不修复**，禁止自动回滚、自动补写、静默丢弃。

### 3.7 故障注入走独立脚本，不进 CI 主门禁

磁盘只读挂载、空间不足、权限抖动与压缩失败/硬上界路径会让 `passed` 变红或需要特殊环境，因此沿用 M44.5 的独立脚本范式：**独立脚本 + 独立报告 + 独立 trace hash**，不进 `ci-smoke.sh`、不进 `ci.yml`、不改现有断言。

### 3.8 日志保留与 OS 限额：兜底不是判据

监督器日志给轮转方案（优先交给 systemd journal 并给配置建议）；soak artifact 保留天数与失败现场保留规则成文。OS 层补 `MemoryMax`/`CPUQuota`/`ulimit`，但必须写明：**OS 限额是兜底，判据仍是报告自描述的 `bound_*` 与 `passed`**，两者不得互相替代。

### 3.9 M39 遗留：schema 版本号只做检测，不改格式

三状态文件的 schema 版本号字段会改文件格式并需要迁移方案，**超出 M45 范围**。M45 只做只读检测与文档声明（把「版本即 header 字符串」写成显式已知缺口与检测口径），不改格式、不做迁移。撕裂尾行构造方式、静态扫描动态拼接缺口、CI wall-clock 分层同样只做登记与口径，不在本里程碑硬修。

## 4. 冻结的 M45 契约方向

1. **配置**：参数表 + `--state-dir` 必填 + 配置留痕；不新增配置文件、不新增配置源。
2. **健康检查**：只读状态入口 + 退出码语义；不加网络端点、不加守护进程。
3. **备份恢复**：SOP + 保留份数 + 恢复演练脚本；只检测不修复。
4. **资源限额**：报告自描述上界仍是唯一判据；OS 限额只做兜底并显式声明。
5. **日志保留**：轮转方案 + 保留策略表 + 失败现场保留规则。
6. **监督器**：M45 不给 Runtime 加监督器；显式记录「现有 supervisor 只覆盖 L5 维护 worker」。
7. **观测面板**：M45 只做只读汇总入口，不做指标导出与面板。
8. **故障注入**：独立脚本、独立报告、独立 trace hash，不进 CI 主门禁。

## 5. 拆分工单

### M45.1 现状复核与工单冻结

本工单。产出本文件与路线图 M45 段更新；零代码改动。

### M45.2 记忆写入/恢复判据统一（外部评审 A1）

第一步出 `MemoryLedger::write()` 签名变更的影响面清单（调用点、测试、错误传播）；单一校验函数供写入与恢复共用；`checked_add` 取代 `wrapping_add`；补「写入即合法」不变式测试与 ID 回绕拒绝测试。不改磁盘格式、不改 `.fasti` 行格式。

### M45.3 配置面固化与留痕

手册新增 Runtime 参数表（16 字段全覆盖）；`--state-dir` 改必填；配置留痕扩展到 ci-smoke；不新增配置文件。

### M45.4 只读健康/状态入口与退出码语义

`fasti-autonomy` 只读 `status` 入口（跨文件水位报告 + 压缩健康 + 三文件水位 + 最近报告），零写入零审计零网络；退出码语义写进手册。

### M45.5 备份与恢复 SOP + 恢复演练脚本

备份方式、保留份数、恢复步骤、成功判据；演练脚本只在临时副本上执行并出报告。

### M45.6 磁盘与权限故障注入 + 压缩失败路径实测

只读挂载、空间不足、权限抖动三类注入；让压缩失败与硬上界路径真实触发一次并留证据；独立脚本，不进 CI 主门禁。

### M45.7 日志/产物保留与 OS 层资源限额

监督器日志轮转方案、artifact 与失败现场保留规则、systemd `MemoryMax`/`CPUQuota` 与脚本 `ulimit` 兜底；Runtime 部署形态按 §3.1 显式声明。

### M45.8 M39 遗留登记、文档矩阵与 Git/CI 收口

M39 未成立事项的登记与口径（schema 版本号只检测不改格式、撕裂构造方式、静态扫描缺口、CI wall-clock 分层、关系对照脚本只读守卫）；运维手册新增 M45 章节；总纲、注册表、路线图、README 回写；Git/CI 收口与交接件。

## 6. 全局验收口径

1. 三类场景（崩溃 / 磁盘与权限故障 / 长稳 soak）各有一条**可执行的恢复步骤**与**成功判据**，且能指出对应脚本、报告字段与退出码。
2. 配置可核对：任一次运行都能从报告或 manifest 还原全部生效参数；`--state-dir` 缺省必须失败。
3. 单写者不被破坏：新增入口全部只读或只在临时副本上写；不新增第四个主状态文件、不新增写者。
4. 故障注入证据不进 CI 主门禁、不改 `ci-smoke.sh` 与 `ci.yml` 的既有断言。
5. 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M45 不推进任何门槛。

## 7. 明确不做

- 不把 Runtime 变成常驻守护进程，不加网络监听、健康端点、认证或多租户；
- 不新增多写者锁、fencing 或跨文件事务；
- 不新增第四个主状态文件，不改 `.fasti` 行格式，不做 schema 版本号迁移；
- 不做指标导出与观测面板；
- 不自动修复跨文件不一致，不静默丢弃孤儿行；
- 不宣称人格、人格权、灵魂、主观体验、自由意志、真实自我、真实文化理解、门槛 7 完整成立或门槛 8 成立。

## 8. 风险与回滚

1. **M45.2 改 `write()` 签名**是本里程碑最大风险：可能触及多处调用点与测试。缓解：先出影响面清单再改；保留旧行为语义（除 ID 分配与校验）；失败即回滚该子工单提交。
2. **`--state-dir` 改必填**会破坏现有调用（ci-smoke、soak、bench、文档示例、手册 §14.1 命令行）。缓解：同一子工单内一次性更新全部调用点与文档，CI 实跑验证。
3. **故障注入可能污染状态目录**：缓解：只在临时目录/副本上注入，脚本默认拒绝在生产状态目录运行。
4. **OS 限额可能让长跑提前失败**：缓解：限额取报告上界的整数倍并写明是兜底；先在本地与 release gate 观察一轮再固化。
5. 每个子工单独立提交、独立可回滚；文档轮与代码轮分开提交。

## 9. M45.1 基线证据

- 开工 HEAD `02bc939`，工作区干净；本轮零代码改动。
- 本地门禁实跑：`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`（0 warning）、`cargo test --workspace --no-fail-fast -- --test-threads=1`（742 passed / 0 failed / 0 ignored，52 个 `test result` 块，fasti-core lib 431）、`bash scripts/ci-smoke.sh`（`passed=true`、trace hash `10618009838705198424` 未漂移、`identity_scope_boundaries=143 / jumps=0 / reason_union=3`）、`git diff --check`。本机无 `cargo-clippy` 组件，不声明本地 clippy 通过。
- 组件计数维持 3 ✅、6 🟡、0 ❌、1 🔌；门槛 7 仍为部分成立，门槛 8 仍无任何结论。

## 10. 子工单拍板记录（随实现回写）

### 10.1 M45.2 记忆写入/恢复判据统一（外部评审 A1）

**影响面清单（改码前先做，已核实）**

`MemoryHistory::write()` 的调用点全仓共 4 类、28 处：

| 位置 | 数量 | 上游保证 |
| --- | --- | --- |
| `crates/fasti-core/src/runtime.rs:1666`（L6 提升路径） | 1 | `validate_memory_envelope`（`:1977`）校验 `parent_event_id != 0`（`:1987`）、关系键与类型一致（`:2015`）、`validate_evidence_refs`（`:2036`）拒空/拒超过 8 条/拒 0/拒重复；`evidence_id` 取 `evidence_refs[0]`，不可能为 0 |
| `crates/fasti-core/src/runtime.rs:4629`（`commit_memory_write`） | 1（4 个调用点） | 事件驱动 Episodic/Semantic/Relational（`:4762`/`:4764`/`:4776`）用 `event.id`，`LogicalClock::next_id` 从 1 起；沙箱 Procedural（`:5191`）用 `outcome.outcome_id`（learning `next_outcome_id` 从 1 起）与 `parent_event_id = event.id`；Relational 分支已先判 `relation_key != 0` |
| `crates/fasti-bench/src/main.rs:969` | 1 | bench 合成写入：证据 `id + 100`、父事件 `id + 1`、关系键与类型一致 |
| `crates/fasti-core/src/memory.rs` 单元测试 | 25 | 全部非零证据与非零父事件 |

耦合面：`MemoryRestoreError` 只在 `memory.rs` 内使用并在 `lib.rs:183` 再导出，无外部穷举匹配；`RuntimeMemoryPromotionError` 只被构造、无穷举 `match`，新增变体安全。

**结论**：三条生产路径当前都不可达写入侧判据失败（已核实），因此本工单是防御性加固，不是抢修；与第五轮评审的可达性核验结论一致。

**判据设计（拍板）**

1. `write()` 改为 `Result<MemoryRecord, MemoryWriteError>`，**先校验后分配**：失败不消耗 ID、不改任何索引与 `next_id`（fail-closed、无部分写入）。
2. ID 分配由 `wrapping_add` 改 `checked_add`：`next_id == u32::MAX` 时返回 `IdOverflow`——ID 为 `u32::MAX` 的记录永远无法被 `restore()` 接受（恢复侧同样要求 `checked_add`）。
3. 写入侧与恢复侧共用关系键判据 `validate_relation()`；差异只有两处且都是有意为之：
   - 写入侧**拒绝** legacy 零证据 Episodic 形状（手册口径「新生产记录必须带非零 `evidence_id` 与非零 `parent_event_id`」），legacy 兼容只保留在恢复侧用于读旧文件；
   - 写入侧对 `strength_bp` **饱和**到 `MAX_STRENGTH_BP` 而不是拒绝（保留既有 `explicit_strength_is_bounded_and_saturated` 行为），饱和结果必然满足恢复侧判据。
4. 不变式：**任何由 `write()` 产出的记录，`restore()` 一定接受**（测试 `every_written_record_is_accepted_by_restore`）。
5. Runtime 侧处置：L6 路径返回新变体 `RuntimeMemoryPromotionError::MemoryWriteRejected(MemoryWriteError)`（envelope 保持 Pending，不新增封闭原因码、不改持久 schema）；`commit_memory_write()` 返回 `Option<MemoryRecord>`，拒绝时计 `memory_write_failures`（该计数已在 autonomy `passed` 判据内）并写 `KIND_AUDIT_FAULT`，故障码取 `MemoryWriteError::code()` 的 101–104，与 `PortError::code()` 的 1–8 不重叠。
6. 新增测试 3 项：写入侧拒绝且不变异（5 个用例）、ID 溢出拒绝且不变异、写入即合法（四类型 + 越界强度饱和后 restore 接受）。

**明确未做**：不改磁盘格式、不改 `.fasti` 行格式、不改恢复侧判据、不新增封闭原因码或审计 kind。`LogicalClock::make_event`（`clock.rs:31`）同样使用 `wrapping_add`，属同源问题类别，本工单不改——但写入侧严格化后，时钟回绕会显式变成写入拒绝，而不是静默写入一条不可恢复的记录。

**M45.2 门禁证据**：`cargo fmt --all -- --check` exit 0；`cargo check --workspace --all-targets` exit 0、0 warning；`cargo test --workspace --no-fail-fast -- --test-threads=1` **745 passed / 0 failed / 0 ignored**（52 个 `test result` 块，新增 3 项）；`bash scripts/ci-smoke.sh` exit 0、`passed=true`、trace hash `10618009838705198424` 未漂移、`memory_write_failures=0`；`git diff --check` 通过。

### 10.2 M45.4 只读健康/状态入口与退出码语义

**拍板（自主）**：status 做**纯文件层只读体检**，不构造 Runtime、不打开任何存储端口。

- 理由（已核实）：`FileMemoryStore` / `FileGoalStore` / `FileLearningStore` 的 `open()` 路径会 `truncate_and_sync_path` 截断撕裂尾行，并可能创建缺失文件；`cross_file_watermark_report(&mut self)` 与 `learning_compaction_health(&self)` 都是 Runtime 方法。要「零写入」就只能放弃这两项，改由 soak 与报告提供。
- 命名边界（已核实 `crates/fasti-core/tests/m39_boundary_tests.rs`）：`state_file_names_appear_only_in_the_composition_root` 断言三个状态文件名**只能**由组合根 `crates/fasti-autonomy/src/lib.rs` 命名；`no_concrete_fourth_state_file_name_exists_in_sources` 要求全仓 `.fasti` 具体字面量恰好等于冻结集合。因此 `status.rs` 不出现任何 `.fasti` 字面量，文件清单以 `STATUS_STATE_FILES` 常量放在组合根；`status.rs` 生产区只用 `fs::read` / `is_dir`，不触碰 `WRITE_API_TOKENS`（`file_writes_stay_inside_the_authorized_writers` 保持绿）。
- 退出码：`0` 可继续；`1` 需要人工处置（缺文件、空文件、legacy header、撕裂尾行、journal ≥ 1024/4096、报告 `passed=false` 或任一 fault 非零）；`2` 状态损坏或不可读（header 不识别、状态目录不是目录、文件或报告读失败、报告不可解析）。fail-closed。
- 报告回显：只接受本工位自己产出的报告（`to_json` 无空白、键名固定），用定点扫描取 `passed` / `trace_hash` / 各 fault 计数 / `max_learning_journal_lines` / `learning_at_hard_bound`，不引入 JSON 依赖。
- Memory V1 无头 legacy 行会被判为 `unrecognized`（退出码 `2`）：无 header 时无法在只读前提下区分「V1 legacy」与「损坏」，按 fail-closed 交人工确认，不做自动判定。
- 不做：不加网络端点、不修复、不迁移、不压缩、不做跨文件水位、不进 `ci-smoke`（ci-smoke 已有真实运行产物与 `CI_SMOKE_MANIFEST`）。
- 落地：`crates/fasti-autonomy/src/status.rs`（纯函数 + 薄 IO，7 项单测）、`lib.rs`（`pub mod status` + `STATUS_STATE_FILES` + `json_escape` 提升为 `pub(crate)`）、`main.rs`（`status` 子命令、`--report`、`real_main` 返回 `u8` 并经 `ExitCode::from` 退出）、手册 §18。

### 10.3 M45.5 备份与恢复 SOP + 恢复演练脚本

**拍板（自主）**：SOP + 独立演练脚本，**只检测不修复**；演练只在临时副本上做，源状态目录只读。

- 脚本 `scripts/backup-drill.sh`：备份 + `MANIFEST.txt`（sha256 / 字节数 / header 前 80 字符）→ 在副本上制造撕裂尾行 → `status` 必须退出 `1` 且报 `incomplete final line` → 从备份恢复 → `status` 必须退出 `0` → 逐文件 sha256 与 manifest 一致 →（`--ticks > 0`）连续两次真实运行都必须能加载。源目录只读；`--work-dir` 不得等于或位于源目录内（脚本拒绝）。不进 `ci-smoke` / `ci.yml`。
- 演练**发现真实缺陷**（本轮最重要产出）：真实进程重启后逻辑时钟从 0 重新开始，同 key 的后续观测时间小于既有 `created_at_ns` 时，写路径产出 `created_at_ns > updated_at_ns` 的条目；下一次加载 `validate_entry` 判 `CorruptedSnapshot` → `restore_learning()` 返回 `Corrupted`，**状态不可恢复**。实测：180 秒 realtime 状态目录 + 一次 `--ticks 20` 运行后，第二次运行即 `autonomy I/O error: restore learning: Corrupted`（`--ticks 1` / 无重启时正常，证明是跨会话时间回退触发）。
- **修复（自主拍板，纳入 M45.5）**：账本侧 `Entry::apply_with_rate` 与存储侧重放 `apply_update` 同口径，`updated_at_ns = max(既有高水位, 本次观测时间)`；行内 `time_ns` 保持原值（审计与跨文件水位仍按原始观测时间）。理由：与 M45.2「任何 `write()` 产出的记录 `restore()` 一定接受」同向——写路径不得产出自己的读路径拒绝的状态；且在单调场景下取值不变（无 trace hash 漂移、既有测试全绿），只在回退场景生效。
- 新增两条回归测试：`learning::tests::regressed_feedback_time_keeps_entry_time_monotonic`、`learning_store::tests::regressed_clock_updates_stay_restorable`。演练脚本的「连续两次运行都必须能加载」即该修复的端到端守卫。
- 遗留（只登记不修）：① 已被旧版本写坏的 E 行形态文件仍不可恢复，须用备份恢复；② 时间回退使 `cross_file` 按 `time_ns` 的水位比对出现偏差，跨进程重启后首次水位检测需人工复核；③ 逻辑时钟跨进程不连续本身未修（不引入持久时钟），M46 真实部署形态确定前再评估。
- 落地：`scripts/backup-drill.sh`、手册 §19、`learning.rs` / `learning_store.rs` 修复与测试。

### 10.4 M45.6 磁盘与权限故障注入 + 压缩失败路径实测

**拍板（自主）**：独立脚本 `scripts/fault-injection.sh`，不进 `ci-smoke`、不进 `ci.yml`、不改既有断言；只在 `--work-dir` 内自建状态目录，不接受外部状态目录参数（不会写生产目录）。

- 四个场景与本轮实测：
  1. `readonly-dir-compaction`（目录 `chmod 500`）：`exit=1`、`max_compaction_failures=1`、`max_learning_journal_lines=2302`、`store_faults=8048`、`status exit=1` —— **压缩失败路径首次被真实触发**（此前 1800 秒 soak journal 峰值 866 < 1024，从未触发）。
  2. `readonly-file`（`learning.fasti` `chmod 444`）：`exit=1`、`learning_store_failures=301`。
  3. `state-dir-is-a-file`：`exit=1`、诊断 `autonomy I/O error: File exists (os error 17)`、不崩溃。
  4. `torn-tail-status-only`（截断末字节）：`status exit=1` 且报 `incomplete final line`；**不跑 Runtime**，以免触发 `open()` 的截断修复路径，保持「只检测不修复」边界。
- 口径确认：压缩失败不回滚本次追加、只累加计数并保留高水位；journal 达 4096 硬上界后拒绝追加（fail-closed）。故障注入只证明「故障被计数、进程不崩溃、状态可检测」，不构成任何门槛或人格判据。
- 不做：真实磁盘写满、网络故障（零网络）、内存压力与 CPU 抖动（OS 限额归 M45.7）。
- 落地：`scripts/fault-injection.sh`、手册 §20。

### 10.5 M45.7 日志/产物保留与 OS 层资源限额

**拍板（自主）**：轮转与限额全部交 OS，**不改代码**；OS 限额只做兜底，判据仍是报告自描述的 `bound_*` 与 `passed`。

- systemd 两个样例（`deploy/systemd/fasti-maintenance-{internal,external}.service`）补 `StandardOutput=journal` / `StandardError=journal`（标准流交 journald）与 `MemoryMax=256M` / `CPUQuota=200%`。取值依据：M19 10 分钟 soak 实测峰值 supervisor RSS 640 KB、worker RSS 512 KB（手册 §8），256M 约 400 倍余量，只作「跑飞即杀」兜底，**不作为资源上界证明**。
- 内置监督器日志文件 `<memory-file>.supervisor.log` 用 `deploy/logrotate/fasti-maintenance`（`daily` / `rotate 14` / `copytruncate`）。用 `copytruncate` 是因为监督器长期持有句柄且不支持 reopen；代价是复制与截断之间可能丢行，因此该文件**只用于运维留存，不是审计证据**（审计证据以报告 JSON、manifest 与 journal 为准）。
- 产物保留：`release-gate.yml` 的 `retention-days: 30` 已核实；soak 产物目录的规则是**失败现场必须保留**（`passed=false` 或脚本非零退出时保留 `state-*` 与全部报告，直到人工复核），成功产物可按 30 天清理（给出 `find` 建议命令，标注为建议、非脚本、非判据）。
- 不做：代码内轮转、日志远程上报、指标面板、cgroup v2 精细配额。保留期与限额取值都是样例，不构成判据。
- 落地：两个 systemd unit、`deploy/logrotate/fasti-maintenance`、手册 §21。

### 10.6 M45.8 M39 遗留登记、文档矩阵与 Git/CI 收口

**拍板（自主）**：遗留只登记不修；手册与脚本口径按实读结果对齐，不扩 CI 门禁。

- M39 遗留登记（手册 §22.1）：① schema 版本号字段只做只读检测（`status` 报 `ok` / `legacy` / `unrecognized`），不改格式、不做迁移；② 撕裂尾行构造方式统一为「截断末字节」（`open()` 会截断修复属写操作，`status` 只检测）；③ **静态扫描的动态拼接缺口**——`m39_boundary_tests.rs` 只统计引号内 `.fasti` 字面量，`format!` 占位符不计入具体名集合，故动态拼接出的第四个状态文件名不会被发现，登记为已知缺口、需人工审查；④ CI wall-clock 分层现状已核实（`ci.yml` 短门禁 / `release-gate.yml` 90 分钟全量），分层未最终拍板；⑤ 关系对照脚本不进任何 CI、入口无只读守卫。
- 手册 §7 与 `scripts/verify.sh` 实读对齐：CI 内只跑 `maintenance_resilience.py self-test`，其余 6 条为按需运行；**不扩 `verify.sh`**（会改既有门禁口径与 wall-clock）。
- 文档矩阵回写：总纲升 **v0.54**（新增本轮补注、门槛证据段追加 M45 句、变更记录新增 v0.54 行、条款索引标题同步）、组件注册表同步 v0.54、路线图 M45 段补收口状态、手册新增 §18–§22。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；组件计数维持 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌。
- Git/CI 收口：本轮剩余改动按「代码与脚本」「文档与部署样例」两次提交推送，远端 CI 全部核验 success 后写交接件。
