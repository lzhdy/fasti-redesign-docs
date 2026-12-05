# FasTI L5 维护子系统运维手册

日期：2026-12-04
适用范围：M16–M20 L5 维护子系统工程化闭环；M21–M38 目标账本、注意/决策、沙箱/学习、记忆、自我/他者/社会镜映观测、分层 CI 与 30 分钟 soak 证据链

## 1. 组件与边界

- `fasti-maintenance`：独立 Rust worker，提供 `accept / resume / compact / status / health / quit` 行协议。
- `fasti-maintenance-supervisor`：监督 worker 生命周期，提供健康检查、重启退避、崩溃循环熔断、审计和状态文件。
- `fasti-maintenance-status`：只读查询监督器状态 JSON。
- `fasti-maintenancectl`：`start / stop / status` 运维入口。
- Python `MaintenanceClient`：本机 stdin/stdout 客户端。
- `GoalStorePort` / `FileGoalStore`：目标账本存储端口与文件持久化实现；当前由 Runtime API 使用，未接入 `fasti-maintenancectl` 命令。
- `LearningStorePort` / `FileLearningStore`：情境学习账本存储端口与文件持久化实现；`Runtime` 第三存储泛型，当前由 Runtime API 使用，未接入 `fasti-maintenancectl` 命令。
- `DeterministicSandbox`：纯内存确定性四区沙箱（Resource/Threat/Uncertainty/Maintenance），不持久化；`LearningLedger`：有界情境 EMA 账本，跨会话水位经学习存储恢复。

文件端口只属于 L5/独立维护进程，不进入 L0/L1。系统维持单写者部署模型，不提供多写者锁、fencing、网络服务、认证、加密或多租户隔离。

## 2. 部署方式二选一

### 2.1 内置监督器（推荐）

systemd 只监督 `fasti-maintenance-supervisor`，由内置监督器管理 worker。样例：`deploy/systemd/fasti-maintenance-internal.service`。

```bash
sudo cp deploy/systemd/fasti-maintenance-internal.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fasti-maintenance-internal
```

该方案必须设置 `Restart=no`，避免 systemd 与内置监督器形成双重监督。

### 2.2 systemd 外部监督

systemd 直接监督 `fasti-maintenance --detached`，使用 `Restart=on-failure` 和启动限流。样例：`deploy/systemd/fasti-maintenance-external.service`。

该方案不提供应用级健康检查、恢复耗时统计、有界输入队列或监督器状态文件，只适合需要基础进程拉起能力的场景。

**同一 `<memory-file>` 不得同时使用两种方案。**

## 3. 手工运维

```bash
fasti-maintenancectl start  --memory-file /var/lib/fasti/memory.txt
fasti-maintenancectl status --memory-file /var/lib/fasti/memory.txt
fasti-maintenancectl stop   --memory-file /var/lib/fasti/memory.txt
```

默认派生物：

| 文件 | 用途 |
| --- | --- |
| `<memory-file>.supervisor.pid` | 监督器 PID |
| `<memory-file>.supervisor.log` | `start` 模式下的监督器 stderr 日志 |
| `<memory-file>.supervisor.json` | 当前状态、恢复统计和最近事件 |
| `<memory-file>.tasks` | 维护任务接受/完成日志 |

`start` 会创建独立会话并等待状态进入 `running`；重复启动会被拒绝。`stop` 发送 SIGTERM，最多等待 10 秒后升级为 SIGKILL。

## 4. 关键参数

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--health-interval-ms` | 1000 | 健康探测间隔 |
| `--health-timeout-ms` | 5000 | 健康响应超时 |
| `--startup-grace-ms` | 10000 | 启动宽限 |
| `--restart-initial-ms` | 500 | 初始退避；实际不低于 500 ms |
| `--restart-max-ms` | 5000 | 最大退避 |
| `--max-restarts` | 5 | 重启窗口内允许的重启次数 |
| `--restart-window-ms` | 60000 | 崩溃循环计数窗口 |
| `--stable-reset-ms` | 60000 | 稳定运行后重置退避 |

`fasti-maintenancectl start` 暴露健康超时、退避上下限、崩溃循环阈值和重启窗口；完整参数可直接传给 `fasti-maintenance-supervisor`。

### 4.1 Runtime 验收工位参数（M45.3）

上表是 **L5 维护子系统监督器**的参数。`fasti-autonomy` 是 Runtime 的验收工位，参数面完全不同；下表是 `AutonomyConfig` 的全部 16 个字段。**未暴露为命令行的字段不可配置**，修改须改代码并按 M39.6 重新复核资源上界（`bound_*` 会随之变化）。

| 字段 | CLI | 默认值 | 说明与影响 |
| --- | --- | --- | --- |
| `state_dir` | `--state-dir` | **必填，无默认值** | 三状态文件目录。缺省即报错退出：库内默认值 `fasti-autonomy-state` 是相对路径，会把持久状态写进当前工作目录并破坏单写者纪律 |
| `duration` | `--duration-sec` | 1800 s | 墙钟/逻辑时长；与 `--ticks` 互斥（给 `--ticks` 时按精确 tick 跑、不睡眠） |
| `tick_interval` | `--tick-ms` | 100 ms | 逻辑 tick 间隔；唯一校验是必须 > 0 |
| `restart_interval` | `--restart-sec` / `--restart-ms` | 300 s | **进程内模拟重启**间隔（按 tick 折算），不是进程崩溃恢复；0 表示关闭 |
| `decision_interval` | `--decision-ms` | 1000 ms | 决策节拍 |
| `goal_cooldown` | `--goal-cooldown-sec` / `--goal-cooldown-ms` | 45 s | 目标最小间隔 |
| `progress_interval` | `--progress-sec` | 60 s | 进展打印间隔 |
| `seed` | 不可配置 | 42 | 确定性种子，参与 trace hash |
| `bus_capacity` | 不可配置 | 256 | 总线与输出队列容量上界（`bound_queue_len` / `bound_output_len`） |
| `audit_capacity` | 不可配置 | 8192 | 审计环容量上界（`bound_audit_len`） |
| `memory_capacity` | 不可配置 | 4096 | 热记忆容量上界（`bound_memory_len`） |
| `require_completion` | 不可配置 | true | 验收要求目标完成 |
| `liveness_window_ticks` | 不可配置 | `DEFAULT_LIVENESS_WINDOW_TICKS` | 活性窗口 |
| `max_allowed_progress_gap_ticks` | 不可配置 | `DEFAULT_MAX_PROGRESS_GAP_TICKS` | 最大允许无进展 gap（进 `passed`） |

配置留痕：报告 JSON 末尾的 `config` 对象回显本次实际生效的全部字段；`scripts/ci-smoke.sh` 显式复核并打印 `CI_SMOKE_MANIFEST`（命令行 + 报告 SHA-256 + trace hash + config），`scripts/soak.sh` 复核 `config` 与 `SOAK_*` 环境一致并写入 manifest。精确 tick 数（`--ticks`）与 bench 的 `--iterations` 不属于 `AutonomyConfig`，由命令行留痕。

## 5. 状态与事件

状态 JSON 主要字段：

- `state`：`running / backoff / stopped / failed`
- `generation`：worker 代次
- `worker_alive`：worker 是否存活
- `restarts`、`health_failures`、`spawn_failures`
- `last_recovery_ms`、`total_recovery_ms`、`max_recovery_ms`
- `last_health_age_ms`
- `audit_dropped`
- `last_failure`
- `recent_events`：最近 16 条结构化事件，包含退避历史

stderr 事件格式：

```text
fasti-supervisor	ts_ms=<unix-ms>	event=<name>	generation=<n>	<key>=<value>...
```

常见事件：`worker_started`、`worker_exited`、`worker_unhealthy`、`worker_spawn_error`、`restart_scheduled`、`supervisor_failed`、`supervisor_stopped`。

## 6. 故障排查

### `state=unknown`

状态文件不存在或尚未创建。检查监督器是否启动、日志路径是否可写、worker 路径是否存在。

### `state=backoff`

worker 启动失败或异常退出，监督器正在退避。查看 `last_failure`、`recent_events` 和监督器日志，修复 worker 路径、权限、记忆文件或磁盘问题。

### `state=failed`

崩溃循环超限。监督器已非零退出，不会紧密重启。先修复根因，再手工 `start`；不要用外部监督器立即反复拉起。

### `worker_alive=false`

重启期间可能短暂出现。若长时间为 false，检查是否处于 `backoff` 或 `failed`。

### `err supervisor_backpressure`

worker 重启期间客户端输入超过有界队列容量。降低提交速率，等待状态恢复为 `running`。

### `fasti-supervisor-status-write-error`

状态文件写入失败。检查磁盘空间、目录权限和文件系统错误；维护任务语义不受影响，但可观测性下降。

### 重复启动被拒绝

PID 文件对应进程仍存活。先执行 `status`，确认是同一实例后使用 `stop`；不要对同一记忆文件强行启动第二个监督器。

## 7. 验证命令

```bash
cargo test --workspace
python3 scripts/maintenance_resilience.py self-test
python3 scripts/maintenance_resilience.py sigkill --rounds 3
python3 scripts/maintenance_resilience.py fault-drills
python3 scripts/maintenance_resilience.py recovery-bench --rounds 3 --samples 30
python3 scripts/maintenance_resilience.py ipc-bench --rounds 3 --iterations 200
python3 scripts/maintenance_resilience.py log-growth --batches 3000 --batch-size 8
python3 scripts/maintenance_resilience.py soak --seconds 600 --interval 0.05 --batch-size 8 --kill-every 30
```

M45.8 口径对齐（已核实 `scripts/verify.sh`）：CI 内实际只执行 `python3 scripts/maintenance_resilience.py self-test`；上面其余 6 条（`sigkill` / `fault-drills` / `recovery-bench` / `ipc-bench` / `log-growth` / `soak`）为**按需运行**，不进任何 CI 工作流。本轮不扩 `verify.sh` 门禁（会改既有门禁口径与 wall-clock）。

## 8. 资源与日志

M19 10 分钟 soak（80,104 个任务、17 次真实 SIGKILL）实测：

- supervisor 采样峰值 RSS：640 KB；
- worker 采样峰值 RSS：512 KB；
- journal 采样峰值：16,411 字节，最终 3,739 字节；
- 记忆文件：37 字节；
- 监督器状态文件：2,032 字节；
- 监督器日志：5,031 字节。

这些数值只代表当前云主机 Linux 环境和该负载，不是跨平台硬限制。

## 9. 验收清单

- [x] 3 轮真实 SIGKILL：已接受任务 100% 收敛、pending=0、不重复增强。证据：`benchmarks/m19-sigkill-runs.json`。
- [x] 正常 `quit` 不重启；异常退出自动重启。证据：`benchmarks/m16-lifecycle-verify.txt`。
- [x] 默认健康超时 5 秒。证据：`crates/fasti-maintenance/src/supervisor.rs` 的 `SupervisorConfig::default`。
- [x] 默认 60 秒最多 5 次重启，超限 `failed` 并非零退出。证据：`benchmarks/m19-fault-drills.json`。
- [x] 重启间隔安全下限 500 ms。证据：`benchmarks/m19-fault-drills.json`、supervisor 单元测试。
- [x] worker 被杀到新 worker 可响应 `status` 的 p99 ≤ 2 秒；实测总体 p99 649.226 ms。证据：`benchmarks/m19-recovery-runs.json`。
- [x] Python→worker `status` p99 ≤ 50 μs；3 轮实测 33.813–34.137 μs。证据：`benchmarks/m19-ipc-runs.json`。
- [x] `accept + resume`（batch=8）p99 ≤ 5 ms；3 轮实测 1.503–2.719 ms。证据：`benchmarks/m19-ipc-runs.json`。
- [x] 10 分钟 soak：0 丢失、0 重复增强、监督器 0 非预期退出。证据：`benchmarks/m19-soak.json`、`benchmarks/m19-soak.stderr`。
- [x] 总纲、README、报告、原始输出和 Git 交付完整。阶段结论见 `benchmarks/2026-12-03-m16-m20-phase-summary.md`。

## 10. M21 目标账本持久化运维

`FileGoalStore` 使用独立目标文件，格式头为 `FASTI-GOALS-V1`。文件包含驱动状态、完整目标转移和快照目标/转移记录；单条追加在返回前同步，写入失败时尝试截断回滚，加载时只恢复最后一个不完整换行后的 torn tail。

当前目标文件没有绑定到 `<memory-file>` 的自动派生物规则，也没有独立 CLI。部署方需显式选择目标文件路径，并通过 `Runtime::with_stores` 注入 `FileGoalStore`。同一目标文件必须维持单写者，不得让多个 Runtime 或维护进程同时写入。

常用生命周期操作：

1. 启动时调用 `Runtime::restore_goals()` 显式恢复目标与驱动；恢复失败不会覆盖热状态。
2. 目标或驱动写入失败时，Runtime 回滚热状态、增加对应失败统计并写因果审计故障。
3. 日志增长后调用 `Runtime::compact_goals()` 写原子快照；压缩失败时旧文件保持不变。
4. 目标文件损坏时先停止写入并保留现场，不要直接删除；完整坏行返回 `Corrupted`，只有末行撕裂可按规则恢复。

【工程约束】目标文件仍属于 L5/独立维护进程持久化边界，不进入 L0/L1；不提供多写者锁、网络服务、认证、多租户或断电级持久化承诺。目标账本的验收结果见 `benchmarks/2026-12-03-m21-goals.md`。

## 11. M22 注意与反空循环观测

M22 新增三类审计事件：

- `KIND_ATTENTION_DECISION`：payload 为候选 id、打包的决策种类与原因码、显著性、被替换候选 id；决策种类占低 16 位，原因码占高 16 位。
- `KIND_PROGRESS_WITNESS`：payload 为见证位掩码、当前无进展周期数和处置码。位掩码依次表示新证据、状态变化、有效决策、新增承诺、明确终止。
- `KIND_ATTENTION_SLEEP`：连续无进展周期达到上限后写入，表示注意分配进入睡眠窗口。

`RuntimeSnapshot` 新增焦点数、队列数和当前无进展周期数；`RuntimeStats` 新增提交、放行、抢占、排队、降级、丢弃、过期、防饥饿晋升、睡眠和搁置计数。当前没有独立 CLI，运维时应通过审计环、快照或基准输出观察。

【工程约束】注意显著性只用于候选排序，不是动作价值；M22 尚未门控动作选择。持续高丢弃率可能表示焦点/队列容量不足或候选相关性估算缺失，应结合 `KIND_ATTENTION_DECISION` 的原因码判断，不应直接通过放大队列掩盖。

## 12. M23 决策观测

M23 将世界事件路径从固定 observe 改为决策引擎选行动。建议围绕 `decision_nodes`、`decision_truncated`、`decision_ambiguity_denied`、`decision_explorations`、`decision_clarifications` 和 `decisions_slept` 观察负载；审计中应能关联 `DECISION_MADE`、`VALUE_CONFLICT`、`DECISION_DENIED`、`PLAN_TRUNCATED`、`EXPLORATION`、`CLARIFICATION_REQUESTED`、`COMMITMENT_SWITCH`、`PLAN_SELECTED` 与 `PLAN_STEP`。原始负载定义见 `crates/fasti-core/src/event.rs`。

【工程约束】Wait/Sleep/Drop 不写有效决策见证，不能靠反复空决策重置 M22 的无进展计数。高模糊且高后果候选会以 `AmbiguityConfirmationRequired` 被拒绝，并产生带问题码、证据位图、等待策略与超时的询问审计；不要把它当普通网络失败重试。若 `decision_truncated` 持续增长，优先减小候选规模或检查规划深度/节点预算，不要直接扩大无上界搜索。

## 13. M24 沙箱行动与情境学习观测

### 13.1 状态与统计

`RuntimeStats` 与沙箱/学习相关的计数：

| 字段 | 语义 |
| --- | --- |
| `sandbox_actions` | 已成功回写真实沙箱的行动次数；结果失败（如资源不足）也计一次尝试 |
| `sandbox_action_failures` | 被二次安全门拒绝、沙箱判重/不支持/目标非法，或结果失败的行动次数 |
| `learning_updates` | 成功应用到学习账本、且非重复编号的反馈次数 |
| `learning_duplicates` | 重复 `outcome_id` 被幂等吸收的次数，不推进编号、不产生更新 |
| `learning_store_failures` | 学习存储追加/恢复失败次数，同时写因果审计故障 |

`RuntimeSnapshot` 相关字段：`sandbox_zones`（四区绝对水位，未配置沙箱为 `None`）、`learning_entries`（当前情境条目数）、`learning_updates`（累计成功应用次数）、`learning_progress_bp`（最近一次指导的慢误差 − 快误差进度基点）。

### 13.2 审计事件

- `KIND_SANDBOX_EVENT`：沙箱四区注入事件，载荷为事件码、注入量与证据令牌。
- `KIND_ACTION_OUTCOME`：行动结果，载荷为沙箱本地 outcome_id、目标进度增量、成功位与动作码（高低 16 位分装）、证据令牌；失败结果以动作码高 16 位、错误枚举低 16 位记录。
- `KIND_LEARNING_UPDATED`：学习账本更新，载荷为跨会话反馈编号、进度基点、是否重复、证据令牌，父节点为对应世界行动事件。
- `KIND_DRIVE_CHANGED`：驱动四区随沙箱镜像批量落盘后的变化事件。
- `KIND_AUDIT_FAULT`：沙箱/学习/目标存储故障，载荷含记录编号与错误码。

### 13.3 提交与故障语义

行动提交顺序为：学习预览 → 追加幂等候选更新 → 驱动与目标进度/完成在副本账本内批量落盘 → 学习账本 apply → 回写真实沙箱。学习追加或目标提交失败时不回写真实沙箱与热目标账本，热学习编号不推进；学习账本 apply 位于目标提交之后，若 apply 失败则目标可能已提交（preview 已校验，正常路径不应触发），真实沙箱仍不回写。学习存储可能已保留候选 N（热账本仍为 N−1），重试时按编号逐项校验、幂等吸收，同反馈可安全重试，不会触发 `DuplicateAction`。若在学习追加后、目标提交前崩溃，重启会恢复学习 N，但目标进度可能丢失且不会自动重放，这是避免重复计奖的 at-most-once 选择。候选 N 写入后若目标被 abandon/切换或原动作已不可重试，可能持续阻塞后续不同动作；此时必须显式恢复或人工处置。M39.2 已落地显式处置：追加 `C,` 候选处置行（`Prepared`/`Aborted`/`Committed`/`ManualRequired` 四类状态加纯数值原因 code），中止只追加不删原 `U` 行，处置记录上限 `MAX_LEARNING_DISPOSITIONS = 64`（终态优先淘汰，活跃 `Prepared` 必须保留）；候选已压缩进条目镜像时只能记 `ManualRequired`，需显式重写快照。运维排查时应先看 `learning_store_failures` 与 `KIND_AUDIT_FAULT`，再核对沙箱 `last_action_id` 是否仍为初始值；不要在失败后手动补发同一行动，重试由存储编号幂等吸收重复候选。

### 13.4 文件学习存储

`FileLearningStore` 文件头为 `FASTI-LEARNING-V1`，条目镜像 `E,` 行、追加更新 `U,` 行、M39.2 候选处置 `C,` 行；追加按行同步，快照替换走临时文件 + `sync_all` + 原子 rename；追加日志达到 `COMPACT_JOURNAL_LINES = 1_024` 行后 best-effort 压缩为条目镜像，压缩失败保留高水位并在下次追加再试。M39.3 起压缩失败不再被吞掉：只读健康度 `Runtime::learning_compaction_health()` 透出 `journal_lines`、`compaction_failures`、`consecutive_compaction_failures`、`last_failure_code` 与 `at_hard_bound`；未压缩 `U` 行数达硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096` 时先给一次压缩恢复机会，仍达界则拒绝新追加并记 fault（fail-closed，不静默丢弃）；失败计数是本实例的、不跨重启，`journal_lines` 重启后按文件实际 `U` 行数重算，上界本身仍然生效。M39.6 起该健康度已接入 autonomy 报告（`max_learning_journal_lines` 跨重启取最大、`max_compaction_failures` 各会话最大值、`learning_at_hard_bound` 任一会话达界）并进入 `passed`，`scripts/soak.sh` 另有显式断言；仍无外部监控/告警通道。跨会话启动时调用 `Runtime::restore_learning()` 恢复学习水位与条目；沙箱本身不持久化，本地编号重启后从 1 开始。M33 后，长时间运行的默认 soak 由 Sleep 控制窗口在进程内有界恢复 Sandbox Resource 和躯体能量，不再依赖定时外部燃料兜底；外部 `inject_sandbox_event(Resource, ...)` 与 `Runtime::restore_energy(...)` 仍保留给真实环境适配器或运维慢路径。Sleep 恢复不创建沙箱 outcome、不推进 action id、不写学习样本。

【工程约束】学习文件仍属于 L5/独立维护进程持久化边界，不进入 L0/L1；同一学习文件必须维持单写者。沙箱是纯内存确定性假实现，不接大模型、自然语言、网络、真实机器人、多智能体或多写者；不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。

### 13.5 M34 分层记忆与 Memory 文件端口（当前 V4）

`FileMemoryStore` 当前检查点头为 `FASTI-MEMORY-V4,{last_task_id},{schema_version},{next_provenance_seq}`（`schema_version` 必须等于 `STABLE_PROVENANCE_SCHEMA_VERSION`、`next_provenance_seq` 必须非 0，否则 `PortError::Corrupted`）。正文按前缀分派：`P,` provenance journal 行、`M,` 记忆行（带 provenance seq 引用，重复 `id` 即 `Corrupted`）、M42c 的 `R,`/`G,`/`S,` 成长行与 M43 的 `IV,`/`IE,`/`IC,`/`IN,`/`IT,` 身份行；未知前缀、字段数不符、未知 code、重复或断序 seq 一律 fail-closed。V1（无头 legacy 行）、V2、V3 旧文件仍可读：首次 consolidation 时保留 legacy source，写临时文件 + sync + 原子 rename，并生成与原文字节一致的 `.v4-migration-backup`，迁移失败不覆盖原文件。类型编码仍为 Episodic=0、Semantic=1、Procedural=2、Relational=3；重启后按 `(time_ns, id)` 恢复顺序，并重建 kind/time、content、evidence、parent、relation 索引。V3 八字段（`id,time_ns,kind,content,strength_bp,evidence_id,parent_event_id,relation_key`）是 legacy 兼容面：旧 V2/V1 五字段行允许以零证据 legacy Episodic 迁移；新生产记录必须带非零 evidence_id 和非零 parent_event_id，Relational 必须带非零 relation_key，其他类型 relation_key 必须为零。非法证据、父事件或关系键按 `PortError::Corrupted` 处理。

运维查询可走 Runtime 只读记忆组合方法：按类型和时间召回、按 evidence_id 召回、按 relation_key 召回；新增审计事件 `KIND_MEMORY_EVIDENCE_RECALLED=40`、`KIND_MEMORY_RELATION_RECALLED=41`。Runtime 是唯一记忆写入口，目标/决策/注意/行动叶子模块不得直写文件或内存记忆存储实现；记忆存储失败沿用 fault 隔离，只记录统计和审计故障，不阻断闭环。

【工程约束】M34 content 仍是 `u64` 工程 token/packed key，不保存自然语言正文、大对象或向量。Semantic 不是词义理解，Procedural 不复制 LearningLedger 的奖励/EMA/置信度，Relational 不是信任、亲近、他者信念或关系评价。当前没有遗忘策略、读后写版本链、语义冲突仲裁或完整离线巩固；记忆文件继续遵守单写者、确定性逻辑时钟和审计重放边界。

### 13.6 M35 最小自我快照

`SelfModel` 是 Runtime 内部结构，外部运维或其他叶子模块只能通过 `Runtime::self_model_snapshot()` 拿只读克隆，或通过 `Runtime::query_self_model(query_key)` 走审计查询；不存在外部直写自我状态的端口。快照包含 Active/Suspended goal ID、当前动作引用、LearningLedger 情境能力引用、Episodic/Procedural 经验引用、连续性版本、修订版本、最后原因码、证据 ID 和父事件。能力引用上限 8、经验引用上限 16、内存修订日志上限 32。

活修订入口只来自决策动作、沙箱动作结果、目标过渡和进度见证四类既有事实路径。新增事件 `KIND_SELF_MODEL_UPDATED=42`、`KIND_SELF_MODEL_QUERIED=43`，模块码 `MODULE_SELF=15`；证据或父事件为零的修订被拒绝，累加 `self_model_faults` 并写 `KIND_AUDIT_FAULT`。重启后不读取自我磁盘文件，而是从 GoalLedger、LearningSnapshot 和 MemoryRecord 高水位重建；当前动作置空，内存修订窗口清空，不伪造在途动作。

【工程约束】自我快照只保存引用编号和有界摘要，不复制记忆正文、学习 EMA/奖励账本或目标全文；它不进入 Decision 价值账本，不产生 self/relationship benefit 权重。运维排查时应先核对快照引用是否能回链到目标过渡、学习 outcome 或记忆 evidence，再看 `self_model_faults` 和自我更新/查询事件；不要把引用视图误读为人格、情绪、自尊、身份核心、主观体验或自我意识。他者信念、意图猜测、信任、亲近、关系权重和声誉模型留 M36，当前不得在自我快照中新增关系评价字段。

### 13.7 M36 他者派生视图

`OtherModel` 是 Runtime 内部结构，外部运维或叶子模块只能通过 `Runtime::other_model_snapshot()` 拿只读克隆，或通过 `Runtime::query_other_model(query_key)` 走审计查询；不存在外部直写他者状态的端口。快照包含身份引用、行为证据引用、Observation 假设、支持/反例计数、置信度、关系权重、最后证据 ID 和父事件。身份上限 16、每身份假设上限 8、每身份证据引用上限 16、最近证据上限 32；陈旧阈值 100,000 ns，每次衰减步长 500 bp。

活行为证据入口只来自已通过 WorldBoundary 校验的 Other 世界事件；`record_other_counter` 是 Runtime 内部受控反例入口，当前尚未接到 live 动作结果链路。新增事件 `KIND_OTHER_MODEL_UPDATED=44`、`KIND_OTHER_MODEL_QUERIED=45`，模块码 `MODULE_OTHER=16`；零 observer、零证据、零父事件、零关系键或非法 role 被拒绝，累加 `other_model_faults` 并写 `KIND_AUDIT_FAULT`。重启后不读取他者磁盘文件，而是从 Relational 记忆按关系键重建身份与证据引用；无效 Relational 记录不计入身份，但计入 fault 统计。

【工程约束】他者快照只保存引用编号、有界计数和 bp 纯值，不复制记忆正文、不调整记忆强度，也不回写 `SelfModel`。运维排查时应先核对 `relation_key`、evidence_id、parent_event_id 是否能回链到 Relational 记忆或世界事件，再看 `other_model_faults` 与他者更新/查询事件；不要把快照误读为读心结论、必然信念/意图、情绪定性、信任度、亲近度、好感度、声誉排名或人格标签。Belief/Desire/Intention/Emotion 是空假设槽位，不从单条行为证据推断；反例修订属于进程内派生视图，不新增他者磁盘家族，重启只从已持久化 Relational 支持证据重建。关系权重只进入 `Observe` / `RequestConfirmation`，不放宽 ActionGate、WorldBoundary、沙箱二次门、M30 躯体保护或威胁处置；社会镜映、评价来源分级、冲突仲裁和自我校准留 M37。

### 13.8 M37 社会镜映修订层

`SocialMirrorModel` 是 Runtime 内部进程内结构，外部运维或叶子模块只能通过 `Runtime::social_mirror_snapshot()` 获取只读克隆，或通过 `Runtime::query_social_mirror(query_key)` 走审计查询；写入口只有 `record_social_mirror()`，回滚入口只有 `rollback_social_mirror()`。当前命题上限 16、recent revision 上限 32、每来源证据引用上限 16；候选必须带 Other 身份、非零 evidence_id、parent_event_id、内容 token、方向、来源等级、权重、置信度、原因码和偏差 mask。

新增事件 `KIND_SELF_MIRROR_UPDATED=46`、`KIND_SELF_MIRROR_QUERIED=47`，模块码复用 `MODULE_SELF=15`。更新事件 payload 记录 revision、relation_key、area/计数/冲突/原因 packed word 和 evidence_id；查询事件记录 query_key、active_count、held_count、conflict_count，不写快照正文。零 observer、非 Other observer、非法 area、零 target/content/direction/evidence/parent、缺失身份或未知证据均拒绝并累加 `social_mirror_faults`；Countered 来源是有效但不可采信候选，记 Rejected，不等同 malformed fault。

运维排查顺序：先在 M36 Other 快照中核对 relation_key 和证据是否存在，再核对 source_grade、weight/confidence、bias mask、disposition/reason 和 conflict 状态；涉及回滚时，沿新 revision 的 evidence_id/parent_event_id 找到回滚审计事件，再通过 source ref 的原始证据回到 Other/Relational 事实链。文件重启后 proposition、recent 和 next proposition id 必须清空，只保留从 Self/Other 高水位恢复的 continuity；若重启后仍看到旧社会候选，应视为持久化边界异常。

【工程约束】社会镜映不是事实账本，不写 Goal、Learning、Memory、SelfModel、OtherModel、Somatic 或 Endocrine，不新增社会镜映文件、磁盘 DTO、网络、线程、异步 worker 或外部账号。DecisionContext 只携带 Accepted/PartialAccepted 活跃候选的只读引用，DecisionEngine 不用它调整收益或安全门。不要把该视图解释成读心、人格、情绪、信任度、亲近度、好感度、声誉分、自尊、身份核心或自我意识；Projection/Stereotype 仅为保留槽位，当前没有主动偏差检测账本。

## 14. M25–M38 自主闭环 soak 运维

### 14.1 运行入口

`fasti-autonomy` 是独立验收工位，不是 L0/L1 常驻服务。M38 后优先使用固化脚本，避免手工命令和 CI 断言漂移：

```bash
# PR 级短烟测：sandbox 20k + autonomy 1000 tick
./scripts/ci-smoke.sh

# Release 级完整验证：全量测试、长 benchmark、maintenance/IPC 和短 smoke
./scripts/verify.sh

# Release 级长稳证据：1800 秒 realtime + 18000 tick 无睡眠 deterministic replay
./scripts/soak.sh
```

需要单独复跑时，可直接使用与 `ci-smoke.sh`、`soak.sh` 一致的命令：

```bash
cargo run --release -p fasti-autonomy -- --ticks 1000 --tick-ms 20 --restart-ms 140 --decision-ms 40 --goal-cooldown-ms 500 --progress-sec 3600 --state-dir /tmp/fasti-autonomy-smoke
cargo run --release -p fasti-autonomy -- --duration-sec 1800 --tick-ms 100 --restart-sec 300 --decision-ms 1000 --goal-cooldown-sec 45 --progress-sec 60 --state-dir /tmp/fasti-autonomy-soak
cargo run --release -p fasti-autonomy -- --ticks 18000 --tick-ms 100 --restart-sec 300 --decision-ms 1000 --goal-cooldown-sec 45 --progress-sec 60 --state-dir /tmp/fasti-autonomy-replay
cargo run --release -p fasti-autonomy bench --iterations 20000 --state-dir /tmp/fasti-autonomy-bench
```

状态目录包含 `memory.fasti`、`goals.fasti`、`learning.fasti`。同一状态目录必须维持单写者，不得同时运行两个 soak 或多个 Runtime 写入。`soak.sh` 为 realtime 与 deterministic replay 使用两个独立 state 目录，归档既有三类状态文件，不新增磁盘 DTO 或文件家族。

### 14.2 报告字段

stdout 输出一行 JSON，stderr 按 `--progress-sec` 输出进度。重点字段：

- 墙钟与逻辑时钟：`restarts`、`logical_duration_ms`、`wall_duration_ms`、`tick_overruns`、`max_tick_us`；
- 目标与行为：`accepted_goals`、`completed_goals`、`abandoned_goals`、`completed_transitions`、`lost_goals`、`duplicate_completions`；
- 运行计数：`world_events`、`decisions`、`sandbox_actions`、`learning_updates`、`attention_sleeps`；
- M38 活性字段：`last_progress_tick`、`max_progress_gap_ticks`、`progress_windows`、`stalled_windows`、`liveness_window_ticks`、`max_allowed_progress_gap_ticks`；
- M35–M37 模型 fault：`self_model_faults`、`other_model_faults`、`social_mirror_faults`；
- 其他故障：`audit_faults`、`sandbox_action_failures`、`goal_store_failures`、`learning_store_failures`、`memory_write_failures`、`decision_safety_denied`；
- 容量与资源：`max_queue_len`、`max_output_len`、`max_audit_len`、`max_goal_len`、`max_memory_len`、`max_learning_entries`、`max_rss_kb`、`max_state_bytes`；
- M39.6 压缩健康与自描述上界：`max_learning_journal_lines`、`max_compaction_failures`、`learning_at_hard_bound`；上界 `bound_queue_len`、`bound_output_len`、`bound_audit_len`、`bound_goal_len`、`bound_memory_len`、`bound_learning_entries`、`bound_rss_kb`（`MAX_RSS_KB = 64 MiB`）、`bound_state_bytes`（`MAX_STATE_BYTES = 4 MiB`）、`bound_learning_journal_lines`（`COMPACT_JOURNAL_LINES = 1_024`）；
- 重放与裁决：`trace_hash`、`final_zones`、`passed`。

正常 soak 的 `passed=true` 要求：至少完成 1 个目标、0 丢失、0 重复完成、行动与学习非零、各容器不超过容量、0 审计/存储/沙箱行动故障、三类模型 fault 为 0，且 `max_progress_gap_ticks <= max_allowed_progress_gap_ticks`；M39.6 起还要求 `max_rss_kb <= bound_rss_kb`、`max_state_bytes <= bound_state_bytes`、`max_learning_journal_lines <= bound_learning_journal_lines`、`max_compaction_failures == 0` 且 `learning_at_hard_bound == false`。故障注入测试单独验证 `passed=false` 的故障场景不会崩溃，并检查 `KIND_AUDIT_FAULT`。

【工程约束】`stalled_windows` 是观测值，不是“必须为 0”的硬门槛；硬门槛看最大无进展间隔。M38.6 默认 18,000 tick soak 的 `stalled_windows=54`，但 `max_progress_gap_ticks=69`，小于阈值 500。`tick_overruns` 表示某个墙钟 tick 的实际耗时超过配置间隔，是宿主调度/文件 I/O 尾延迟证据，不进入语义状态；不得通过删除 sleep、跳过审计或降低门控来清零。`trace_hash` 只证明相同逻辑脚本可重放，不证明主观体验、人格或自我意识。

M38.6 当前 30 分钟 soak 基线：18,000 tick、5 次重启、866 次 sandbox action 与 866 次 learning update、40 目标全完成、0 丢失/重复/模型 fault；共同 trace hash 为 `2679075127728463834`，最大状态文件 124,147 B，最大无进展 gap 为 69/500。本地 realtime 本次 `tick_overruns=0`、RSS 3,128 KB；GitHub realtime 如实验证到 `tick_overruns=7`、最大 tick 242,381us、RSS 5,780 KB，报告仍为 `passed=true`。两类环境的差异按平台观测值归档，不外推为硬实时承诺。

M25 历史 30 分钟基线保留作演进对照：18,000 tick、5 次重启、1,077 次行动与学习、40 目标全完成、0 丢失/重复/故障，峰值 RSS 2,404 KB、状态文件 139,562 B，并记录 3 次 tick 超时、最大 tick 198.109 ms。该组数值代表 M25 当时脚本和实现，不再作为 M38.6 默认门禁读数。

### 14.3 M38.6 artifact 与 manifest

`scripts/soak.sh` 在 artifact 目录写入：

- `soak-realtime.json` / `soak-realtime.stderr.log`；
- `soak-deterministic.json` / `soak-deterministic.stderr.log`；
- `state-realtime/` 与 `state-deterministic/` 下的 `goals.fasti`、`learning.fasti`、`memory.fasti`；
- `manifest.json`：UTC 时间、git commit、tick 参数、完整复现命令、Rust/Cargo/uname/Python/平台信息，以及每个证据文件的字节数和 SHA-256。

GitHub Release Gate 使用 `actions/upload-artifact@v7.0.2` 上传证据，`if-no-files-found=error`、保留期 30 天。运维复跑时应先核对 manifest 中的 commit、命令和文件哈希，再比较两份 JSON 的语义字段与 trace hash；墙钟、RSS、stderr 时间戳允许随平台不同而变化。

### 14.4 重启与恢复排查

- 重启时驱动先消费新增审计并汇总统计，再重新打开三份文件存储，调用 `restore_memory`、`restore_goals`、`restore_learning`，最后把逻辑时钟推进到重启前水位。
- 若重开目标文件返回 `Corrupted`，保留现场并检查是否为完整坏行；只有末行撕裂可按规则恢复。M25 已修复「紧凑快照后继续追加 `T` 行」的合法格式被误判问题。
- 沙箱四区不持久化，重启后从固定初始水位开始；`final_zones` 只代表最后一个会话段，不代表整个 soak 的沙箱历史。
- 若 `tick_overruns` 持续增长，先检查文件系统延迟、磁盘空间和同机负载，不要通过跳过恢复或关闭审计来掩盖。
- 若行动与学习计数停滞而逻辑时钟仍推进，先检查 `attention_sleeps`/`decisions_slept`、躯体能量和 Sandbox Resource 水位。M33 默认闭环应通过内部 Sleep 有界恢复；如果睡眠计数为 0 且能量/资源持续下降，再检查 Decision 低能量门控、Attention 睡眠窗和审计中的内部恢复 marker。历史 M25 的外部燃料回补已不再是默认 soak 依赖。
- 若 `stalled_windows` 非 0，不立即判失败；先核对 `max_progress_gap_ticks` 是否小于等于 `max_allowed_progress_gap_ticks`，再看最后进度 tick 和 goal/action/learning 计数。只有超阈值、最后无进展或目标丢失才构成失败。
- 若 `self_model_faults`、`other_model_faults` 或 `social_mirror_faults` 非 0，按对应审计事件检查零证据、零父事件、非法 Other 身份、候选引用断裂或重启重建缺口；这些字段是工程 fault，不输出人格、读心、自尊、信任排名或关系历史结论。
- 若 realtime 与 deterministic replay 的 `trace_hash`、语义计数或三份状态文件 SHA-256 不一致，保留两个 state 目录和 stderr，禁止只重跑覆盖；先核对命令参数、代码 commit、manifest 哈希和是否存在平台时间/路径泄漏到确定性状态。
- 若 Release Gate artifact 缺失，检查 workflow 是否使用工作区相对路径 `target/soak-artifacts/release-gate`，并确认 upload 步骤 `if: always()` 与 `if-no-files-found=error`；不要把平台临时目录表达式写入门禁 env。

### 14.5 能量恢复慢路径与 M33 内部睡眠恢复

`Runtime::restore_energy` 只用于真实环境适配器、维护或运维脚本，不进入 L0/L1。它拒绝负数和非有限值，按 100% 饱和恢复，并写 `KIND_SOMATIC_CHANGED` 审计。M33 后默认 autonomy soak 不再每 5 秒回补 5,000 bp Resource 与 40.0 躯体能量，而是由 Sleep 在 Runtime 内部有界恢复：躯体每次最多 25 个百分点 energy，Sandbox Resource 每次最多 1,500 bp。不要把定时器直接当内生动机，也不要把外部慢路径塞进认知 tick；外部注入只能代表经环境边界接入的真实资源或运维动作。

【工程约束】`fasti-autonomy` 的文件读写发生在慢速验收/运维路径，不进入 L0/L1。该工位不提供网络服务、认证、多租户、多写者或断电级持久化承诺；30 分钟 soak 只代表当前脚本、云主机/GitHub Runner Linux 环境和本次基准。活性、fault、RSS、stalled window、tick overrun、trace hash 与 manifest 都是工程遥测或证据链字段，不是心理标签、生物机制、自我意识宣称或门槛 8 的替代证据。

## 15. M39 单写者持久化边界与沙箱不持久化口径

本节是 M39.5 冻结的运维口径，与正本 `SPEC-PERSIST-01`、`SPEC-PERSIST-02` 和 `docs/component-registry.md` §3.2、§3.8 一致。**不改任何行为**，只把既有边界写成可复核条款。

### 15.1 三状态文件与单写者边界

- 状态目录只包含 `memory.fasti`、`goals.fasti`、`learning.fasti` 三个主状态文件；**不新增第四个主状态文件**（`identity.fasti`、`prepared.fasti`、`sandbox.fasti` 等一律禁止）。
- 状态文件名只在组合根（`crates/fasti-autonomy/src/lib.rs`）出现；文件内容只经 `FileMemoryStore`、`FileGoalStore`、`FileLearningStore` 三个存储端口实现写入。Runtime 组合根自身不直写文件；L6、语言解释器、外部 adapter、leaf module、测试脚本与基准夹具都不得直写状态文件。
- 组合根只允许创建/删除自己创建的目录（state 目录与 `autonomy-bench-<pid>` 夹具目录），不写任何文件内容；`fasti-bench` 只在 `std::env::temp_dir()` 写合成夹具（`.txt` / `.tasks`），不命名任何 `.fasti` 状态文件；`fasti-maintenance` 监督器与 `fasti-maintenancectl` 只写 PID、状态与日志文件。
- 部署侧仍必须维持单写者：同一状态目录不得同时运行两个 soak、两个 Runtime 或一个 Runtime 加一个维护进程。本系统不提供多写者锁、fencing、网络服务、认证、加密或多租户隔离。
- 静态复核入口：`cargo test -p fasti-core --test m39_boundary_tests`（8 项）。它按「字面量命名 × 写文件 API」交叉判定，**不覆盖运行时动态拼接的路径**（例如从配置读入的状态文件名）；该缺口由上面的部署约束承担。

### 15.2 无跨文件事务与跨文件不一致的显式处置

- 三个文件之间**没有跨文件事务、WAL 或两阶段提交**。一次沙箱动作的落盘顺序是：预览 → 追加学习更新（`learning.fasti` 的 `U` 行）→ 提交结果账本（原子替换 `goals.fasti`）→ 学习 apply（纯内存）→ 回写沙箱（纯内存）。崩溃可能停在「学习候选行已落盘、目标未提交」的窗口里。
- 跨文件不一致只做**只读检测**：`Runtime::cross_file_watermark_report()` 返回 `Result<CrossFileWatermarkReport, PortError>`，只读缓存快照、journal 行、处置记录与目标快照，**不写状态、不发审计事件、不改统计**。关键字段：`checked_rows`（纳入校验的学习更新行数）、`unverifiable_rows`（目标迁移历史窗口未覆盖、无法判定的行数）、`aborted_rows`（已有 `Aborted` 处置记录而排除的行数）、`learning_ahead_of_goals`（是否检出「学习侧已应用、目标侧无对应迁移」）、`orphaned_outcome_id`（首个孤儿更新编号，0 表示无）。
- **只检测不修复**：本系统不自动回滚、不自动补写、不静默丢弃。`learning_ahead_of_goals=true` 或 `orphaned_outcome_id != 0` 时，处置方式是显式重写快照或人工处置；在此之前孤儿行永久可见。
- 判定范围有限：只校验「成功且必然产生进度迁移」的组合（`expects_goal_transition`）；`Observe` 作用于非 Exploration 目标等合法零进度组合不校验，宁可少查几行也不误报。journal 压缩后 `U` 行消失 → `checked_rows` 减少；目标迁移历史截断窗口外的行计入 `unverifiable_rows`。
- 学习侧另有只读健康度 `Runtime::learning_compaction_health()`（`journal_lines`、`compaction_failures`、`consecutive_compaction_failures`、`last_failure_code`、`at_hard_bound`）；硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096` 触发即拒绝追加并记 fault，不静默丢弃。M39.6 起压缩健康已接入 autonomy 报告并进入 `passed`（`max_learning_journal_lines`、`max_compaction_failures`、`learning_at_hard_bound`），`scripts/soak.sh` 另有显式断言；仍无外部监控/告警通道。

### 15.3 沙箱与躯体不持久化

- 沙箱四区与躯体能量、完整性、疲劳、睡眠压力是**纯内存热状态**，不写任何状态文件、不进任何磁盘 DTO；重启由组合根固定重建（沙箱回初始水位、躯体回初始值、沙箱本地 `outcome_id` 从 1 开始）。
- **重启前后行为不连续是设计选择，不是缺陷**：沙箱是环境代理而不是个体记忆，持久化它会把环境状态误当内部状态，并让「重启不双学、不双完成」的验证复杂化。跨会话连续性只由三个账本的水位承担。
- 排查时不要把 `final_zones` 当作整个 soak 的沙箱历史（它只代表最后一个会话段），也不要把重启后的水位回落当作恢复失败。外部 `inject_sandbox_event` 与 `Runtime::restore_energy` 只是环境适配器或运维慢路径，不构成持久化。
- 证据：`crates/fasti-core/tests/m24_runtime_tests.rs` 的 `learning_restores_across_sessions_while_sandbox_restarts_from_one`、M39.4 真实子进程 SIGKILL drill（`crates/fasti-core/tests/m39_crash_drill_tests.rs`）与 M39.5 静态边界测试。

### 15.4 未成立项（不得在后续文档中升格）

- 三个文件都没有 schema 版本号字段（版本即 header 字符串），该缺口未补齐。
- 无跨文件事务；跨文件检测只检测不修复；内存端口不保留 journal 明细。
- M39.4 的撕裂尾行由子进程写半行后 SIGKILL 构造，磁盘状态与真实撕裂一致，但不是中断真实 write 系统调用所得；`goals.fasti` 生产写入走原子替换，撕裂尾行只可能来自外部损坏。
- 本节只证明工程上可引用、可审计、可重放、可回滚；不证明记忆可靠性、断电级持久化、人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8。

## 16. M39.6 资源上界与压缩健康运维口径

本节是 M39.6 冻结的运维口径，与 `prototype/m2/benchmarks/2026-12-05-m39.6-soak-bounds.md` 和工单 `M39-WORK-ORDERS.md` §10.5 一致。

### 16.1 上界由报告自描述

- `AutonomyReport` 自带 9 个 `bound_*` 字段（队列、输出、审计环、目标、记忆、学习条目、RSS、状态字节、学习 journal 行）与 3 个采样字段（`max_learning_journal_lines`、`max_compaction_failures`、`learning_at_hard_bound`）。运维与脚本一律读报告里的上界，不要在 shell 或文档里另抄一份数，避免双份漂移。
- 上界常量：`MAX_RSS_KB = 64 * 1024`（64 MiB）、`MAX_STATE_BYTES = 4 * 1024 * 1024`（4 MiB）、`bound_learning_journal_lines = COMPACT_JOURNAL_LINES = 1_024`（不取硬上界 4 096：采样水位超过 1 024 就等于压缩失败，必须红）。
- 上界与压缩健康已进入 `passed`，因此 ci-smoke、短 soak 与全部 autonomy 测试都受同一组约束，不只长 soak 才检查。

### 16.2 soak 脚本断言与 manifest

- `scripts/soak.sh` 的 python 段新增 9 组 `max_* <= bound_*` 显式断言与压缩健康断言（journal ≤ 上界、压缩失败 == 0、未达硬上界），语义一致性字段同步增加 12 个；manifest 新增 `resource_bounds`（measured vs bound）与 `compaction_health` 两段，`files` 仍逐文件字节数加 SHA-256。
- `SOAK VERIFY` 打印行增加 rss、state_bytes、journal_lines 与 compaction_failures，便于人工一眼核对。

### 16.3 实测与余量

- 1800 秒口径（18 000 tick）本地实测：RSS 4 820 KiB / 65 536 KiB、三状态文件 250 460 B / 4 194 304 B、journal 866 / 1 024、压缩失败 0、未达硬上界；远端 Release Gate run `47473655974` 实测 RSS 7 004 KiB，其余一致。
- 状态文件分解：`goals.fasti` 14 050 B + `learning.fasti` 60 751 B + `memory.fasti` 175 659 B = 250 460 B。
- 余量是拍板值不是推导值：容量配置（目标上限、记忆上限、学习条目上限、审计环容量、tick 频率）调整后必须重新复核上界。

### 16.4 排查顺序

- `passed=false` 且 `max_rss_kb` 或 `max_state_bytes` 超界：先确认同机没有并发 soak、状态目录没有被两个写者共享，再看容量配置是否被调大。
- `max_learning_journal_lines > bound_learning_journal_lines` 或 `max_compaction_failures > 0`：按 `last_failure_code` 查磁盘只读挂载、空间不足或权限抖动；不要手工删 `U` 行或改写 `learning.fasti`。
- `learning_at_hard_bound=true`：闭环会按设计拒绝追加并记 fault；磁盘恢复后下一次追加即可压缩成功并继续，不要用外部脚本强行清日志。

### 16.5 未成立项（不得在后续文档中升格）

- 1800 秒口径 soak 未触发压缩路径（journal 峰值 866 < 1 024），压缩成功/失败/硬上界路径仍只由 M39.3 单测与 `crates/fasti-core/tests/m39_compaction_tests.rs` 覆盖。
- `max_compaction_failures` 不跨重启；1800 秒是单次采样不是长稳结论；wall-clock 量（`tick_overruns`、`max_tick_us`、`wall_duration_ms`）不进语义一致性比对。
- 压缩失败仍无外部监控/告警通道；本节只证明工程上可引用、可审计、可重放、可回滚。

## 17. M44 长期关系可观测性运维口径

本节是 M44.6 冻结的运维口径，与正本 `SPEC-REL-01` 至 `SPEC-REL-04`、`SPEC-OBS-01`、工单 `M44-WORK-ORDERS.md` §10.5 与收口记录 `M44-CLOSURE-2026-12-05.md` 一致。**不改任何行为**，只把既有只读报告与独立对照脚本写成可复核条款。

### 17.1 只读报告入口（随 autonomy 报告产出）

- `Runtime::other_recovery_report()`：对每个持久 `relation_key` 给出六个封闭原因码（结构性恒置 `SUPPORT_ONLY`、`DECAY_NOT_PERSISTED`、`THREAT_NOT_PERSISTED`；条件性 `IDENTITY_EVICTED_BY_CAP`、`EVIDENCE_ABOVE_CAP`、`COUNTER_IN_MEMORY_ONLY`）与恢复值。**只读**：零 IO、不改输入、不发审计事件、不扩记忆 schema、不新增持久字段、不自动修复。已进 `RuntimeStats` / `AutonomyReport`，但**不改 `passed` 判定**。
- 身份 scope 跳变：只读模块 `identity_scope_jump.rs` 给五个封闭原因码（结构性 `MIRROR_NOT_PERSISTED`、`SANDBOX_NOT_PERSISTED`；条件性 `MIRROR_REBUILD_CLEARED`、`SANDBOX_CONFIG_CHANGED`、`VALUES_SUPPRESSED`），计数在 `runtime.rs`（M43 静态边界禁止白名单外模块出现 `IdentityOwnershipRegistry` 字样）。ci-smoke 报告里的对应字段为 `identity_scope_boundaries` / `jumps` / `reason_union`。
- 关系衰减节奏：`OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s，**拍板值不是推导值**）、`OTHER_DECAY_STEP_BP = 500`、`OTHER_STALE_AFTER_NS = 100_000`。同一段时长不重复扣减（per-identity `decay_periods_applied` 幂等，`delta = age / PERIOD − applied` 饱和减法），不足一个完整周期只置 `Stale`、不动数值，新证据清零已应用周期计数，溢出饱和；衰减不跨会话，重启按持久证据重算并把已应用周期计数归零。调参必须沿用逻辑时钟刻度，并回写 `M36-WORK-ORDERS.md` §7.1 的口径指针。

### 17.2 关系条件对照脚本（按需运行，不在 CI 内）

- 入口：在 `prototype/m2` 下执行 `bash scripts/m44-relationship-contrast.sh`。脚本 `mkdir -p` 状态目录，并把状态文件路径用 `--state-file` 传给 `cargo run -p fasti-bench --bin relationship-contrast`；因此对照二进制内零 `.fasti` 文件名字面量、零写文件 API，这是 M39.5 冻结边界 8 项全绿的前提。
- **不在任何 CI 工作流内**：`ci-smoke.sh`、`ci.yml`、`release-gate.yml` 均未引用该脚本，`ci-smoke.sh` 与 `ci.yml` 在 M44 未改。不要把它加进 §7 的必跑验证命令清单，也不要把它的哈希与 ci-smoke 的 trace hash 混用或互相比较（两者口径不同）。
- 断言口径：两次运行 `contrast_trace_hash` 必须逐位一致（M44.5 实测 `3837772919514919279`，`audit_events=117`）；四条件（observer 23/24/25/26，支持/反证 3/0、3/2、2/2、1/0）谨慎类候选 `total_benefit` `[4800, 3800, 3300, 3800]`、关系账本 `[1500, 500, 0, 500]`、非谨慎类关系账本恒 0、所选计划关系账本逐条等于该 key 权重、跨会话恢复权重 `[1500, 1500, 1000, 500]`、`reason_union=7`。
- `final_action_kind_differs=false` 是**实测事实而非失败**：关系账本只进入谨慎类候选的 `total_benefit`，在给定基线下不足以翻转 disposition。对照只要求「差异与归因可审计」，不要求「行动必然不同」；若某次运行出现行动种类差异，必须给出可复现证据与原因，不得只写「未观察到」。

### 17.3 排查顺序

- 对照脚本失败（exit≠0 或哈希不一致）：先确认同机没有并发运行、状态目录没有被两个写者共享，再确认 `crates/fasti-bench/Cargo.toml` 的 `default-run = "fasti-bench"` 未被改动（缺失会让 `cargo run -p fasti-bench` 二进制歧义、ci-smoke `exit=101`），最后才看代码。
- 哈希漂移但 exit=0：按 `reason_union` 与各条件的关系账本定位是哪一条读数变了；不要用手工改写 `memory.fasti` 的方式「对齐」哈希。
- `other_recovery_report()` 出现 `EVIDENCE_ABOVE_CAP` 或 `IDENTITY_EVICTED_BY_CAP`：**只报不修**（M44 不实施修复，归 M45）。不要为了消掉原因码而调大容量或改 schema。
- 出现 `SUPPORT_ONLY` / `DECAY_NOT_PERSISTED` / `THREAT_NOT_PERSISTED`：这是结构性设计口径（支持证据、反证、威胁值与衰减结果不跨会话），不是故障；不要试图把它们持久化。

### 17.4 未成立项（不得在后续文档中升格）

- 关系对照不在 tick 端到端层面；`decide_with_options()` 仍不应用关系权重；`growth_view()` 的 `GROWTH_VIEW_OTHER_REF` 证据指针口径待定；`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 未修。
- 社会镜映持久化未做；对照脚本的入口前置条件（状态目录须已存在）无只读守卫；对照脚本不进任何 CI 工作流。
- 外部长期观察协议**只立项不实现**（`M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`）：不接外部平台、不自动上报、无真实人类观察数据、无任何观察记录；门槛 8 仍无任何结论。
- 关系权重、关系账本、封闭原因码、scope 跳变计数与对照 trace hash 只证明工程上可引用、可审计、可重放、可回滚；不证明关系能力、信任、依恋、亲密关系、好感、声誉、人格、情感、门槛 7 或门槛 8。

## 18. M45.4 只读状态入口与退出码语义

### 18.1 入口与用法

`fasti-autonomy status` 是**纯文件层只读体检**：不构造 Runtime、不打开任何存储端口、不写文件、不产生审计事件、不开网络端点。

```bash
# 只看状态目录
cargo run -q -p fasti-autonomy -- status --state-dir /var/lib/fasti/state

# 同时回显上一份 autonomy 报告的关键判据
cargo run -q -p fasti-autonomy -- status \
  --state-dir /var/lib/fasti/state \
  --report /var/lib/fasti/soak-realtime.json
```

`--state-dir` 必填（与 `soak` / `bench` 一致）。输出一行 JSON，固定键：`state_dir` / `files[]` / `learning_journal_rows` / `compact_journal_lines` / `max_learning_journal_lines` / `report` / `attention[]` / `corrupted[]` / `exit_code`。

### 18.2 退出码

| 退出码 | 含义 | 运维动作 |
| --- | --- | --- |
| `0` | 可继续 | 无需处置，可按 §14.1 启动 soak / Runtime |
| `1` | 需要人工处置 | 逐条读 `attention[]`；处置前不要启动 Runtime |
| `2` | 状态损坏或不可读（fail-closed） | 读 `corrupted[]`；先按 §19 备份恢复流程处理，禁止直接重跑 |

### 18.3 检查项与判定

- **存在性与字节数**：三个状态文件（`memory.fasti` / `goals.fasti` / `learning.fasti`）逐个只读。缺失 → `attention`。
- **首行 header**：只读首行前 200 字符，不解析正文。
  - `FASTI-MEMORY-V4,` / `FASTI-GOALS-V1` / `FASTI-LEARNING-V1` → `ok`。
  - `FASTI-MEMORY-V2,` / `FASTI-MEMORY-V3,` → `legacy`（`attention`：可读，但需按 §19 先备份再决定是否迁移）。
  - 其余（含 Memory V1 无头 legacy 行）→ `unrecognized`（`corrupted`）：fail-closed，需人工确认后按 §19 处置。
  - 空文件 → `attention`。
- **撕裂尾行**：末字节不是 `\n` → `attention`。**status 不修复**（修复由下一次真实 Runtime 打开时的截断路径完成）。
- **完整行数**与**学习 journal 未压缩 `U,` 行数**：`≥ 1024` → `attention`（压缩阈值）；`≥ 4096` → `attention`（硬上界）。
- **状态目录不是目录** / **文件读失败** → `corrupted`（退出码 `2`）。
- **`--report`**：只接受本工位自己产出的报告（`to_json` 无空白、键名固定，用定点扫描取值，不引入 JSON 依赖）。`passed=false`、任一 fault 计数非零、`learning_at_hard_bound=true` → `attention`；报告不可解析或不可读 → `corrupted`。

### 18.4 明确不在 status 内的项

- **跨文件水位**（`cross_file_watermark_report`）与**压缩健康**（`learning_compaction_health`）需要构造 Runtime 并打开存储端口，而 `open()` 路径会截断撕裂尾行并可能创建文件——与「零写入」冲突。两者仍由 soak 与报告提供（§16）。
- **不修复、不迁移、不压缩**：status 只检测。任何写操作都必须走 §19 的备份恢复流程或一次显式的 Runtime 运行。
- **不判定门槛、不判定人格/自我意识**：status 只报告工程状态。

### 18.5 未成立项（不得在后续文档中升格）

- status 不做跨文件事务一致性判定；不做水位漂移趋势；不产出历史基线对比。
- status 的 `report` 回显只覆盖固定键子集，不是完整报告替代品；完整判据以报告 JSON 与 `bound_*` 为准（§16.1）。
- status 不进 `ci-smoke`（ci-smoke 用真实运行产物，已由报告与 `CI_SMOKE_MANIFEST` 覆盖）；本轮只做本地实跑验证。

## 19. M45.5 备份与恢复 SOP

### 19.1 前置：单写者与只读体检

1. 停止全部写者：`fasti-autonomy`、`fasti-maintenance`、对应 systemd unit。**任何写者存活时不得备份或恢复**（单写者纪律，§15.1）。
2. 跑一次只读体检并留档：
   ```bash
   cargo run -q -p fasti-autonomy -- status --state-dir /var/lib/fasti/state \
     --report /var/lib/fasti/last-report.json | tee status-before.json
   ```
3. `status` 退出码 `2`（损坏/不可读）时**不要备份**：先按 §19.3 用既有备份恢复，或按 §19.5 判定是否为已知的时间不变量破坏。

### 19.2 备份步骤

1. 确认无写者（`pgrep -f fasti-autonomy`、`systemctl status`）。
2. 记录 `status-before.json` 与上一份报告的 `sha256sum`。
3. 复制**三个必选主状态文件 + 可选维护日志**到 `<backup-root>/<UTC 时间戳>/`，逐文件写 `MANIFEST.txt`（文件名 / sha256 / 字节数 / 首行 header 前 80 字符）。备份目录**不得**位于状态目录内。
   - 三个必选：`memory.fasti` / `goals.fasti` / `learning.fasti`；
   - 可选：`memory.fasti.tasks`（记忆维护日志，**M49.1 起纳入**）。它**只在首次接受维护批次时创建**，因此**不存在是常态**，不存在就跳过、不算备份失败；但**存在时必须一起备份**——它持有「已接受但未落盘」的维护任务，漏掉等于丢数据（§31）。
4. 备份后复核：再跑一次 `status`，退出码与 `attention[]` 应与备份前一致。
5. 保留期与产物留存见 §21。

### 19.3 恢复步骤

1. 停止写者；跑 `status` 记录当前（损坏）状态并留档，不要覆盖证据。
2. 把现有三个主文件 **与维护日志 `memory.fasti.tasks`（若存在）** 一并 `mv` 到 `<state-dir>.broken-<UTC 时间戳>/`（**不要删除**）。
3. 从备份复制三个主文件回状态目录；**备份里若有 `memory.fasti.tasks` 也必须一并复制回去**（缺它会让已接受未落盘的维护任务凭空消失）。
4. `status` 复核：退出码应为 `0`。若仍为 `1` / `2`，说明备份本身有问题，换更早的备份。
5. 连续跑两次短运行，两次都必须能加载状态：
   ```bash
   cargo run -q -p fasti-autonomy -- --ticks 200 --tick-ms 20 --restart-ms 140 \
     --decision-ms 40 --goal-cooldown-ms 500 --progress-sec 3600 \
     --state-dir /var/lib/fasti/state
   ```
   任一次出现 `restore memory|goals|learning` 或 `open ... store` 错误即视为恢复失败。
6. 两次都通过后，才恢复服务。

### 19.4 恢复演练脚本

```bash
bash scripts/backup-drill.sh \
  --source-state-dir /var/lib/fasti/state \
  --work-dir /tmp/fasti-drill \
  --ticks 200
```

- 源目录**只读**；全部写入落在 `--work-dir` 内；`--work-dir` 不得等于或位于源目录内（脚本会拒绝）。
- 流程：备份 + manifest（**含可选维护日志**）→ 在副本上制造撕裂尾行 → `status` 必须退出 `1` 且报 `incomplete final line` → 从备份恢复 → `status` 必须退出 `0` → 逐文件 sha256 与 manifest 一致 → （`--ticks > 0` 时）连续两次真实运行都必须能加载。
- 输出新增 `journal=<present|absent>` 与 `files=<实际备份数>`（无日志为 `3`，有日志为 `4`）。
- **只有 `--ticks > 0` 才覆盖日志可加载性**：真实运行会打开记忆存储并解析日志；`--ticks 0` 时**日志损坏不会被演练发现**（`status` 对日志不可见，§31.3）。
- 输出 `BACKUP_DRILL: passed=true ...`；退出码 `0` 通过 / `1` 失败。
- **只检测不修复**：脚本只做复制，不调用任何自动修复或迁移路径。
- 按拍板不进 `ci-smoke` / `ci.yml`（§20.1）。

### 19.5 M45.5 缺陷修复：条目时间单调（跨进程恢复）

- **现象（已实测）**：真实进程重启后逻辑时钟从 0 重新开始；当同 key 的后续观测时间小于既有 `created_at_ns` 时，写路径会产出 `created_at_ns > updated_at_ns` 的条目；下一次加载时 `validate_entry` 判 `CorruptedSnapshot`，`restore_learning()` 返回 `Corrupted`，状态**不可恢复**。实测：180 秒 realtime 状态目录 + 一次 `--ticks 20` 运行后，第二次运行即 `autonomy I/O error: restore learning: Corrupted`。
- **修复**：账本侧（`learning.rs` 的 `Entry::apply_with_rate`）与存储侧重放（`learning_store.rs` 的 `apply_update`）同口径，`updated_at_ns = max(既有高水位, 本次观测时间)`。行内 `time_ns` **保持原值**，审计与跨文件水位仍按原始观测时间比对。
- **影响面**：单调场景下取值不变（无 trace hash 漂移、既有测试全绿）；仅时间回退场景改变。新增两条回归测试（账本侧、存储侧）。
- **遗留（只登记不修）**：
  - 已被旧版本写坏的**条目镜像（E 行）形态**文件仍不可恢复，须按 §19.3 用备份恢复。
  - 时间回退会让 `cross_file` 按 `time_ns` 的水位比对出现偏差；跨进程重启后的首次水位检测结果需人工复核。
  - 逻辑时钟跨进程不连续本身未修（不引入持久时钟）；M46 真实部署形态确定前需再评估。

### 19.6 未成立项（不得在后续文档中升格）

- 不做自动修复、自动迁移、增量备份、远程备份、备份加密与权限分级。
- 不承诺任何 RPO / RTO 数值；本节只保证「有可执行步骤、可校验证据、明确退出码」。

## 20. M45.6 磁盘与权限故障注入与压缩失败路径实测

### 20.1 脚本与口径

```bash
bash scripts/fault-injection.sh [--work-dir PATH] [--ticks N] [--clean]
```

- **独立脚本**：不进 `ci-smoke`、不进 `ci.yml`、不改既有断言（工单 §3.7）。
- 只在 `--work-dir` 内自建状态目录并注入故障；**不接受任何外部状态目录参数**，因此不会写生产状态目录。默认保留现场供审计，`--clean` 清理。
- 输出 `FAULT_INJECTION_SCENARIO: ...` 逐场景行与 `FAULT_INJECTION: passed=true scenarios=4/4`；退出码 `0` / `1`。

### 20.2 四个场景与本轮实测读数

| 场景 | 注入方式 | 期望 | 本轮实测 |
| --- | --- | --- | --- |
| `readonly-dir-compaction` | 状态目录 `chmod 500`（append 仍可写，压缩的临时文件 + rename 不可用） | 不崩溃、`passed=false`、`max_compaction_failures > 0`、journal > 1024、至少一个 store fault | `exit=1`、`compaction_failures=1`、`journal_lines=2302`、`store_faults=8048`、`status exit=1` |
| `readonly-file` | `learning.fasti` `chmod 444`（目录可写） | 不崩溃、`passed=false`、`learning_store_failures > 0` | `exit=1`、`learning_store_failures=301` |
| `state-dir-is-a-file` | 状态目录路径是普通文件 | 明确错误退出（`exit 1`）、stderr 有诊断、不崩溃 | `exit=1`、`autonomy I/O error: File exists (os error 17)` |
| `torn-tail-status-only` | 截断 `learning.fasti` 末字节 | `status` 退出 `1` 且报 `incomplete final line`；**不跑 Runtime**（避免触发 `open()` 的截断修复） | `status exit=1` |

### 20.3 压缩失败路径口径

- 压缩失败**不回滚本次追加**（回滚会让重试重复写 `U` 行导致回放 `Corrupted`），只累加失败计数、保留高水位、下次追加再试（§16）。
- journal 达到 `4096` 硬上界后拒绝新追加（fail-closed，不静默丢弃）。
- 本轮**首次真实触发**该路径：此前 1800 秒 soak 的 journal 峰值 866 < 1024，压缩失败路径从未被实测。

### 20.4 未成立项（不得在后续文档中升格）

- 不做真实磁盘写满、不注入网络故障（零网络）、不注入内存压力与 CPU 抖动（OS 限额见 §21）。
- 故障注入结果只证明「故障被计数、进程不崩溃、状态可检测」，不构成任何门槛、人格或自我意识判据。

## 21. M45.7 日志/产物保留与 OS 层资源限额

### 21.1 日志来源与轮转口径

| 来源 | 落地位置 | 轮转 / 保留 | 口径 |
| --- | --- | --- | --- |
| worker / 监督器标准流 | systemd journal（unit 已设 `StandardOutput=journal`、`StandardError=journal`） | journald 负责（建议 `SystemMaxUse=` / `MaxRetentionSec=`，样例值非判据） | 审计证据来源之一 |
| 内置监督器日志文件 | `<memory-file>.supervisor.log` | `deploy/logrotate/fasti-maintenance`（`daily` / `rotate 14` / `copytruncate`） | 只用于运维留存，**不是审计证据**（`copytruncate` 可能丢行） |
| autonomy 报告 / manifest | `SOAK_ARTIFACT_DIR`、`CI_SMOKE_MANIFEST` | 见 §21.2 | 审计证据来源 |

- 本轮**不改代码**支持日志 reopen 或内部轮转（工单 §3.8）：轮转全部交 OS（journald / logrotate）。
- 监督器长期持有日志句柄且不支持 reopen，因此只能用 `copytruncate`；复制与截断之间写入的行可能丢失，故该文件不作为审计证据。
- 保留期数值（14 天等）是样例，不是判据。

### 21.2 产物保留

- Release Gate artifact：`.github/workflows/release-gate.yml` 已设 `retention-days: 30`（已核实）。
- soak 产物目录（`SOAK_ARTIFACT_DIR`）：
  - **失败现场必须保留**：`passed=false` 或脚本非零退出时，保留 `state-*` 与全部报告 JSON，直到人工复核完成。
  - 成功产物可按 30 天清理，运维建议命令（**建议，非脚本、非判据**）：
    ```bash
    find /var/lib/fasti/soak -maxdepth 1 -type d -name 'soak-*' -mtime +30 -print
    ```
    清理前先确认目录内没有 `passed=false` 的报告。
- 备份产物保留见 §19.2；备份目录不得位于状态目录内。

### 21.3 OS 层资源限额（兜底，不是判据）

- systemd 样例（`deploy/systemd/fasti-maintenance-{internal,external}.service`）已补：
  ```ini
  MemoryMax=256M
  CPUQuota=200%
  ```
  依据：M19 10 分钟 soak 实测峰值 supervisor RSS 640 KB、worker RSS 512 KB（§8）；256M 约 400 倍余量，只作「跑飞即杀」兜底。
- 脚本场景可用 `ulimit -v` / `ulimit -f` 做同类兜底。
- **兜底不是判据**：判据仍是报告自描述的 `bound_*`（`bound_rss_kb=65536`、`bound_state_bytes=4194304`、`bound_learning_journal_lines=1024`）与 `passed`（§16.1）。触发 OS 限额属于事故，不算「通过」。

### 21.4 未成立项（不得在后续文档中升格）

- 不做代码内日志轮转、不做日志远程上报、不做指标面板、不做 cgroup v2 精细配额。
- 保留期数值与 `MemoryMax` / `CPUQuota` 取值都是样例，不构成资源上界证明，也不构成任何门槛判据。

## 22. M45.8 M39 遗留登记与文档矩阵

### 22.1 M39 遗留（只登记，不在本轮修）

| 项 | 现状（已核实） | 本轮处置 |
| --- | --- | --- |
| schema 版本号字段 | Memory header 形如 `FASTI-MEMORY-V4,{last_task_id},{schema_version},{next_provenance_seq}`；V2/V3 为 legacy，V1 无头 | **只读检测**：`status` 报 `ok` / `legacy` / `unrecognized`（§18.3）；不改格式、不做迁移 |
| 撕裂尾行构造方式 | 演练与故障注入统一用「截断末字节」 | 记录在 §19.4、§20.2；`open()` 会截断修复（写操作），`status` 只检测不修复 |
| 静态扫描的动态拼接缺口 | `m39_boundary_tests.rs` 只统计引号内 `.fasti` 字面量；`format!` 占位符（含 `{`）不计入具体名集合 | **登记为已知缺口**：动态拼接出的第四个状态文件名不会被该测试发现，需人工审查；本轮不修 |
| CI wall-clock 分层 | `ci.yml`（push+PR）只跑确定性短门禁；`release-gate.yml`（`workflow_dispatch` + `cron 0 18 * * *`，timeout 90 min）跑 `verify.sh` + `soak.sh` | 分层现状已核实；wall-clock 门禁分层**未最终拍板**（M44.1 已做 p99 抖动硬化），登记 |
| 关系对照脚本只读守卫 | 对照脚本不进任何 CI 工作流；入口无只读守卫（要求状态目录须已存在） | 登记，不修 |

### 22.2 手册与脚本口径对齐

- §7 已按 `scripts/verify.sh` 实读结果对齐：CI 内只跑 `maintenance_resilience.py self-test`，其余 6 条为按需运行。
- 本轮新增脚本（`backup-drill.sh`、`fault-injection.sh`）与新子命令（`status`）**均不进 CI 主门禁**（工单 §3.7）。

### 22.3 未成立项（不得在后续文档中升格）

- M45 只证明运维侧「有可执行恢复步骤、可校验证据、明确退出码」，不证明可用性、SLA、持久性或任何门槛。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；组件计数不变。

## 23. M46 外部适配器接入与失败隔离运维口径

### 23.1 边界

- M46 只交付**接入契约 + 失败隔离 + 动作三闸**，不接真实硬件、外部驱动、网络端点、异步、线程或第三方依赖；所有演练使用确定性脚本化适配器。
- 端口总数仍为 10；`WorldPort` / `ActionPort` 语义扩展而非新增端口；`.fasti` 行格式、持久字段、第四个主状态文件均未新增。
- 适配器输出只能经 `WorldBoundary::inject` 进入内部；`AdapterPercept` **没有任何生理字段**，无真实传感器来源时不得虚构体温、心跳、呼吸，`Thermal` 继续 `Unavailable`。

### 23.2 动作三闸与权限

- 权限是**部署授权**，不是决策输入：决策层不动、不新增 `DeniedReason`；权限在 Runtime 授权步与适配器闸门裁决。
- `authorize_with` 顺序：权限 → 风险合法性（非有限或越出 [0,1] 拒绝）→ 风险/可逆性（超 `MAX_AUTHORIZED_RISK = 0.8` 且不可逆拒绝）。
- 动作事件 `word(0)` = `candidate_id | permission << 32`；`Internal`（默认 0）时与 M45 逐位相同。
- 声明 `External` 但无适配器、或种类未在 `ActionGrant` 中授权 ⇒ 拒绝 + 计数 + `KIND_ADAPTER_FAULT` 审计（伪造外部动作必须拒绝）。

### 23.3 失败隔离口径

- 感知：`pump_adapter()` 取一帧 → `validate_percept` → `WorldBoundary::inject`；协议版本 / observer_id / role / threat 非法或适配器报错 ⇒ 只计数 + 故障审计，**不创建任何世界输入事件**。
- 行动：有适配器且动作被授权为 `External` 时，先过三闸 + 种类授权 + 转发，**成功才执行沙箱、写学习样本、推进目标**；外部失败 ⇒ 内部零变化（只计数 + 审计）。
- 外部时间戳 `AdapterPercept.observed_ns` 只写审计 payload，不进 `.fasti`、不参与内部水位。
- 内部边界拒绝码：队列容量满 101，其他 102。

### 23.4 演练与门禁

- 契约断言在 CI 主门禁：`crates/fasti-core/tests/m46_adapter_tests.rs`（10 项）随 `cargo test` 运行。
- 独立演练入口（不进 ci-smoke、不进 ci.yml）：

```bash
bash scripts/adapter-drill.sh            # 调试构建
bash scripts/adapter-drill.sh --release  # 发布构建
```

  期望末行：`ADAPTER_DRILL: passed=true scenarios=10/10`；退出码 0 全部符合预期，1 任一场景不符合预期或构建失败。
- 演练不写任何状态目录、不需要 `--state-dir`，可在任意工作副本直接跑。

### 23.5 未成立项（不得在后续文档中升格）

- M46 只证明「外部效果必须先过闸、失败不污染内部状态、外部时间不入内部账本」这三条工程契约可引用、可审计、可重放、可回滚；不证明感知能力、行动能力、真实硬件可靠性、实时性或任何门槛。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；组件计数维持 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌。

## 24. M47 可追溯矩阵与 `trace_hash_v2` 运维口径

### 24.1 矩阵是生成物，词典才是可改对象

- `docs/TRACEABILITY-MATRIX-2026-12-05.md` 由 `prototype/m2/scripts/traceability_matrix.py` 生成，**不要手改**；要改判断就改两份词典：`prototype/m2/docs/traceability/m47-components.tsv`（48 个架构组件键）与 `prototype/m2/docs/traceability/m47-rows.tsv`（52 个 `ROW:<role_id>` 键）。
- 改完词典必须重跑生成器（`python3 scripts/traceability_matrix.py`），否则 `ci.yml` 的 `--check` 步骤会失败。
- TSV 九列固定：`key` / `status` / `evidence_grade` / `code_paths` / `ports` / `tests` / `limits` / `open_items` / `basis`；多值用英文逗号分隔，空值写 `-`；`code_paths` 用仓库相对路径，`tests` 只写函数名（不含 `()`），`ports` 只能取冻结的 10 个端口名。

### 24.2 什么时候必须重跑

1. 12 卷正本的开篇表被改动（行数或落点列变化）——抽取器会给出新行数，生成器会因缺 `ROW:` 键以退出码 1 失败，按提示补词典。
2. 代码被移动或测试被改名——`m47_traceability_tests.rs` 会报「指向不存在的文件/测试函数」，同步改词典。
3. 端口集合变化（本轮不会发生，端口数被四处测试锁死为 10）。

### 24.3 状态与证据等级的判定纪律

- `CARRIED` / `PARTIAL` 必须 `VERIFIED`（代码路径与测试函数都能在仓库里找到）；`PARTIAL` 的语义边界写进 `limits`，缺口写进 `open_items`。
- `INTERFACE_ONLY` 必须给端口，且未决项非空；`NOT_CARRIED` 不得给代码路径或测试，只写未决项与依据。
- 行状态由落点键聚合（全 CARRIED → CARRIED；含 PARTIAL 或混合 → PARTIAL；只含 INTERFACE_ONLY → INTERFACE_ONLY；全 NOT_CARRIED → NOT_CARRIED），证据等级取最弱一档。**不要手工覆盖行状态**——要改就改组件/ROW 的判定。
- 「未承载」不等于「设计上不做」，只表示当前仓库没有可指认承载；不得把未承载行改写成设计取舍。

### 24.4 `trace_hash_v2` 的用途与限制

- `trace_hash`（`DefaultHasher` 链）保持不变，仍是 ci-smoke / soak / 关系对照的既有基线（ci-smoke `10618009838705198424`）。
- `trace_hash_v2` 是显式小端 FNV-1a 64 的并行链，`trace_hash_version = 1`；跨机器、跨工具链版本比对审计链时**用 v2**，同一版本内回归仍可用 v1。
- v2 不在 soak 的 `semantic_fields` 比对面里，也不在 ci-smoke 断言里；它的正确性由 `crates/fasti-autonomy/src/stable_trace.rs` 的 5 项单测（已知向量 `0xcbf29ce484222325` / `0xaf63dc4c8601ec8c` / `0x85944171f73967e8`、小端等价性、链序敏感性、空链偏移基）与 `autonomy_tests.rs` 的确定性断言承载。
- 算法或字段顺序一旦变化必须递增 `TRACE_HASH_VERSION`，并在总纲变更记录里写明；旧报告里的 v2 值不作跨版本比较。

## 25. M48.1 L6 进程外异步协议运维口径

### 25.1 当前状态：协议已落地，真实模型未接入

- M48.1 只落地**进程外异步协议**（`crates/fasti-core/src/l6_outbound.rs`），**没有任何真实模型、HTTP、账号或密钥**。`fasti-autonomy` 的 driver 与 `status` 入口**不接线**进程外端口；默认 `tick()` 不触碰出站账本。
- 因此本节的运维动作在 M48.2 之前只有一项：**确认默认路径的出站计数全零**。任何非零读数都意味着有调用方在用 `tick_with_outbound_model` 驱动非占位端口，属于预期外的接线，必须先查清。

### 25.2 需要盯的计数与含义

`Runtime::l6_outbound_stats()` 返回只读计数，判定纪律如下：

| 计数 | 含义 | 运维动作 |
| --- | --- | --- |
| `issued_requests` | 已交给进程外侧且被接受的请求数 | 与宿主日志对账；持续增长说明宿主在收请求 |
| `admitted_responses` | 通过全部关联与窗口判定、进入内容校验的响应数 | 正常应与 `issued_requests` 同量级 |
| `expired_requests` | 超过逻辑有效期仍未被回答的请求数 | **唯一需要告警的项**：持续增长说明宿主过慢或已死 |
| `duplicate_responses` | 已结算请求的重复响应 | 幂等丢弃，无需动作；异常增长说明宿主重试逻辑有问题 |
| `unknown_responses` | 命名了本会话没签发的请求 ID | 说明宿主串了会话或 `session_nonce` 未握手 |
| `fingerprint_mismatches` / `model_version_mismatches` | 响应与请求的指纹/版本不一致 | 说明宿主换了模型版本或篡改了帧，需人工核对 |
| `protocol_unsupported_responses` | 帧协议版本不受支持 | 宿主与核心版本不匹配 |
| `capacity_rejections` | pending 已满（2）无法签发新请求 | 说明宿主长期不回答，先看 `expired_requests` |
| `submit_faults` | 端口拒绝接收请求 | **可归因**，会驱动熔断 |
| `content_faults` | 已关联、在窗口内但内容不合法 | **可归因**，会驱动熔断 |

### 25.3 熔断与「永不响应的宿主」

- 熔断器**只**由两类可归因事件驱动：`submit` 被拒（`submit_faults`），以及「已关联、在窗口内」的响应内容不合法（`content_faults`：健康 `Unavailable`、结局与草稿数不一致、草稿数超候选区容量）。
- **永不响应的宿主不会打开熔断器**——这是刻意的：超时不是可归因故障。因此运维侧必须对 `expired_requests` 告警，不能指望熔断兜底。
- 上界兜底：pending ≤ `L6_MAX_PENDING_REQUESTS = 2`，终态环 ≤ `L6_MAX_TERMINAL_RECORDS = 16`，逻辑窗口 `L6_OUTBOUND_WINDOW_TICKS = 2`（T 签发最迟 T+2 收集，T+3 起作废）。全部只用逻辑 tick，**不使用墙钟**，因此重放结果与机器负载无关。

### 25.4 会话握手与请求 ID

- `request_id = (session_nonce << 32) | 单调序号`；序号单调不复用。`session_nonce` 默认 0，**M48.2 已提供宿主握手**（`Runtime::begin_l6_outbound_session`，见 §26.2），裸 setter `Runtime::set_l6_outbound_session_nonce` 仅保留给测试与低层宿主；否则两个宿主进程的请求 ID 会相撞。
- 排障时用 `Runtime::l6_outbound_terminal_disposition(request_id)` 查某个请求的结算处置（`Admitted` / `Expired`）；终态环只有 16 条，超出后旧记录被挤出，查不到即为「已被遗忘」，不是异常。

### 25.5 已知限制 `OPEN-M48-2A`（不要按故障处理）

- 进程外响应必然比签发快照晚至少一个逻辑 tick，而快照指纹含 `captured_at_ns` 与 `RuntimeSnapshot.time_ns`，因此**任何进程外候选都无法通过 `promote_memory_proposal` 的快照新鲜度门**（实测 `SnapshotExpired`，状态文件零变化，信封保持 `Pending`）。
- 这是 M48.1 的**已核实结论**，不是缺陷：M48.1 刻意不做「入场时刻重绑定」，因为那会把「模型看到的就是这个状态」降级为「入场时刻的状态」，并需要新增审计字段、触碰既有审计 payload 编码。
- 「进程外候选如何获得可提升资格」是 M48.2 的前置设计决策（两个候选方案：入场时刻重绑定 + 双指纹审计，或把窗口收紧到同一逻辑处理窗口内的同步往返）。在 M48.2 拍板前，**不要**为了「让候选能提升」去改 `validate_memory_envelope` 或放宽快照门。**收口补记（2026-12-05）**：M48.2 已采纳「保留签发指纹 + 专用提升入口 + 双指纹审计」解掉本条，运维口径见 §26；同步入口对进程外信封仍一律拒绝，这是刻意的双入口隔离。

### 25.6 边界与门槛

- 不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件；`.fasti` 行格式与既有审计 payload 编码未改；默认路径零改动，ci-smoke trace hash 不得漂移。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.1 只证明进程外协议可引用、可审计、可重放、可回滚，不证明任何模型能力。

## 26. M48.2 进程外候选可提升资格、会话握手与宿主健康运维口径

### 26.1 当前状态：可提升资格已落地，真实模型仍未接入

- M48.2 只补齐**协议面的三件事**：进程外候选的可提升资格、宿主会话握手、只读健康视图。**仍没有任何真实模型、HTTP、账号或密钥**；`fasti-autonomy` 的 driver 与 `status` 入口仍不接线进程外端口，默认 `tick()` 不触碰出站账本。
- 因此本节运维动作只有两类：**确认默认路径出站计数全零**（同 §25.1），以及在确有调用方驱动 `tick_with_outbound_model` 时按 §26.2–§26.4 判读握手、健康与提升拒绝。

### 26.2 会话握手（宿主必须走这条路）

`Runtime::begin_l6_outbound_session(protocol_version, model_version, session_nonce) -> L6OutboundSessionOutcome`，判定顺序固定：

| 码 | 结果 | 含义 | 运维动作 |
| --- | --- | --- | --- |
| 0 | `Accepted` | 已绑定 nonce 与期望模型版本 | 正常；此后签发请求 ID 高 32 位 = nonce，期望模型版本取握手值 |
| 1 | `ProtocolUnsupported` | 帧协议版本与核心不一致 | 宿主与核心版本不匹配，必须对齐后再握 |
| 2 | `NonceRejected` | nonce 为 0 | 宿主未提供会话标识，会导致跨进程 ID 相撞，必须修 |
| 3 | `ModelVersionRejected` | 模型版本为 0 | 宿主未声明模型版本，无法做版本一致性判定 |
| 4 | `SessionBusy` | 仍有未结算请求 | 等 pending 结清（过期或被回答）后再握，不要并发握手 |

- 拒绝**只**加 `session_rejections`，不改 nonce、序号、待结算集合与终态环；`session_accepts` 与 `session_rejections` 是新增的两个只读计数。
- **序号不重置**：请求 ID 永不复用，跨会话也不会相撞。
- M48.1 的裸 setter `set_l6_outbound_session_nonce` 仍然保留（不破坏已交付 API），但它绕过全部握手规则；真实宿主（M48.3）**只能**走握手。

### 26.3 宿主健康视图（只读派生，不要当成自动兜底）

`Runtime::l6_outbound_host_health() -> L6OutboundHostHealth`，固定优先级六态：

| 码 | 值 | 条件 | 判读 |
| --- | --- | --- | --- |
| 0 | `NeverIssued` | `issued_requests == 0 && submit_faults == 0` | 从未向任何宿主签发，也从未尝试提交 |
| 1 | `Refusing` | `submit_faults > 0 && admitted_responses == 0` | 宿主拒绝接收请求；**可归因**，会驱动熔断 |
| 2 | `Unresponsive` | `expired_requests > 0 && admitted_responses == 0` | 宿主过慢或已死；**不会**打开熔断器，必须靠告警 |
| 3 | `Awaiting` | `pending_len() > 0 && admitted_responses == 0` | 有请求在途、尚无任何准入响应 |
| 4 | `Degraded` | `content_faults > 0 \|\| expired_requests > 0 \|\| submit_faults > 0` | 有成功也有失败 |
| 5 | `Healthy` | 其余 | 全部已签发请求都被正常回答 |

- 健康视图**只读派生**：调用前后账本、统计与待结算集合零变化，**不驱动熔断、不改判定、不改签发**。它是判读工具，不是自动兜底，也不构成任何授权依据。
- 实跑修正（2026-12-05）：`NeverIssued` 必须同时要求 `submit_faults == 0`，否则「拒绝一切提交的宿主」永远停在 `NeverIssued`，`Refusing` 不可达。

### 26.4 提升拒绝码（多数是预期行为，不要按故障处理）

`Runtime::promote_outbound_memory_proposal(envelope_id, now_ns)` 的拒绝码与处置：

| 错误码 | 含义 | 处置 |
| --- | --- | --- |
| `NotOutboundEnvelope` | 该信封不是进程外来源 | 用错入口；同步信封必须走 `promote_memory_proposal` |
| `OutboundLinkMissing` | 信封→请求链接已被挤出（有界 32） | **预期**：链接表与账本都是易失有界结构；需要复核时必须尽快在同进程内完成 |
| `OutboundRecordUnavailable` | 账本终态环已无该请求记录（有界 16） | 同上，**预期**；不是数据损坏 |
| `OutboundRecordNotAdmitted` / `OutboundFingerprintMismatch` | 记录处置非 `Admitted` 或签发指纹与信封不一致 | 公开路径下不可达的 fail-closed 防御出口；一旦出现说明有非预期写入，需人工核查 |
| `SnapshotExpired` | **同步入口**对进程外信封的固定拒绝 | 刻意设计：两条入口不可互换，进程外信封只能走专用入口 |
| `AlreadyTerminal` / `DuplicateExperience` / `TtlExpired` | 与同步路径同口径 | 与 §25 口径一致，不因出站通道而放松 |

- 成功提升时必须能在审计环里读到 `KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54`，载荷 =（信封 ID、请求 ID、签发指纹、提升时刻状态指纹）。提升时刻指纹在**任何写入之前**捕获，可用公开快照访问器独立重算；若重算不一致，说明审计证据链被破坏，属于必须上报的事件。
- 任何拒绝都**不得**改变稳定状态、信封处置、账本与审计；出现「拒绝却改了状态」即为契约违反。

### 26.5 边界与门槛

- 不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件；`L6ProposalEnvelope` 结构零改动；`.fasti` 行格式与既有审计 payload 编码未改；`l6_model.rs` 一个字节未改；默认路径零改动，ci-smoke trace hash 不得漂移。
- 真实模型进程外适配器与双轨确定性门禁改立 **M48.3**（需外部宿主进程、密钥、成本与隐私边界），本轮只冻结前置契约：可重放侧含 kind 54；不可重放侧（真实模型响应内容）不得进入 `trace_hash` / `trace_hash_v2` 链；M48.3 需新增独立 trace hash；宿主只能经握手建立会话。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.2 只证明「进程外候选凭什么可以被提升、凭什么不可以」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。

## 27. M48.3 L6 双轨确定性门禁运维口径

### 27.1 报告新增三字段怎么读

`fasti-autonomy` 的报告（`to_json()`）新增三个字段，与既有 `trace_hash` / `trace_hash_v2` 并列：

| 字段 | 含义 | 默认路径读数 |
| --- | --- | --- |
| `trace_hash_outbound` | 只链**出站派生**审计事件（封闭集合 `{54, 55}`）的独立摘要；显式小端 FNV-1a 64，初值由 `config.seed` 派生 | 恒等于种子派生初值（ci-smoke 读数 `18391255480883862255`） |
| `trace_hash_outbound_version` | 出站链算法版本 | `1`；算法或字段顺序一旦变化必须递增 |
| `outbound_audit_events` | 被排除出两条主链的出站派生事件条数 | `0` |

- **默认路径下 `outbound_audit_events` 必须是 0**，此时 `trace_hash_outbound` 不得变化。一旦非 0，说明本轮出现了进程外派生事件，两条主链已按契约排除它们。
- 三条链**互不相交**：出站派生事件只进 `trace_hash_outbound`，其它事件只进 `trace_hash` / `trace_hash_v2`。因此**不要**用 `trace_hash_outbound` 去核对稳定侧重放，也不要期待它随主链一起变。
- 这三个字段**不**进 soak 的 `semantic_fields` 比对面，也**不**在 ci-smoke 里加断言（沿用 `trace_hash_v2` 的先例）：它们是新增观测面，不是新的门禁项。既有门禁仍是「`trace_hash` 不得漂移」。

### 27.2 事件种类与判定口径

- 出站派生审计事件只有两种：`KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT = 54`（双指纹证据）与 `KIND_OUTBOUND_PROMOTION_DISPOSITION = 55`（出站处置）。判定函数 `is_outbound_derived_audit_kind(kind)` 对其它任何种类（含同步处置 `49`）返回假。
- 出站路径（提升成功 / 重复内容 / 终态 / hold / reject / counter）产生的**全部**审计事件都必须落在 `{54, 55}`；同步路径处置事件必须仍是 `49` 且字节不变；`55` 的载荷形状与 `49` 完全一致（信封 ID / 处置 / 原因 / 目标 ID）。
- 种类由**信封来源**结构性判定（`envelope.source == OutOfProcessAdapter`），不靠调用点传标志——所以不存在「某条分支漏标成 49」这种故障模式；若审计里出现来源为进程外却发 `49` 的处置事件，即为契约违反。
- 模型内容**不进入任何审计链**：内容只出现在 `MemoryHistory` 与溯源事件（`memory_provenance_events`）。审计里出现内容 token（或其明显派生值）即为契约违反。

### 27.3 排障口径

| 现象 | 判读 | 处置 |
| --- | --- | --- |
| `trace_hash` 漂移 | 稳定侧重放被破坏（与 M48.3 无关的既有门禁） | 按 §25/§26 既有口径定位；先确认是否有人改了既有审计 payload 编码或 `trace_hash` / `trace_hash_v2` 算法 |
| `outbound_audit_events > 0` 且 `trace_hash` 未变 | 出站派生事件被正确排除出主链 | 正常；用 `trace_hash_outbound` 单独复核出站证据链 |
| 出站事件出现在主链（`outbound_audit_events` 未增但事件种类是 54/55） | 路由失效 | 契约违反；检查 `audit_chain_of` 与 `is_outbound_derived_audit_kind` 是否被改动 |
| 出现种类 ≥ 56 的事件 | 事件种类被扩展 | 需同步更新封闭集合与版本说明，否则出站事件会被误判进主链 |

### 27.4 边界与门槛

- 不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件；`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；`.fasti` 行格式与既有审计 payload 编码未改；默认 `tick()` 零改动。
- **诚实边界**：本轮**不**保证「接入真实模型后整条主链仍逐位可重放」——审计链不携带模型内容，但模型内容经提升进入记忆、记忆改变后续注意力/评估/决策，稳定侧行为本身是模型内容的下游函数。「允许内容进记忆」与「整条主链跨内容逐位可重放」原理上互斥。跨结构（草稿数量、到达时刻不同）完全可重放属 **M48.4 待决决策**（独立事件 id 空间，或主链改 id 无关），运维不得由本轮结论推出该保证。
- 真实模型进程外宿主接入改立 **M48.4**（需外部宿主进程、账号/密钥、成本与隐私边界），前置契约见 `prototype/m2/docs/M48.3-WORK-ORDERS.md` §8：宿主只能经握手建立会话；真实模型响应内容不得进入任何一条链；必须给出成本、隐私与密钥边界以及宿主崩溃/超时/乱序/重复的运维处置；跨结构可重放路线与宿主侧主动健康探测契约已由 **M48.4.0** 决策并落地（见 §28）。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.3 只证明「哪些事件可以进哪条链、内容为什么不进链」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。

## 28. M48.4.0 结构无关语义链与宿主主动探测运维口径

### 28.1 报告新增两个字段怎么读

| 字段 | 含义 | 正常读数 |
| --- | --- | --- |
| `trace_hash_semantic` | 只链稳定侧**语义序列**的摘要：字段顺序固定为（上一轮语义摘要 → `restarts` → `source` → `target` → `kind` → 4×`payload`），**不**链 `id` / `time_ns` / `parents` / `parent_len` | 非零；同一配置两次运行必须相等；ci-smoke 基线 `11971205482456072460` |
| `trace_hash_semantic_version` | 语义链算法版本 | 固定 `1`；算法或字段顺序变化必须递增 |

- 语义链与 `trace_hash` / `trace_hash_v2`（因果链）**并列**，是**另一种**链，不是 v3。路由与两条因果链完全一致：出站派生事件（`{54, 55}`）不进语义链，其它事件进。
- 语义链在**默认路径也维护**，所以默认路径就有稳定基线读数，可直接做回归。
- 语义链**不进** soak 的 `semantic_fields`，ci-smoke 也**不**对它加断言（沿用 `trace_hash_v2` / `trace_hash_outbound` 先例）。

### 28.2 语义链能回答什么、不能回答什么

**能回答**：两次运行的稳定侧语义序列是否相同——且不会被「出站派生事件消耗主 id 空间导致的后续 id 偏移」与「响应到达时刻不同」骗到。

**不能回答（原理性边界，必须随读数一起说明）**：

- **载荷内嵌的 id 仍进链**：若某个稳定侧事件的载荷字本身是 id（信封 ID、记忆 ID、目标 ID 等），该 id 仍进语义链——载荷是语义的一部分，不能为了摘要稳定而丢弃。
- **事件条数不同 ⇒ 摘要不同**：草稿数量不同会导致稳定侧事件条数不同，任何摘要都无法消除。
- **内容不同 ⇒ 摘要不同**：与 §27.4 一致（内容进记忆 ⇒ 稳定侧行为是内容的下游函数）。

**结论口径**：语义链**不等于**「跨结构完全可重放」。运维与外部沟通不得由语义链相同或不同推出「跨结构可重放已实现」。

### 28.3 主动探测（ping）怎么读

探测入口 `Runtime::probe_l6_outbound_host(port, now_tick)`，端口由调用方注入。结局是**封闭五值**：

| 结局 | 码 | 含义 | 计数 |
| --- | --- | --- | --- |
| `Answered` | 0 | 宿主应答了探测 | `pings_answered` |
| `Refused` | 1 | 宿主明确拒绝探测（**不驱动熔断**） | `pings_refused` |
| `Unanswered` | 2 | 宿主未应答（宿主实现内必须有界等待，**不得阻塞 tick**） | `pings_unanswered` |
| `Unsupported` | 3 | 端口未实现探测（trait 默认实现） | `pings_unsupported` |
| `NotBound` | 4 | 未绑定会话，**探测根本没有发给宿主** | `pings_not_bound` |

- `pings_issued` 只统计**真正发给宿主**的探测数，因此恒等于 `answered + refused + unanswered + unsupported`；`NotBound` 不计入。
- **未握手（nonce 为 0）时不得调用宿主**：若此时宿主被调用，即为契约违反（验收用「调用即 panic」的端口证明）。
- **零副作用**：一次探测只允许移动上表这六个计数。不得改 pending 与签发预算、终态环、请求序号、session nonce、期望模型版本、熔断状态、六态健康读数、审计环长度与内容、稳定状态（记忆 / 目标 / 学习）、信封与候选队列；**不发审计事件**（事件种类不增，最大仍 55）。
- **探测不构成任何授权**：它只回答「宿主进程此刻是否应答」。不驱动熔断、不改判定、不改签发、不改健康六态。
- 探测**只用逻辑 tick**，不用墙钟；协议版本不因探测而升（`L6_OUTBOUND_PROTOCOL_VERSION` 仍为 1），帧 schema 与握手四判顺序零改动。

### 28.4 排障口径

| 现象 | 判读 | 处置 |
| --- | --- | --- |
| `trace_hash_semantic` 漂移 | 稳定侧语义序列变了（种类 / 来源 / 目标 / 载荷 / 条数 / 重启次数任一变化） | 先对比 `trace_hash` / `trace_hash_v2`：若三条同时漂移，按 §25/§26 既有口径定位；若只有语义链漂移，说明事件 id / 时间 / 父节点变了但语义没变——按定义不应发生，需检查 `absorb` 是否被改动 |
| `trace_hash_semantic` 未变但 `trace_hash_v2` 变了 | 只有结构（id / 时间 / 父节点）变了，语义序列没变 | 正常；这正是语义链存在的意义 |
| `trace_hash_semantic_version != 1` | 语义链算法或字段顺序被改动 | 需同步更新文档与基线读数，否则回归失效 |
| `pings_not_bound > 0` | 有人在未握手时尝试探测 | 正常观测；探测未发出，宿主未被调用。若期望探测生效，先经 `begin_l6_outbound_session` 建立会话 |
| `pings_unsupported > 0` | 端口未实现 `ping`（trait 默认实现） | 正常；真实宿主要么实现 `ping`，要么接受「探测不可用」这一读数 |
| `pings_unanswered` 持续增长 | 宿主不回应探测 | 宿主侧问题（进程挂起 / IPC 超时）；**不会**打开熔断器，仍由 pending 上界 + 过期计数 + 运维告警兜底 |
| 探测后 `pending` / 终态环 / 审计长度 / 熔断状态 / 健康六态任一变化 | 探测产生副作用 | 契约违反；检查 `outbound_probe_host` 与 `record_ping` 是否被改动 |
| 出现种类 ≥ 56 的事件 | 事件种类被扩展 | 探测不得发审计事件；若出现即为契约违反 |

### 28.5 边界与门槛

- 不新增端口（仍 10）、网络、异步、线程、SDK、第三方依赖、持久字段或第四个主状态文件；`l6_model.rs` 一个字节未改；`L6ProposalEnvelope` 字段零改动；`.fasti` 行格式与既有审计 payload 编码未改；默认 `tick()` 与 `tick_with_outbound_model` 零改动（探测不被任何既有路径调用）。
- **诚实边界**：语义链**不等于**跨结构完全可重放（三条原理性边界见 §28.2）；本轮仍**不接真实模型**，探测的真实 IPC 实现、超时预算与重试策略仍属 M48.4 本体。
- 真实模型进程外宿主接入仍属 **M48.4**，开工前提（外部条件）未齐备：宿主形态、账号与密钥归属、成本上限、隐私边界。
- 门槛口径不变：门槛 7 仍为部分成立，门槛 8 仍无任何结论；M48.4.0 只证明「结构差异下语义序列是否相同可判定、探测的零副作用可判定」可引用、可审计、可重放、可回滚，不证明任何模型能力、人格、自我意识或主观体验。

## 29. M48.5 出站签发治理运维口径

### 29.1 两个新 setter 怎么用

| setter | 什么时候必须设 | 不设的后果 |
| --- | --- | --- |
| `Runtime::set_l6_outbound_host_concurrency(n)` | **接任何真实宿主前必须设**。本地模型默认 1 并发 → 设 `1`；云端按供应商并发上限设，但有效值最多 2 | 未声明 = `None` = 行为与 M48.1 一致（pending 上界 2）。对单并发宿主这意味着第二个请求在宿主内排队 → 错过 2 tick 窗口 → 过期 → 白烧且污染健康视图。**未声明不是安全状态。** |
| `Runtime::set_l6_outbound_max_issued_requests(n)` | 需要成本护栏时设；`0` = 立即停止一切签发 | 未声明 = `None` = 不限。签发只被熔断与 pending 上界挡住，而**永不响应的宿主不会打开熔断器**，所以不设上限等于没有护栏 |

返回值都是**夹取后**的值：`set_l6_outbound_host_concurrency(0)` 返回 1，`set_l6_outbound_host_concurrency(99)` 返回 2。声明**只会收窄签发、不会放宽**。

### 29.2 核心为什么只数请求数、不数 token

要按 token 设闸，宿主必须在响应帧里回传 token 数 → 改 `L6OutboundResponse` schema → 升 `L6_OUTBOUND_PROTOCOL_VERSION` → 违反 M48.4.0 §7 范围纪律，并牵动 M48.1/M48.2 全部握手判定与验收基线。

所以：**核心只数请求数（它能数），token 归宿主（它才知道一次请求多少钱）**。这和「密钥只在宿主侧」是同一条原则——核心不知道钱。账本易失，所以核心侧上限是**单进程会话预算**；长期预算由宿主侧负责。

### 29.3 排障口径表

| 现象 | 读数 | 含义 | 处置 |
| --- | --- | --- | --- |
| 签发不停但没有任何回答 | `issued_requests` 持续增长、`expired_requests` 持续增长、`budget_rejections == 0` | **宿主永不响应不会让签发停下来**：请求过期后离开 pending 腾出槽位，继续签发；`capacity_rejections` 只记录「槽位满了」不是闸门，熔断也不会打开（熔断只由 `submit` 被拒与内容不合法驱动） | 先用 `probe_l6_outbound_host` 探测宿主；确认宿主不响应后**立刻设上限**（`set_l6_outbound_max_issued_requests(0)` 可立即止血），不要指望熔断 |
| 第二个请求总是过期 | `host_concurrency == None` 且宿主实际单并发 | 未声明并发 → pending 上界 2 → 第二个请求在宿主内排队 → 错过 2 tick 窗口 | 设 `set_l6_outbound_host_concurrency(1)` |
| 签发突然停了 | `budget_rejections` 增长、`issued_requests` 冻结 | 达到声明的签发上限——**这是设计行为，不是故障** | 需要继续跑就调高上限或重启进程（账本易失，计数清零） |
| 设了并发但上界没变 | `l6_outbound_pending_cap()` 仍是 2 | 声明值 ≥ 2，被夹到冻结常量 2 | 这是对的：声明不会放宽上界 |
| 熔断状态在达上限后变化 | — | 不可能。达上限后只有 `budget_rejections` 会动；熔断不变、不发审计事件、不改判定 | 若真发生，说明闸门判定被绕过，是缺陷 |

### 29.4 边界与门槛

- M48.5 只落地**两道闸**，不改变任何签发行为：**事件驱动签发、签发触发理由分布、窗口放宽均未落地**（依赖 `M48.4-PREMISES` §4.1 / §4.2 / §4.3）。
- M48.5 **不解决**「L6 该问什么、该答什么」——请求侧全是计数器与 basis point、响应侧全是数字且 `content_token` 无语义空间约定，该问题登记于 `M48.4-PREMISES` §4.1。
- 门槛口径不变：门槛 7 部分成立、门槛 8 无结论。M48.5 不证明任何模型能力、人格、自我意识或主观体验。

## 30. M49 设备间迁移：导出 / 导入怎么用、为什么落脚本、拒绝码怎么读

### 30.1 三条命令

```bash
cd prototype/m2

# 导出：源目录只读，包目录必须已存在且完全为空
python3 scripts/migrate.py export --state-dir <状态目录> --bundle-dir <包目录>

# 导入：包目录已存在，目标目录必须已存在且目标侧 4 个白名单文件均不存在或零长度
python3 scripts/migrate.py import --bundle-dir <包目录> --state-dir <目标目录>

# 内部不变量自检（不需要文件系统）
python3 scripts/migrate.py --self-test
```

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功；stdout `MIGRATION: ok action=export files=N bytes=M absent=K` |
| 1 | 被拒绝；stderr `MIGRATION: refused action=... code=<n> reason=<name>` |
| 2 | 用法错误 |

成功输出示例：`MIGRATION: ok action=export files=4 bytes=39 absent=0`
被拒输出示例：`MIGRATION: refused action=import code=15 reason=target-not-empty`

### 30.2 包里有 4 个文件，不是 3 个

| 文件 | 为什么必须带 |
| --- | --- |
| `memory.fasti` | 记忆主存储（盘上版本当前写 4） |
| `memory.fasti.tasks` | **记忆维护日志**，路径 = 记忆路径 + `.tasks`，存**已接受但尚未落盘**的维护任务。**它不在任何既有备份脚本或 SOP 里**（`scripts/backup-drill.sh` 的 `STATE_FILES` 只有三个 `.fasti`）——只导 `memory.fasti` 会**丢数据** |
| `goals.fasti` | 目标账本。注意真实文件名是**复数**；单数 `goal.fasti` 只出现在测试夹具里 |
| `learning.fasti` | 学习账本 |

三个主存储都容忍文件缺失（缺了读成 `None`），所以缺文件不是错误：清单记 `0 0 cbf29ce484222325`（空串的 FNV-1a 64），导出报 `absent=K`，**导入时不会把空文件写出来**。

### 30.3 为什么落 `scripts/` 而不是 Rust crate

初版落在 `fasti-maintenance` crate，功能自测全绿、CLI 往返逐字节一致，但**全量门禁抓到 3 项 `m39_boundary_tests.rs` 失败**：

- `state_file_names_appear_only_in_the_composition_root`：状态文件名**只能**被组合根 `crates/fasti-autonomy/src/lib.rs` 命名；
- `no_concrete_fourth_state_file_name_exists_in_sources`：全仓 `crates/*/src` 的 `.fasti` 字面量集合必须**恰好**等于冻结集（`memory.fasti` / `goals.fasti` / `learning.fasti` + 三个 bench 同族名），`memory.fasti.tasks` 不在其中；
- `file_writes_stay_inside_the_authorized_writers`：写文件 API 只允许出现在 7 个白名单文件里。

迁移工具**必须**命名状态文件并写它们，因此不可能留在 `crates/*/src` 内而不削弱这条边界。该边界自己声明扫描范围是 `crates/*/src/**/*.rs`、其余交部署侧约束，且 `scripts/backup-drill.sh`（M45.5）已在这个层级复制状态文件。

**改判落成 `scripts/migrate.py`。`m39_boundary_tests.rs` 一个字节未改——换落点是为了不侵蚀边界，不是绕过它。** 行为仍留在门禁内：`crates/fasti-maintenance/tests/m49_migration_tests.rs` 以子进程驱动脚本（tests 目录不在扫描范围内），12 项。

### 30.4 为什么只做字节级、不解析行

- 打开存储端口**可能写盘**（记忆存储会 `MaintenanceJournal::open` + `load()`，`resume_maintenance_batch` 会写）→ 导出必须只读；
- 复制解析逻辑等于**第二套 parser**，必然与主实现漂移；
- `status` 入口本就不可构造 Runtime / 不可打开存储端口（M45.4 冻结口径）。

**诚实边界**：导入只保证「字节与清单一致 + 目标为空」，**不保证行可被当前 reader 解析**。后者由既有恢复 / 状态入口负责（M44.4 身份 scope 跳变检测、M44.5 恢复差异检测），不由迁移推出。

### 30.5 清单长什么样

纯文本、行序固定、无第三方依赖、**不记录任何时刻**（导出在进程外执行，没有逻辑 tick 可读；写墙钟会引入不可重放字段）→ 清单是内容的纯函数，同源导出两次**逐字节相同**。

```
fasti-migration-manifest 1
file memory.fasti 16 2 e547de659c32917a
file memory.fasti.tasks 8 2 9b130b0e0b2bf6b7
file goals.fasti 4 1 56bbd370c45cdc49
file learning.fasti 11 2 9b50e8620c44f453
declare no-secrets
declare no-audit-ring
manifest-checksum b5b6c1c446321596
```

- 每行 `file <名> <字节数> <换行数> <fnv1a64>`；`lines` = `b"\n"` 计数；校验和 = 字节串的 FNV-1a 64（基 `0xCBF29CE484222325`、素数 `0x100000001B3`、掩码 `0xFFFFFFFFFFFFFFFF`）；
- `manifest-checksum` 覆盖**它之前全部字节**；
- 两条声明是固定字面量，导入时**必须存在**：密钥与审计环**不跨设备**（审计环易失、设备本地、非文件，其 id 与时间戳会与 M44.4 / M44.5 的检测打架；密钥只在宿主侧，到新设备重新注入）。

### 30.6 导入纪律（先全量校验，全部通过才写）

校验阶段**零写入**。任一步不过即拒绝并给出封闭原因码：

| 码 | reason | 触发 |
| --- | --- | --- |
| 0 | `source-dir-missing` | 导出的源目录不存在 |
| 1 | `bundle-dir-missing` | 包目录不存在 |
| 2 | `bundle-not-empty` | 导出时包目录非空（**不覆盖**） |
| 3 | `manifest-missing` | 包内无清单 |
| 4 | `manifest-malformed` | 清单不可解析或行数不是恰好 8 |
| 5 | `manifest-version-unsupported` | 版本不是 1 |
| 6 | `manifest-checksum-mismatch` | 自校验和对不上 |
| 7 | `declaration-missing` | 两条声明缺一或被改 |
| 8 | `file-name-not-allowed` | 清单里的名字不在白名单 |
| 9 | `file-missing` | 清单声明的文件在包内不存在 |
| 10 | `file-bytes-mismatch` | 字节数对不上 |
| 11 | `file-lines-mismatch` | 换行数对不上 |
| 12 | `file-checksum-mismatch` | 内容校验和对不上 |
| 13 | `unexpected-bundle-file` | 包内有清单与白名单之外的文件（防夹带） |
| 14 | `target-dir-missing` | 目标目录不存在 |
| 15 | `target-not-empty` | 目标侧白名单文件已存在且非零长度（**不覆盖**） |
| 16 | `write-failed` | 写入阶段失败 |
| 17 | `read-failed` | 读取阶段失败 |

**原子性边界（诚实声明）**：写入顺序固定，但**跨文件不是事务**。中途失败返回 `write-failed` 并留下已写文件，**不回滚**——回滚等于静默修复。排障时按 `write-failed` 出现在哪个文件判断到哪一步，清空目标目录后重导即可。

### 30.7 排障口径

| 现象 | 读什么 | 怎么办 |
| --- | --- | --- |
| `code=2 bundle-not-empty` | 导出目标目录里已有东西 | 换空目录，或人工确认后清空 |
| `code=6 manifest-checksum-mismatch` | 清单被改过（含**格式仍合法**的改，如改换行数） | 包已损坏，重新导出；不要手工「修」清单 |
| `code=10/11/12` | 包内文件被改；`12` 是同长度篡改，只有校验和能抓 | 重新导出；不要用包内文件覆盖源 |
| `code=13 unexpected-bundle-file` | 包被塞进了白名单外文件 | 删掉它；白名单封闭是有意的 |
| `code=15 target-not-empty` | 目标已有状态文件 | **不要覆盖**：确认目标确实该被替换后，清空 4 个白名单文件再导（零长度文件可接受） |
| `code=16 write-failed` | 权限 / 磁盘 | 目标可能留下**部分文件**（非事务、不回滚）；清空目标后重导 |
| 导出报 `absent=K`（K>0） | 源侧缺文件 | 正常：三个主存储容忍缺失；但 `memory.fasti.tasks` 缺失意味着没有待落盘维护任务 |

### 30.8 边界与门槛

- 端口仍 10、placeholder 仍 `["SelfSocialPort", "ModelPort"]`、`fasti-core` 依赖仍为空、事件种类最大仍 55；
- `trace_hash` / `trace_hash_v2` / `trace_hash_outbound` / `trace_hash_semantic` 四条链未漂移，矩阵 131 行 / 12 卷不变；
- 门槛口径不变：门槛 7 仍为**部分成立**，门槛 8 **无任何结论**；组件计数 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌（口径不同，不得换算）；
- M49 只证明「导出 / 导入的字节一致性、清单自校验、拒绝路径零写入可判定」可引用、可审计、可重放、可回滚；**不**证明行可被当前 reader 解析，**不**证明跨设备后身份 / 关系 / 恢复检测不报差异，**不**证明任何模型能力、人格、自我意识或主观体验；
- **遗留第 1 条已修（M49.1）**：`scripts/backup-drill.sh` 的备份对象已纳入 `memory.fasti.tasks`（按**可选**处理，见 §31）。

## 31. M49.1 备份口径对齐：维护日志为什么可选、谁看不见它、怎么排障

### 31.1 备份对象 = 三个必选 + 一个可选

| 文件 | 备份侧口径 | 为什么 |
| --- | --- | --- |
| `memory.fasti` / `goals.fasti` / `learning.fasti` | **必选**（缺则演练失败，口径不变） | 三个主状态文件 |
| `memory.fasti.tasks` | **可选**（存在才备份 / 暂存 / 恢复 / 校验） | 记忆维护日志，路径 = 记忆路径 + `.tasks`，持有**已接受但未落盘**的维护任务。**它只在首次 `accept` 维护批次时创建**（`MaintenanceJournal::open` 遇到路径不存在直接返回空日志、**不建文件**；`accept` 时才写首行），所以**不存在是常态** |

**为什么不能直接加进必选清单**：那会让绝大多数正常部署（从未接受过维护批次）的演练无谓失败。可选口径既补上数据缺口，又不改变既有必选语义。

**为什么存在时必须一起备份**：漏掉它等于丢掉「已接受但未落盘」的维护任务——这类任务在记忆侧还没落盘，只存在于日志里。

两处白名单必须一致，由 `crates/fasti-maintenance/tests/m49_1_backup_alignment_tests.rs` 静态锁定（6 项）：备份侧「必选 ∪ 可选」== `scripts/migrate.py` 的 `STATE_FILES`（4 个）；日志在 `crates/*/src` 里**不得被命名**；`status` 仍只体检三个主文件。

### 31.2 日志的语法与三种状态

| 项 | 内容 |
| --- | --- |
| 首行 | `FASTI-MAINTENANCE-V1`，或 `FASTI-MAINTENANCE-V2,<watermark>` |
| 后续行 | `A,<task_id>`（接受）/ `C,<task_id>`（完成）；`task_id` 必须是非零 u64 |
| **撕裂尾行** | **不是损坏**：下次打开存储时 `MaintenanceJournal::open` 会**静默截断**（已完整行不丢、不报错）。因此演练的撕裂对象仍是 `learning.fasti`，**不对日志做「必须报人工处置」的演练**——那会与真实语义相反 |
| **损坏** | 未知行 / `C,` 没有对应的 `A,` / `task_id == 0` / 首行不可解析 → `PortError::Corrupted` → **记忆存储打不开** → 真实运行硬失败 |
| **打开会写盘** | `open` 遇到撕裂尾行会 `truncate_and_sync_path` 截断 → 备份 / 恢复必须**字节级**，**不得**为了「顺手修一下」打开存储端口 |

### 31.3 谁看不见日志（诚实边界）

- **`status` 看不见**：`STATUS_STATE_FILES` 只有三个主文件（`[status::StateFileSpec; 3]`）。日志损坏时 `status` 仍可能报「可继续」，而真实运行会 `autonomy I/O error: open memory store: Corrupted`。
- **为什么不修**：日志**不能在 crate 源码里被命名**——M39 要求 `crates/*/src` 内 `.fasti` 字面量集合**恰好**等于冻结 6 名，`"memory.fasti.tasks"` 一旦出现就打破 `no_concrete_fourth_state_file_name_exists_in_sources`。唯一路径是在 `status.rs` 里由组合根给出的 `memory.fasti` **动态派生** `<name>.tasks`（M39 自述「不覆盖运行时动态拼接的路径，该缺口由部署侧单写者约束承担」），但这会改动 M45.4 冻结入口的退出码语义 → **登记为候选，需独立里程碑评估**（§31.5）。
- **备份演练只有 `--ticks > 0` 才覆盖日志**：真实运行会打开记忆存储并解析日志；`--ticks 0` 时日志损坏**不会**被发现。

### 31.4 排障口径

| 现象 | 读什么 | 怎么办 |
| --- | --- | --- |
| `journal=absent` | 源侧没有维护日志 | 正常：从未接受过维护批次。三个主文件仍已备份 |
| `journal=present` 但 `files=3` | 脚本与本节不一致 | 停下核对 `OPTIONAL_STATE_FILES`；`m49_1_backup_alignment_tests.rs` 会先失败 |
| `post-restore run N could not load the restored state: ... open memory store: Corrupted` | **恢复出来的日志损坏**（备份本身就坏了，或恢复时被截断） | 换更早的备份；不要手工「修」日志行——`A,` / `C,` 语义错乱比缺行更危险 |
| 演练通过但真实运行报 `open memory store: Corrupted` | 用了 `--ticks 0`，或日志是在演练之后才损坏 | 用 `--ticks > 0` 重跑演练；恢复后先跑一次短运行再恢复服务（§19.3 第 5 步） |
| 想确认日志是否被备份 | `backup/MANIFEST.txt` 里应有 `memory.fasti.tasks <sha256> <字节数> FASTI-MAINTENANCE-V1` 一行 | 缺这行说明日志没进备份 |

### 31.5 边界与门槛

- 端口仍 10、placeholder 仍 `["SelfSocialPort", "ModelPort"]`、`fasti-core` 依赖仍为空、事件种类最大仍 55；
- `trace_hash` / `trace_hash_v2` / `trace_hash_outbound` / `trace_hash_semantic` 四条链未漂移，矩阵 131 行 / 12 卷不变；
- 门槛口径不变：门槛 7 仍为**部分成立**，门槛 8 **无任何结论**；组件计数 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌（口径不同，不得换算）；
- M49.1 只证明「备份与迁移使用同一封闭白名单、日志存在时一并备份恢复并校验」可引用、可审计、可重放；**不**承诺任何 RPO / RTO，**不**证明日志可被当前 reader 解析，**不**证明任何模型能力、人格、自我意识或主观体验；
- **遗留（未修）**：`status` 对维护日志不可见（§31.3）；`--ticks 0` 的演练不覆盖日志可加载性；日志撕裂尾行会被静默截断、演练不报告。
