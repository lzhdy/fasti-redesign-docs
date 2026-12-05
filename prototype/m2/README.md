# FasTI M2：Rust 核心与性能预算

M2 把 M1 的契约原型迁移到 Rust 核心运行时，并在个人电脑上建立第一份可复现性能基线。M1 Python 原型保留为契约与回归基线，不进入 M2 热路径。

## 已冻结决策

- 核心运行时：Rust。
- Python：离线测试编排、研究脚本、性能报告、慢速策略原型和模型适配层。
- C/C++：硬件驱动、现有 SDK、SIMD/专用计算，通过进程和端口隔离。
- 大模型推理：独立进程或服务，不进入 L0/L1 硬实时回路。
- 性能按时间尺度分层，不设单一总延迟。
- 所有数值先作为设计预算，必须由实机基准校准。

## 后续路线图

【实读】M26 起的完整里程碑路线、依赖顺序、验收断言和明确非目标见 [`docs/M26-ROADMAP-2026-12-03.md`](docs/M26-ROADMAP-2026-12-03.md)。该文件保留 M26 开工前的路线判断，并在文首补注阶段推进状态；后续 M31–M47 排期以该路线图和各里程碑工单共同约束。

## 个人电脑基准

| 项目 | 配置 |
| --- | --- |
| 机型 | MSI Vector GP68HX 13VH |
| CPU | Intel Core i7-13700HX，16 核 24 线程 |
| 内存 | 32 GB（系统报告 34,045,472,768 字节） |
| GPU | NVIDIA GeForce RTX 4080 Laptop，12,282 MiB 显存 |
| 系统 | Windows 11 家庭中文版，64 位 |
| 工具链 | Rust 1.100.1、Python 3.13.18、Git |

【实读】以上配置于 2026-12-02 从个人电脑 `Get-CimInstance` 与 `nvidia-smi` 读取。

## 初始性能预算

| 层级 | 范围 | 初始预算 |
| --- | --- | --- |
| L0 | 反射、安全门控、紧急动作 | p99 < 1 ms，p99.9 < 5 ms |
| L1 | 神经快事件、注意抢占、模式广播 | p99 < 5 ms |
| L2 | 评价、决策、行动选择 | p99 < 50 ms |
| L3 | 躯体、内分泌、动机慢调节 | 10–100 ms tick |
| L4 | 记忆热查询 | p99 < 5 ms；完整检索 < 100 ms |
| L5 | 睡眠、巩固、离线学习 | 秒至小时，可暂停/恢复 |
| L6 | 大模型/感知模型推理 | 100 ms 至数秒，独立进程 |

L0 的 `< 1 ms` 是个人电脑上的工程设计目标，不宣称 Windows 满足硬实时保证。未来若进入安全关键或强实时硬件，L0 必须下沉到 RTOS、微控制器或专用实时核。

## M2 Rust 核心结构

```text
prototype/m2/
├── Cargo.toml
├── crates/
│   ├── fasti-core/
│   │   ├── src/
│   │   │   ├── event.rs       固定尺寸事件，热路径零堆分配
│   │   │   ├── clock.rs       逻辑时钟、事件序号、因果父节点
│   │   │   ├── bus.rs         有界非阻塞事件通道
│   │   │   ├── world_boundary.rs M27 世界边界、外部信封、有界输入/输出队列
│   │   │   ├── neural.rs       M29 有界神经订阅、调质、唤醒、显著性与反射裁决
│   │   │   ├── scheduler.rs   L0–L6 多速率调度
│   │   │   ├── somatic.rs     躯体状态单一写者、内感受调节与 Thermal 不可用接口位
│   │   │   ├── endocrine.rs   HPA/HPT/Social 慢变量、慢性基线与参数反馈
│   │   │   ├── motivation.rs  压力与自我打断
│   │   │   ├── drive.rs       有界内生驱动状态
│   │   │   ├── goal.rs        持久目标账本与生命周期
│   │   │   ├── goal_store.rs  目标存储端口、文件 journal 与快照
│   │   │   ├── memory.rs      有界内存四类记忆、证据/父事件/关系键索引
│   │   │   ├── self_model.rs  M35 最小自我快照引用、版本/原因/证据/父事件与重建
│   │   │   ├── other_model.rs M36 他者身份引用、行为证据、有界假设/反例/关系权重与重建；M44.2 衰减按完整陈旧周期计次（`OTHER_DECAY_PERIOD_NS` 拍板值 + per-identity 幂等计数）
│   │   │   ├── social_mirror.rs M37 社会镜映候选、来源分级、冲突/回滚与进程内修订层
│   │   │   ├── l6_model.rs     M40 L6 ModelPort、版本化只读快照、Placeholder/脚本适配器与稳定指纹
│   │   │   ├── l6_proposal.rs  M40 有界内存 ProposalEnvelope 候选区、TTL、处置与回滚
│   │   │   ├── l6_coordinator.rs M40 Runtime L6 协调器、逻辑熔断、统计与候选盖戳
│   │   │   ├── language_control.rs M41 有界语言文本、封闭枚举、版本指纹与无原文 numeric receipt
│   │   │   ├── language_interpreter.rs M41 Placeholder/Scripted 确定性语言解释器与弃权/澄清/拒绝
│   │   │   ├── language_session.rs M41 容量 32 的易失语言会话、TTL 与 numeric audit
│   │   │   ├── stable_provenance.rs M42a V4 provenance、六类先验、回滚链与分域卫生报告
│   │   │   ├── growth_registry.rs M42b/M42c 能力/矫正封闭台账、生命周期门控、可塑性软窗口、有界样本与事件溯源重放
│   │   │   ├── identity_ownership.rs M43 身份价值注册表、认领/冲突/异议/复审/退出状态机与稳定认领硬门控
│   │   │   ├── identity_narrative.rs M43 自传数值版本链、换模型迁移重检账本与 live 引用校验
│   │   │   ├── identity_acceptance_tests.rs M43 卷 12 十二问 in-crate 验收脚本（#[cfg(test)]，不进生产构建）
│   │   │   ├── other_recovery.rs M44.3 跨会话关系恢复差异只读报告（六个封闭原因码 + 恢复值，零 IO、不修复）
│   │   │   ├── identity_scope_jump.rs M44.4 重启前后身份 scope 跳变只读检测（五个封闭原因码，零 IO、不修复）
│   │   │   ├── ports.rs       内存/文件/故障注入端口适配、Memory V1-V4 迁移、R/G/S 成长流水、IV/IE/IC/IN/IT 身份行与原子备份
│   │   │   ├── port_contracts.rs  十类端口元数据、trait、测试适配器与现有状态适配器
│   │   │   ├── action.rs      行动候选与门控
│   │   │   ├── attention.rs   Appraisal、有界注意工作记忆与进展见证
│   │   │   ├── decision.rs    八账本决策、受限短程规划、仲裁与种子探索
│   │   │   ├── sandbox.rs      确定性四区沙箱、有界动作效果与证据令牌
│   │   │   ├── learning.rs     情境分桶期望奖励/快慢误差 EMA 账本与有界淘汰
│   │   │   ├── learning_store.rs  学习存储端口、内存/文件假实现、有界压缩、M39.2 候选处置行与 M39.3 压缩健康/硬上界
│   │   │   ├── cross_file.rs   M39.4 跨文件水位只读检测（纯函数，不写状态、不发事件）
│   │   │   ├── audit.rs       有界只读审计环
│   │   │   └── runtime.rs     最小闭环组合根（记忆/目标/学习三存储泛型、成长注册表启动重建与权威持久窄门、身份账本七个 crate 私有窄门与只读决策提示，M44 只读 `other_recovery_report()` 与身份 scope 跳变计数，L6 ModelPort 泛型默认 Placeholder）
│   │   └── tests/             跨模块契约测试（含 M40 双 Runtime 重放、M41 语言控制八问、M42a 持久 provenance、M42b 成长矫正边界、M42c R/G/S 持久重放/故障回滚、M43 身份持久/决策投影/静态边界、M39 候选处置/压缩健康/崩溃 drill/静态边界、M44 关系恢复差异/身份 scope 跳变/四关系条件对照与无泄漏、过载/断连/有界输出/真实进程崩溃）
│   └── fasti-bench/
│       ├── src/main.rs        micro/burst/soak/ipc-echo/concurrent/concurrent-soak/scheduled/ports/memory/maintenance/maintenance-batch/maintenance-journal/maintenance-journal-compact/goals/attention/decision/sandbox 十七种基准模式
│       └── src/bin/relationship-contrast.rs M44.5 四关系条件对照入口（只读；零 `.fasti` 文件名字面量、零写文件 API，状态目录由脚本创建、状态文件路径由 `--state-file` 传入）
│   └── fasti-maintenance/
│       ├── src/main.rs             L5 独立维护进程入口（支持 --detached）
│       ├── src/lib.rs              accept/resume/compact/status/health/quit 行协议
│       ├── src/supervisor.rs      健康探测、重启退避、崩溃循环熔断与运行审计
│       ├── src/bin/fasti-maintenance-supervisor.rs
│       │                          独立维护进程监督器入口
│       ├── src/bin/fasti-maintenance-status.rs
│       │                          监督器状态只读查询入口
│       └── src/bin/fasti-maintenancectl.rs
│                                  start/stop/status 运维入口
│   └── fasti-autonomy/
│       ├── src/lib.rs              M25 自主闭环驱动、M38 活性/模型 fault 报告、重启恢复、trace hash、L2/L3 基准与 M39.6 资源上界自描述/压缩健康
│       ├── src/main.rs             soak/bench CLI
│       └── tests/autonomy_tests.rs 确定性重放、恢复、故障注入、学习有效性与预算测试
├── benchmarks/                实机基准报告与原始输出
├── deploy/systemd/            内置监督器与 systemd 外部监督部署样例
├── docs/                      运维手册、M26 起路线图、M26–M44（含 M39）工单与阶段收口记录、M44 外部长期观察协议立项
└── scripts/                   Linux 分层门禁/soak、Windows 验证、Python IPC、维护进程基准、M19 故障演练与 M44.5 关系条件对照脚本（不进 CI）
```

## 运行验证

Windows：

```powershell
cd prototype/m2
.\scripts\verify.ps1
```

Linux/macOS：

```bash
cd prototype/m2
./scripts/verify.sh
```

CI 分为两层：仓库根 `.github/workflows/ci.yml` 是 PR 阻断门禁，在 Ubuntu/Rust 1.100.1 上执行 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1`、`cargo build --workspace --all-targets` 和 `./scripts/ci-smoke.sh`；`.github/workflows/release-gate.yml` 是 release 长门禁，先运行完整 `./scripts/verify.sh`，再运行 `./scripts/soak.sh` 并通过 `actions/upload-artifact@v7.0.2` 上传 manifest、双份 JSON/stderr、状态文件和 SHA-256 证据。`rust-toolchain.toml` 固定 Rust 1.100.1 与 rustfmt 组件。真实子进程演练和 Python IPC 自测保留在 release `verify.sh`，30 分钟 realtime soak 只进入 Release Gate/手工复跑，不阻塞普通 PR。M26/M27 首版 CI 曾使用 Rust 1.75，当时暴露的 `const fn` 浮点限制已由 `283fbe5` 修复、监督器 clean-exit stdout 竞态已由 `12502e1` 修复；这些是历史记录，当前 MSRV 已升至 1.100.1。

只跑基准：

```bash
cargo run --release -p fasti-bench -- --iterations 200000
```

突发/过载基准：

```powershell
cargo run --release -p fasti-bench -- --mode burst --iterations 5000 --burst-size 256 --bus-capacity 64
```

多生产者并发基准：

```powershell
cargo run --release -p fasti-bench -- --mode concurrent --producers 4 --iterations 100000 --bus-capacity 1024 --max-batch 64
```

调度器与高水位降级基准：

```powershell
cargo run --release -p fasti-bench -- --mode scheduled --iterations 100000 --burst-size 64 --bus-capacity 1024 --preload-percent 80
```

内存/文件端口写穿基准：

```powershell
cargo run --release -p fasti-bench -- --mode ports --iterations 50000
```

记忆热召回基准：

```powershell
cargo run --release -p fasti-bench -- --mode memory --iterations 50000
```

单任务维护与幂等 no-op 基准：

```powershell
cargo run --release -p fasti-bench -- --mode maintenance --iterations 1000
```

批量维护与文件组提交基准：

```powershell
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 4096 --batch-size 1
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 512 --batch-size 8
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 128 --batch-size 32
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 32 --batch-size 128
```

`--iterations` 在批量模式下表示批次数；以上四种命令各处理 4,096 个任务，便于比较单任务摊薄成本。

维护接受/完成日志与崩溃续跑基准：

```powershell
cargo run --release -p fasti-bench -- --mode maintenance-journal --iterations 128 --batch-size 8
```

维护日志压缩与规模基准：

```powershell
cargo run --release -p fasti-bench -- --mode maintenance-journal-compact --iterations 20 --journal-tasks 50000
```

目标账本生命周期基准：

```powershell
cargo run --release -p fasti-bench -- --mode goals --iterations 200000
```

注意分配周期基准：

```powershell
cargo run --release -p fasti-bench -- --mode attention --iterations 200000
```

决策与短程规划基准：

```powershell
cargo run --release -p fasti-bench -- --mode decision --iterations 200000
```

沙箱行动与情境学习基准：

```powershell
cargo run --release -p fasti-bench -- --mode sandbox --iterations 20000
```

烟测要求输出包含 `iterations=20000`，且 `sandbox_actions`、`learning_updates` 与迭代数同量级；若计数仍停留在个位数/低十位（Runtime 空转模式），判定基准未覆盖真实行动与学习路径，不得视为通过。

M38 分层自主闭环烟测与长稳入口：

```bash
# PR 级：sandbox 20k + autonomy 1000 tick，硬断言 passed、目标不丢不重和三类模型 fault 为 0
./scripts/ci-smoke.sh

# Release 级：全量测试、长 benchmark、maintenance/IPC 与 PR smoke
./scripts/verify.sh

# Release Gate：1800 秒 realtime + 18000 tick 无睡眠 deterministic replay + manifest/SHA-256 artifact
./scripts/soak.sh
```

需要手工复跑单条命令时，短 soak 与 L2/L3 tick 基准如下：

```bash
cargo run --release -p fasti-autonomy -- --ticks 1000 --tick-ms 20 --restart-ms 140 --decision-ms 40 --goal-cooldown-ms 500 --progress-sec 3600 --state-dir /tmp/fasti-autonomy-smoke
cargo run --release -p fasti-autonomy bench --iterations 20000 --state-dir /tmp/fasti-autonomy-bench
```

30 分钟真实 soak 与同逻辑无睡眠重放优先由 `./scripts/soak.sh` 统一执行；手工命令保留在运维手册 `docs/MAINTENANCE-OPERATIONS.md` 第 14 节。

`fasti-autonomy` 只通过 Runtime 公开 API 注入环境事件、提议/激活目标、执行 tick/pump 和恢复文件存储；定时器不直接生成目标。输出 JSON 包含目标、行动、学习、活性窗口/最大无进展 gap、self/other/social 模型 fault、队列/审计/学习容量、RSS、状态文件字节数、tick overrun 和 trace hash。`stalled_windows` 不是必须清零的字段，硬断言是 `max_progress_gap_ticks <= max_allowed_progress_gap_ticks`；tick overrun 是平台调度观测，不进入确定性语义状态。

L5 独立维护进程与 Python 编排：

```powershell
cargo build --release -p fasti-maintenance --bins
python .\scripts\maintenance_client.py --self-test
python .\scripts\bench-python-maintenance.py --iterations 200 --warmup 20 --batch-size 8
cargo run --release -p fasti-maintenance --bin fasti-maintenance-supervisor -- --memory-file .\target\release\memory.txt
cargo run --release -p fasti-maintenance --bin fasti-maintenance-status -- --memory-file .\target\release\memory.txt
cargo run --release -p fasti-maintenance --bin fasti-maintenancectl -- start --memory-file .\target\release\memory.txt
cargo run --release -p fasti-maintenance --bin fasti-maintenancectl -- status --memory-file .\target\release\memory.txt
cargo run --release -p fasti-maintenance --bin fasti-maintenancectl -- stop --memory-file .\target\release\memory.txt
python .\scripts\maintenance_resilience.py self-test
python .\scripts\maintenance_resilience.py sigkill --rounds 3
python .\scripts\maintenance_resilience.py fault-drills
python .\scripts\maintenance_resilience.py soak --seconds 600 --interval 0.05 --batch-size 8 --kill-every 30
```

带内存高水位采样的 soak（Windows）：

```powershell
.\scripts\run-soak.ps1 -Seconds 60 -BusCapacity 1024
```

Python → Rust IPC 往返基准：

```powershell
python .\scripts\bench-python-ipc.py --iterations 10000 --warmup 1000
```

该基准使用 stdin/stdout 逐行请求/响应：每个请求在 Rust 侧执行一次“世界事件注入 → pump → 输出消费”，测量 Python 编排、进程 IPC 和 Rust 最小闭环的总往返成本。它用于校准适配层边界，不把 Python 放进 L0/L1 热路径。

## 当前验收口径

1. `cargo fmt --all -- --check` 通过。
2. `cargo test --workspace` 通过。
3. 事件总线、最小闭环、调度器基准可在个人电脑复现。
4. 记录 p50/p95/p99/p99.9/max 和吞吐。
5. 基准结果回写总纲，超预算模块必须优化、降级或拆分。

## 首次实机基准（2026-12-02）

【实读】在个人电脑上执行 `cargo test --workspace`：18 项单元测试 + 2 项集成测试全部通过。Release 微基准连续 3 轮、每轮 500,000 次的结果：

| 项目 | p99 | p99.9 | 吞吐 |
| --- | ---: | ---: | ---: |
| 事件总线往返 | 0.1 μs | 0.2 μs | 约 13.6 M/s |
| 最小闭环 | 0.3 μs | 2.6 μs | 约 6.4 M/s |
| 调度器轮询 | 0.1 μs | 0.1 μs | 约 17.5 M/s |

【推测】当前 Rust 核心微基准相对 L0/L1 初始预算有较大余量，但这不是完整系统结论；真实感知、模型推理、锁竞争、Windows 调度抖动和长期负载仍需后续基准。完整报告见 [`benchmarks/2026-12-02-msi.md`](benchmarks/2026-12-02-msi.md)。

## M3 过载与稳定性基准（2026-12-02）

【实读】M3 增加 `RuntimeStats`、`try_inject_world_event`、有界输出队列和 `drain_outputs`，并用 4 项新集成测试覆盖队列满、输出溢出和断连场景。M3 当时为 19 项单元测试 + 2 项契约测试 + 4 项过载测试；M9 收口时为 38 + 12 + 5。

【实读】突发基准连续 3 轮、每轮 5,000 个 burst × 256 次注入：总线容量 64 时接收 320,000 次、丢弃 960,000 次，丢弃率 75%；pump p99 为 5.3–6.9 μs，p99.9 为 31.2–66.8 μs。60 秒 soak 完成 405,494,587 次闭环，0 丢弃，工作集峰值 7,479,296 字节。首次 1 小时 soak 因 stdout 管道阻塞被判定无效，`run-soak.ps1` 已改为异步排空输出；按用户决定以 1 分钟 soak 收口，复跑完成 466,528,854 次闭环，0 丢弃，工作集峰值 7,536,640 字节。原始结果见 `benchmarks/m3-burst-runs.txt`、`benchmarks/soak-60s-2026-12-02.txt` 与 `benchmarks/soak-1m-2026-12-03.txt`。

## M4 Python → Rust IPC 基准（2026-12-03）

【实读】Rust `ipc-echo` 模式与 Python 往返基准脚本已完成。连续 3 轮、每轮 10,000 次测量：p99 为 42.3–47.2 μs，p99.9 为 82.1–97.1 μs，吞吐约 5.7–6.2 万次/秒。该成本验证了 Python 只承担适配、编排和慢速策略，不进入 L0/L1 热路径。原始结果见 `benchmarks/m4-ipc-runs.txt`，报告见 `benchmarks/2026-12-02-m4-ipc.md`。

## M5 多生产者并发与有界 pump（2026-12-03）

【实读】`pump()` 现在默认最多处理 1,024 个事件，新增 `pump_batch(max_events)` 供调度器显式限制单次消费批量，避免多生产者持续并发时消费者饥饿。新增测试验证每次调用不会超过上限。

【实读】云主机沙箱 Release 基准：1/4/8 个生产者、每生产者 100,000 次发布、总线容量 1,024、`max_batch=64`，连续 3 轮。4 生产者时 pump p99 为 8.6–21.1 μs，8 生产者时为 21.0–21.4 μs；所有已接收事件均被消费，输出溢出为 0。高并发下丢弃率随调度竞争变化，但发布路径始终保持非阻塞。原始结果见 `benchmarks/m5-concurrent-runs.txt`，报告见 `benchmarks/2026-12-03-m5-concurrency.md`。

【实读】10 分钟多生产者 soak：4 生产者、总线容量 1,024、`max_batch=64`，接收 1,267,126,454 次、丢弃 37,817,556,162 次，`accepted == handled == drained`，输出溢出为 0，外层峰值 RSS 8,781,824 字节。详细结果见 `benchmarks/2026-12-03-m5-concurrent-soak.md`。

## M6 调度器接线与过载降级（2026-12-03）

【实读】`Runtime` 已内置 `MultiRateScheduler`，新增 `tick(now_ns) -> TickReport`。有界通道增加共享深度计数；每次 tick 按最高优先级 due lane 选择预算：L0=256、L1=128、L2=64、其余=16；队列达到 75% 水位时预算缩到 1/4（至少 1），并记录 `overload_ticks`。

【实读】Release 基准连续 3 轮、每轮 100,000 次 tick：正常负载 tick p99 为 0.793–1.111 μs，无降级；80% 预填充高水位负载 tick p99 为 1.872–5.530 μs，全部触发降级，队列峰值稳定在 883，处理事件数等于注入事件数，输出溢出为 0。原始结果见 `benchmarks/m6-scheduled-runs.txt`，报告见 `benchmarks/2026-12-03-m6-scheduler.md`。

## M7 端口适配与故障注入（2026-12-03）

【实读】`fasti-core/src/ports.rs` 定义 `MemoryStorePort`，最小方法为 `write`、`recall`、`replay`、`consolidate(task_id)`、`len`；配套三种假实现：`InMemoryStore`、`FileMemoryStore` 和 `FaultingStore`。文件实现使用逗号分行格式做最小持久化往返验证；损坏行会返回 `PortError::Corrupted`，文件 IO 失败返回 `PortError::Io`。

【实读】故障注入支持 `FaultMode::Unavailable`、`Corrupted`、`Timeout` 与 `PartialWrite`，上层可依据显式错误类型做隔离和降级。超时是立即返回的逻辑故障，不睡眠、不阻塞；半写会在文件中留下不完整记录。该工位不接大模型、网络、数据库或生产级持久化；文件实现只验证端口边界，不承诺可靠性、并发写或崩溃恢复。

【实读】第二工位新增 `Runtime::with_store(bus_capacity, audit_capacity, memory_capacity, store)`，默认 `Runtime::new` 仍装配 `InMemoryStore`。运行时先更新有界热记忆索引，再通过端口写穿同一 `MemoryRecord`；端口失败时增加 `memory_write_failures`，并写入父节点为记忆写入事件的 `KIND_AUDIT_FAULT`，载荷包含记忆编号、错误码与内容。失败不会阻断后续动作输出。

【实读】第三工位新增 `FileMemoryStore::with_faults` 与 `set_fault_mode`，支持逻辑超时和半写损坏注入。运行时测试验证两类失败都只产生一次故障统计和审计事件，热记忆与行动输出继续；M7 当时半写后的文件重新加载会返回 `PortError::Corrupted`，M11 已改为失败回滚。M7 收口时为 27 项单元测试 + 5 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。

【实读】第四工位新增 `ports` 基准，连续 3 轮、每轮 50,000 次写入：内存端口 p99 为 0.037–0.039 μs，文件端口 p99 为 18.270–19.124 μs，文件端口约为内存端口的 481.3–516.9 倍；文件端口 p99.9 为 62.138–72.911 μs，最大值为 481.500–631.938 μs。原始结果见 `benchmarks/m7-port-runs.txt`，报告见 `benchmarks/2026-12-03-m7-ports.md`。

【工程约束】文件端口只作为持久化边界假实现，不进入 L0/L1。快路径保留有界内存热索引；文件落盘放到 L4/L5 或独立维护进程，后续按批量/异步方式实现并单独验证背压与一致性。

## M8 记忆生命周期与恢复（2026-12-03）

【实读】`MemoryStorePort` 补齐 `recall(kind, since_ns, limit)`；`MemoryHistory` 改为时间主序 `BTreeMap` 加类型二级索引，召回只访问匹配类型的有序区间，不做全表扫描。`restore` 会校验 ID 非零且唯一、强度不超过 10,000、ID 可继续递增，按时间排序后保留最新容量窗口。

【实读】`Runtime` 新增显式 `recall_memory`、`replay_memory`、`restore_memory`、`consolidate_memory`，并分别写召回、重放、恢复、巩固审计事件。恢复失败不污染热记忆；巩固先在端口成功，再更新热记忆，端口失败时热记忆强度不变。文件端口的 `recall`、`replay`、`consolidate` 也统一受故障注入控制。

【实读】4,096 条热记忆连续 3 轮、每轮 50,000 次召回，p99 为 0.442–0.539 μs，p99.9 为 0.710–3.912 μs。相同云主机 Release 环境下，索引写入使最小闭环 p99 从 M7 基线的 0.202–0.214 μs 上升到 0.523–0.535 μs；事件总线 p99 基本不变。M8 收口时为 33 项单元测试 + 10 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。

【工程约束】当前召回是结构化精确查询，不是语义或向量检索。M8 当时文件巩固仍为非原子重写；M9 已补齐维护任务 ID、检查点和原子替换，见下节。详细结果见 `benchmarks/2026-12-03-m8-memory.md`。

## M9 维护任务幂等与持久化可靠性（2026-12-03）

【实读】`MemoryStorePort::consolidate(task_id)` 与 `Runtime::consolidate_memory(task_id)` 要求非零、单调递增的任务 ID。同一任务或更小任务 ID 重试返回 `duplicate=true`，不重复增强记忆强度；`Runtime::replay_memory(task_id, since_ns)` 保持只读，并把任务 ID 写入审计载荷。

【实读】文件格式升级为 v2，首行记录最后任务 ID。巩固先把检查点和全部记录写入同目录临时文件，执行 `sync_all` 后 rename 原子替换；旧版 v1 文件仍可读取，并在下次巩固时升级。失败时删除临时文件，旧文件保持不变；崩溃遗留的临时文件不会被加载。

【实读】测试覆盖零任务 ID、重复任务、跨会话重试、v1 升级、检查点损坏、临时文件遗留、原子替换失败后重试，以及不可用、损坏、逻辑超时、半写四类故障的运行时隔离。M9 收口时为 38 项单元测试 + 12 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。

【实读】256 条记录、每轮 1,000 次维护基准连续 3 轮：内存巩固 p99 为 0.230–0.311 μs，文件巩固 p99 为 2.195–2.818 ms，文件重复任务 no-op p99 为 0.041–0.077 μs。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.556–0.582 μs，仍远低于 L0/L1 预算。原始输出见 `benchmarks/m9-maintenance-runs.txt`、`benchmarks/m9-micro-runs.txt`，报告见 `benchmarks/2026-12-03-m9-maintenance.md`。

【工程约束】文件端口仍不进入 L0/L1，只在 L5 或独立维护进程执行。当前实现保证进程中断下的原子可见性，不宣称父目录 fsync 或断电级持久化；后续吞吐优化应做批量/组提交，不能削弱检查点与记忆数据的原子性。

## M10 维护批量巩固与组提交（2026-12-03）

【实读】`MemoryStorePort::consolidate_batch(&[u64])` 提供默认逐任务实现；`InMemoryStore` 一次计算整批新增任务数，`FileMemoryStore` 一次计算新增任务数、增强记录并调用一次 `rewrite_all_atomic`。零 ID 在写入前整体拒绝，重复或更小 ID 不重复增强，新任务按输入顺序增加强度；文件端口失败时内存状态、检查点和目标文件均不变。

【实读】`Runtime::consolidate_memory_batch` 只按端口结果中的实际新增任务数增强热记忆，为每个结果写巩固审计事件，并新增批量与批量失败统计。测试覆盖批量与逐任务等价、零 ID 无部分应用、文件批量失败回滚与重试、运行时按新增任务数增强，以及失败不污染热记忆。

【实读】批量基准连续 3 轮、每轮 4,096 个任务、256 条记录：batch=1/8/32/128 的文件吞吐分别为 468–484 / 3,612–3,799 / 15,152–16,379 / 59,089–61,126 任务/秒；batch=128 同轮相对 batch=1 约提升 126–129 倍。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.537–0.552 μs。M10 收口时为 42 项单元测试 + 14 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。原始输出见 `benchmarks/m10-maintenance-batch-runs.txt`、`benchmarks/m10-micro-runs.txt` 与 `benchmarks/m10-lifecycle-verify.txt`，报告见 `benchmarks/2026-12-03-m10-maintenance-batch.md`。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5 或独立维护进程的同步组提交边界。当前不引入线程或异步 worker，也不宣称父目录 fsync 或断电级持久化。

## M11 持久化追加与撕裂尾恢复（2026-12-03）

【实读】`FileMemoryStore::write` 现在在追加返回前执行 `sync_all`；追加或同步失败时尝试截断到追加前长度。`PartialWrite` 注入也走同一回滚路径，不再留下永久损坏尾行。加载器只把最后一个换行之后的未完成行视为撕裂尾，并且只在完整行全部解析成功后截断及同步；完整坏行、坏检查点和坏 UTF-8 仍返回 `Corrupted`。

【实读】新增测试覆盖撕裂尾恢复、完整坏行不被撕裂尾掩盖、部分追加回滚，以及运行时部分写失败后的文件可重开。M11 收口时为 45 项单元测试 + 14 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。

【实读】连续 3 轮、每轮 50,000 次端口写穿：内存 p99 为 0.034–0.037 μs，文件 p99 为 0.298–0.405 ms，文件吞吐为 5,020–5,538 次/秒。相对 M7 未同步追加的 18.270–19.124 μs，文件 p99 约增加 15.6–22.2 倍。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.537–0.570 μs。原始输出见 `benchmarks/m11-port-runs.txt`、`benchmarks/m11-micro-runs.txt` 与 `benchmarks/m11-lifecycle-verify.txt`，报告见 `benchmarks/2026-12-03-m11-persistence-recovery.md`。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界。当前保证单条追加返回前的文件同步和进程中断后的撕裂尾恢复，不宣称父目录 fsync、首次创建目录项或断电级持久化。

## M12 维护任务日志与崩溃续跑（2026-12-03）

【实读】`FileMemoryStore` 新增 `<memory-file>.tasks` 侧车日志，首行为 `FASTI-MAINTENANCE-V1`，后续使用 `A,<task_id>` 记录接受、`C,<task_id>` 记录完成。`accept_maintenance_batch` 先同步写接受日志；`resume_maintenance_batch` 读取 pending 任务，调用 M10 批量巩固后同步写完成标记。重复接受不重复入队，重复完成幂等。

【实读】`MaintenanceResumeOutcome` 同时返回 `outcomes` 与 `journal_error`。若记忆已经提交但完成日志写入失败，接口返回 `Ok` 并携带 `journal_error`，任务保持 pending；下次续跑由 M9/M10 检查点判为 duplicate，不二次增强。运行时仍按实际新增任务数增强热记忆，并单独记录日志失败统计与审计故障。

【实读】测试覆盖接受后崩溃、记忆提交后完成标记前崩溃、完成标记后重开、重复接受、零 ID 原子拒绝、撕裂尾恢复、完整坏行拒绝、空日志重初始化，以及完成日志失败后的安全重试。M12 收口时为 51 项单元测试 + 15 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。

【实读】连续 3 轮、每轮 128 批、256 条记录，batch=1/8/32/128 的日志任务吞吐分别为 350–402 / 2,806–3,044 / 5,647–12,174 / 31,481–32,682 任务/秒；batch=128 的日志 p99 为直接批量巩固的 2.26–3.14 倍。最小闭环连续 3 轮、每轮 200,000 次 p99 为 0.529–0.621 μs；端口写穿内存 p99 为 0.034–0.039 μs、文件 p99 为 0.274–0.353 ms。原始输出见 `benchmarks/m12-maintenance-journal-runs.txt`、`benchmarks/m12-micro-runs.txt`、`benchmarks/m12-port-runs.txt` 与 `benchmarks/m12-lifecycle-verify.txt`，报告见 `benchmarks/2026-12-03-m12-maintenance-journal.md`。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界。当前不压缩日志，不引入线程或异步 worker，也不宣称父目录 fsync 或断电级持久化；日志压缩与批量回收留待后续里程碑。

## M13 真实进程崩溃演练（2026-12-03）

【实读】新增 `tests/crash_recovery_tests.rs`。父进程启动同一测试二进制的 `crash_drill_child`，子进程到达指定阶段后写 ready 文件并休眠，父进程调用 `Child::kill()`；Linux 下断言退出信号为 `SIGKILL`，随后重新打开 `FileMemoryStore` 核验状态。

【实读】连续 3 轮实测：接受日志后崩溃时 pending `[1,2]`、检查点 0，续跑应用 2 个任务一次；记忆提交后崩溃时 pending `[1,2]`、检查点 2，续跑全部 duplicate，强度保持 7,000；完成标记后崩溃时 pending 为空、检查点 2，无任务可续跑。

【实读】M13 只增加集成测试，不修改生产 API，不引入崩溃钩子、线程或异步 worker。全量 `verify.sh` 通过：51 项单元测试 + 15 项契约测试 + 4 项真实进程崩溃测试 + 5 项过载测试。原始输出见 `benchmarks/m13-crash-drill-runs.txt` 与 `benchmarks/m13-lifecycle-verify.txt`，报告见 `benchmarks/2026-12-03-m13-crash-drill.md`。

【工程约束】M13 验证进程崩溃恢复，不宣称多写者并发、机器断电、父目录 fsync 或断电级持久化。ready 文件仅用于测试同步，不参与持久化语义。

## M14 维护日志增长治理（2026-12-03）

【实读】`MaintenanceJournal` 改为有序 `Vec` 加 `HashMap` 索引与 pending 计数，加载、接受和完成标记不再做全历史线性判重。新增 `FASTI-MAINTENANCE-V2,<watermark>` 格式，V1 保持向后兼容；水位以下 ID 视为已覆盖，水位以上已完成条目保留。

【实读】压缩只在无 pending 时执行，目标水位取 journal 与记忆检查点的较大值；先写同目录临时文件并 `sync_all`，再原子 `rename`，失败时旧日志不变。接受新批次前若日志达到 1,024 条且无 pending，则自动压缩。关键实现见 `crates/fasti-core/src/ports.rs:260-483`、`ports.rs:613-622`。

【实读】50,000 个已完成任务的日志从 777,809 字节降到 27 字节，重开 p99 从 5.713–6.552 ms 降到 0.043–0.049 ms。压缩前、压缩后真实子进程 `SIGKILL` 演练连续 3 轮通过；全量 verify 通过：56 项单元测试 + 15 项契约测试 + 6 项真实进程崩溃测试 + 5 项过载测试。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界。M14 不引入多写者协议，不宣称父目录 fsync、机器断电或文件系统掉数据后的持久性。报告见 `benchmarks/2026-12-03-m14-journal-compaction.md`，原始输出见 `benchmarks/m14-crash-drill-runs.txt`、`benchmarks/m14-journal-compact-runs.txt` 与 `benchmarks/m14-lifecycle-verify.txt`。

## M15 L5 独立维护进程与 IPC 编排（2026-12-03）

【实读】新增 `fasti-maintenance` 二进制，通过本机 stdin/stdout 提供 `accept / resume / compact / status / quit` 行协议。进程启动时自动续跑 pending；续跑失败以非零码退出并交给监督器重试。关键实现见 `crates/fasti-maintenance/src/lib.rs:32-121`、`src/main.rs:5-42`。

【实读】Python 新增 `MaintenanceClient`，覆盖完整命令链与 `SIGKILL` 后重启自动续跑。真实子进程测试验证 worker 接受任务后被强制终止，重启后检查点前进、pending 清空且记忆只增强一次。

【实读】连续 3 轮 IPC 基准：Python→worker `status` p99 为 26.168–27.269 μs，`accept + resume`（batch=8）p99 为 1.097–1.919 ms。全量 verify 通过：56 项核心单元 + 15 项契约 + 6 项真实崩溃 + 5 项过载 + 3 项维护进程单元 + 2 项维护进程集成测试。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5/独立维护进程的持久化边界。当前为单写者部署模型，不引入多写者锁协议；stdin/stdout 仅用于本机可信进程，不提供网络服务、认证或多租户隔离，也不宣称父目录 fsync 或断电级持久化。报告见 `benchmarks/2026-12-03-m15-maintenance-worker.md`，原始输出见 `benchmarks/m15-maintenance-ipc-runs.txt` 与 `benchmarks/m15-lifecycle-verify.txt`。

## M16 维护进程监督器（2026-12-03）

【实读】新增 `fasti-maintenance-supervisor` 二进制与 `supervisor` 库模块。监督器独占 worker stdin/stdout，对外沿用 M15 行协议；保留命令 `health` 的专用响应由监督器过滤，不转发给客户端。

【实读】支持正常退出不重启、异常退出自动重启、启动失败重试、健康超时终止重启、指数退避与抖动、稳定运行后退避重置、崩溃循环超限后非零退出。客户端输入在重启期间进入有界队列，超限返回 `err\tsupervisor_backpressure`。

【实读】维护进程测试共 12 项通过，其中 5 项 supervisor 真实子进程集成测试覆盖正常退出、SIGKILL、启动失败、健康超时和连续崩溃；全量 verify 通过。报告见 `benchmarks/2026-12-03-m16-supervisor.md`，原始输出见 `benchmarks/m16-lifecycle-verify.txt`。

【工程约束】文件端口仍不进入 L0/L1；维持单写者和本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。

## M17 可观测性与运行审计（2026-12-03）

【实读】监督器事件升级为带时间戳、事件名、worker 代次和键值字段的 `SupervisorEvent`，继续写 stderr。新增默认 256 条的有界审计环，记录丢弃数；容量为 0 时只丢弃审计，不破坏主循环。

【实读】新增重启、健康失败、启动失败和最近/累计/最大恢复耗时统计。监督器原子维护 `<memory-file>.supervisor.json`，包含最近 16 条结构化事件以查询退避历史；`fasti-maintenance-status --memory-file <path>` 可只读查询状态、恢复统计和最近失败原因。

【实读】真实子进程测试验证 SIGKILL 恢复后 `generation=2`、`restarts=1`、`worker_alive=true` 且状态查询可用；崩溃循环超限后状态为 `failed`。维护进程测试共 16 项通过，全量 verify 通过。报告见 `benchmarks/2026-12-03-m17-observability.md`，原始输出见 `benchmarks/m17-lifecycle-verify.txt`。

【工程约束】状态与审计仅属于 L5 运维面，不是持久化真相源；不进入 L0/L1，不引入网络、认证、多租户或多写者。

## M18 运维接口与部署样例（2026-12-03）

【实读】新增 `fasti-maintenancectl start / stop / status`。`start` 支持 PID 文件、日志文件和关键监督参数，创建独立会话并等待状态文件进入 `running`；`stop` 发送 SIGTERM，超时后升级为 SIGKILL；重复启动会被 PID 文件拒绝。

【实读】监督器新增 PID 文件生命周期和 SIGTERM/SIGINT 停止处理；`--detached` 只忽略 stdin EOF，不 fork。worker 新增 `--detached`，可在 systemd 直接托管时保持存活。

【实读】新增 `deploy/systemd/fasti-maintenance-internal.service` 与 `fasti-maintenance-external.service`。两者互斥：内置监督器方案使用 `Restart=no` 避免双重监督；外部监督方案使用 systemd `Restart=on-failure` 和启动限流，但不提供应用级健康检查与恢复统计。

【实读】真实子进程测试覆盖 detached 启动、状态查询、重复启动拒绝和停止后状态收敛；维护进程测试共 18 项通过。部署说明见 `deploy/systemd/README.md`，报告见 `benchmarks/2026-12-03-m18-operations.md`。

【工程约束】同一 `<memory-file>` 只能选择一个监督者；文件端口仍不进入 L0/L1，不引入网络、认证、多租户、多写者或断电级持久化承诺。

## M19 长稳、故障注入与性能基准（2026-12-03）

【实读】新增 `scripts/maintenance_resilience.py`，统一执行真实 SIGKILL、启动失败、健康超时、崩溃循环、恢复延迟、IPC、日志增长和 10 分钟 soak。监督器新增 500 ms 重启安全下限，默认初始退避同步调整为 500 ms，避免配置过低时紧密重启。

【实读】连续 3 轮真实 SIGKILL 均满足 accepted=2、pending=0、last_task_id=2、strength=7000；单轮恢复耗时 551.396–630.889 ms。故障演练覆盖启动失败后恢复、健康超时后 generation=2 恢复、崩溃循环超限后 failed/退出码 2，重启间隔 501–502 ms。

【实读】连续 3 轮恢复延迟各 30 次，总体 p99 为 649.226 ms、最大 657.326 ms；连续 3 轮 IPC 的 status p99 为 33.813–34.137 μs，accept + resume（batch=8）p99 为 1.502616–2.719291 ms。24,000 个任务日志增长基准中，采样最大 journal 为 16,027 字节，最终 journal 为 7,195 字节，记忆文件为 37 字节。

【实读】10 分钟 soak 完成 10,013 个维护周期、接受 80,104 个任务，期间执行 17 次真实 worker SIGKILL；结束时 pending=0、last_task_id=80,104、lost_tasks=0，监督器非预期退出为 0。全量 verify 通过：56 项核心单元 + 15 项契约 + 6 项真实崩溃 + 5 项过载 + 10 项维护进程单元 + 1 项运维进程 + 5 项 supervisor 真实进程 + 3 项 worker 真实进程测试。详细报告见 `benchmarks/2026-12-03-m19-resilience.md`，原始数据见 `benchmarks/m19-*.json`。

【工程约束】恢复、IPC、日志与资源占用均属于 L5 运维面；文件端口仍不进入 L0/L1，维持单写者，不引入网络、认证、多租户、多写者或断电级持久化承诺。

## M20 阶段文档与 Git 收口（2026-12-03）

【实读】M16–M20 的 L5 维护子系统工程化闭环完成。新增 `docs/MAINTENANCE-OPERATIONS.md`，覆盖部署方式、手工运维、关键参数、状态事件、故障排查、资源日志和验收清单；新增 `benchmarks/2026-12-03-m16-m20-phase-summary.md`，记录阶段结论、里程碑提交、验收矩阵、工程约束和已知限制。

【实读】阶段验收全部通过，总纲升级 v0.23，根 README、M2 README、changelog、基准报告和原始输出完成回写。

【工程约束】阶段收口不改变文件端口边界：仍不进入 L0/L1，维持单写者和本机可信 IPC，不引入网络、认证、多租户、多写者或断电级持久化承诺。

## M21 内生驱动与持久目标账本（2026-12-03）

【实读】新增 `DriveState` 与 `GoalLedger`。驱动包含 Energy、Threat、Uncertainty、Commitment、Maintenance 五类，取值 0–10,000 基点，支持有界增减、统一衰减、总压力和稳定并列裁决。目标覆盖 Proposed、Active、Suspended、Completed、Abandoned，记录目标版本、transition id、原因码、证据和逻辑时间。

【实读】新增 `GoalStorePort`、`InMemoryGoalStore` 和 `FileGoalStore`。文件格式为 `FASTI-GOALS-V1`，支持幂等转移、torn-tail 恢复、原子快照压缩和重启后 ID 续接。`Runtime` 扩展为记忆与目标双存储泛型，目标或驱动写入失败时回滚热状态并记录因果审计故障。`GoalOrigin` 没有 User 变体，世界事件不会自动创建或激活目标。

【实读】118 项测试及全量 verify 通过，其中 7 项目标 Runtime 集成测试覆盖世界事件无目标特权、目标生命周期、文件恢复、目标/驱动失败回滚、驱动有界审计和内存目标存储显式恢复。20 万次目标生命周期 Release 基准连续 3 轮 p99 为 2.758–2.927 μs，p99.9 为 8.362–9.205 μs。详细报告见 `benchmarks/2026-12-03-m21-goals.md`，原始输出见 `benchmarks/m21-goal-bench-runs.txt` 与 `benchmarks/m21-lifecycle-verify.txt`。

【工程约束】文件目标端口仍不进入 L0/L1，只作为 L5 或独立维护进程的持久化边界；维持单写者部署，不引入网络、认证、多租户、多写者或断电级持久化承诺。M21 只完成驱动与目标账本底座，注意分配、短程规划、行动结果学习和完整闭环验收留待 M22–M24。

## M22 注意分配与评价（2026-12-03）

【实读】新增 `Appraisal` 与 `AttentionManager`。评价保留威胁、新颖性、目标相关性、不确定性、可靠性和打断成本六个分量，计算 0–10,000 基点的注意显著性；该分数只用于注意排序，不是 M23 的多账本动作价值。默认焦点容量 4、队列容量 32，支持放行、抢占、排队、降级、丢弃和搁置。

【实读】高威胁抢占必须同时满足威胁阈值、1,500 基点滞回和 50 ms 冷却；队首候选等待 1 s 后可防饥饿晋升；焦点显著性按 1,000 bp/s 衰减。`ProgressWitness` 记录新证据、状态变化、有效决策、新增承诺和明确终止；连续 3 个无见证周期后睡眠 100 ms，睡眠期间新候选搁置。Runtime 已接入世界事件评价、注意决策与进展见证审计、空闲 tick 维护、快照和统计；`MemoryHistory` 新增内容索引用于新颖性判断。

【实读】134 项测试及全量 verify 通过，其中 8 项 Runtime 注意集成测试覆盖世界事件审计且不创建目标、重复内容降新颖性、高威胁抢占、空闲与非见证流量反空循环、见证复位、手工目标候选链接和确定性回放。20 万次注意周期 Release 基准连续 3 轮 p99 为 0.184–0.185 μs，p99.9 为 0.253–0.267 μs。详细报告见 `benchmarks/2026-12-03-m22-attention.md`，原始输出见 `benchmarks/m22-attention-bench-runs.txt` 与 `benchmarks/m22-lifecycle-verify.txt`。

【工程约束】M22 的注意决策尚未门控动作选择，世界事件仍沿用既有记忆写入和 observe 动作路径；该边界在 M23 接入多账本动作估值与短程规划时收敛。当前不引入大模型、自然语言、网络、多智能体或真实机器人。

## M23 决策与短程规划（2026-12-03）

【实读】新增 `DecisionEngine`。候选从活跃目标、记忆证据、驱动和躯体状态生成，覆盖目标推进、威胁缓解、取证、维护、询问、等待、睡眠和放弃。安全门先于账本校验；目标、信息、能力、维护、关系、一致性、风险成本和经济成本八账本分别记录，不以单一全局分数裁决不可通约冲突。

【实读】短程规划采用默认深度 3、节点 64 的受限 DFS，保留每个前缀计划；Pareto frontier 加词典序仲裁处理冲突，并以步数、首行动 ID、计划 ID 稳定 tie-break。SplitMix64 种子探索默认 5%，只在安全合格的可执行 frontier 内选择替代计划。高模糊且高后果候选必须转询问；询问携带问题码、证据位图、等待策略和超时。承诺切换计入资源成本，复核期前拦截，并审计旧目标、新目标、退出成本和复核点。

【实读】Runtime 已接入决策上下文、世界事件行动选择、计划/逐步/拒绝/冲突/截断/探索/询问/承诺切换审计、快照和统计；Wait/Sleep/Drop 不再伪造有效决策见证。154 项测试及全量 verify 通过，其中 10 项决策 Runtime 集成测试覆盖安全拒绝不达总线、目标计划、截断、询问、回放、空决策、放弃和承诺切换。20 万次决策周期 Release 基准连续 3 轮 p99 为 11.630–12.632 μs，p99.9 为 18.157–19.756 μs。详细报告见 `benchmarks/2026-12-03-m23-decision.md`，原始输出见 `benchmarks/m23-decision-bench-runs.txt` 与 `benchmarks/m23-lifecycle-verify.txt`。

【工程约束】M23 只执行计划首步，后续步骤按新状态重新规划；询问使用稳定问题码而非自然语言。行动结果反馈、信用分配和在线学习留待 M24。当前不引入大模型、自然语言、网络、多智能体、真实机器人或多写者。

## M24 确定性四区沙箱与有界情境学习（2026-12-03）

【实读】新增 `DeterministicSandbox`：维护 Resource、Threat、Uncertainty、Maintenance 四个水位区，取值 0..=10,000 bp，只做确定性整数运算，无 I/O、无随机数、无浮点。可执行动作覆盖 Observe、AdvanceGoal、MitigateThreat、Maintain；每类动作产生奖励基点、目标进度增量、各区水位增量、能量成本与 FNV-1a 证据令牌。重复或回退的动作编号返回 `DuplicateAction`，Wait/Sleep/RequestConfirmation/AbandonGoal 返回 `UnsupportedAction`，缺目标信息的推进动作返回 `InvalidGoal`，状态不前进。

【实读】新增 `LearningLedger`：情境 key 由动作（4bit）、目标类型（3bit，缺失占 7）与四区水位各 2bit 打包；条目维护期望奖励、快速/慢速误差 EMA、尝试次数和创建/更新时间。置信度由尝试次数有界增长到 10,000 bp；指导解析逐级回退到精确情境、同动作同目标、同动作全局，回退层按尝试次数最多 → 最近更新 → key 最小确定性选取单条，不做跨情境统计聚合；各动作槽位独立解析，不跨动作混桶。条目容量默认 256、近期更新窗口默认 64；容量满时按尝试次数最少 → 更新时间最旧 → key 最小确定性淘汰。快照携带 `next_outcome_id`/`last_outcome_id`/`updates_count` 与条目，恢复时校验编号水位、条目升序和 key 位段一致。

【实读】`Runtime` 扩展为 `Runtime<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort>` 第三存储泛型；`LearningStorePort` 提供 `load_learning`、`append_learning_update`、`replace_learning_snapshot`，配套 `InMemoryLearningStore` 与 `FileLearningStore`。文件格式头为 `FASTI-LEARNING-V1`，追加 `U` 更新行、镜像 `E` 条目行；重复 `outcome_id`（<= last）幂等返回 `Ok(false)`；追加按行同步，快照替换走临时文件 + `sync_all` + 原子 rename；追加日志达到 1,024 行后 best-effort 压缩为条目镜像；压缩失败保留高水位计数，下次追加再试，且当前无 compaction failure 计数，持续失败时 `U` 行可能无界增长，需运维监控。条目容量与近期更新窗口有界。`Runtime::restore_learning` 从存储恢复账本，失败只记 `learning_store_failures` 与因果审计故障，不覆盖热状态。`sandbox_mut()` 是低层逃生口；直接改动沙箱后，`drives()` 与决策上下文会按最新四区水位镜像，但审计、学习候选与目标账本仍须通过正规 Runtime 动作/注入路径更新。

【实读】反馈编号取自学习账本 `next_outcome_id`（跨会话持久、单调递增）；沙箱 `outcome_id` 仅作本地审计引用，重启后从 1 开始。动作离开总线后在沙箱执行前再过一次同一 `ActionGate`（二次安全门），保留可逆性位。驱动以沙箱四区为权威源镜像：Threat/Uncertainty/Maintenance 取绝对水位，Energy = 10,000 − Resource，Threat 取沙箱水位与世界威胁的较大者，Commitment 保留；驱动按绝对水位镜像，不做 delta 累加。目标推进达到 target 时，在同一副本账本内先 `record_progress` 再显式 `complete`，完成与进度同副本提交，不只截断进度。

【实读】提交顺序为：学习预览 → 追加幂等候选更新 → 驱动四区与目标进度/完成在副本账本内批量落盘 → 学习账本 apply → 全部成功后才回写真实沙箱并计数。学习追加或目标提交失败时，真实沙箱与热目标/驱动账本均不提交，热学习编号不推进；`learning.apply` 位于目标提交之后，若其失败则目标可能已提交（preview 已校验，正常路径不应触发），真实沙箱仍不回写。学习存储可能已保留幂等候选更新，重试时逐项校验后吸收，同反馈可安全重试且不会触发 `DuplicateAction`；结果失败（如资源不足）仍计一次尝试。`RuntimeStats` 新增 `sandbox_actions`、`sandbox_action_failures`、`learning_updates`、`learning_duplicates`、`learning_store_failures`；`RuntimeSnapshot` 新增 `sandbox_zones`、`learning_entries`、`learning_updates`、`learning_progress_bp`。审计事件覆盖 `KIND_SANDBOX_EVENT`、`KIND_ACTION_OUTCOME`、`KIND_LEARNING_UPDATED`、`KIND_DRIVE_CHANGED` 与 `KIND_AUDIT_FAULT`。

【实读】222 项测试及全量 `verify.sh` 通过；20,000 次沙箱+学习 Release 基准连续 3 轮均执行 20,000 次真实动作与学习更新，p50 为 0.429–0.434 μs、p95 为 0.529–0.629 μs、p99 为 0.656–0.740 μs、吞吐为 1.91–1.99 M 次/秒。详细报告与原始输出见 `benchmarks/2026-12-03-m24-sandbox-learning.md` 和 `benchmarks/2026-12-03-m24-sandbox-bench-runs.txt`。

【工程约束】沙箱是纯内存确定性假实现，不接大模型、自然语言、网络、真实机器人、多智能体或多写者；文件学习端口仍只作为 L5/独立维护进程的持久化边界，不进入 L0/L1 热路径，不宣称父目录 fsync 或断电级持久化。M24 当时 Sandbox Resource 没有自动恢复或 Rest 动作，长时间运行需要外部 `inject_sandbox_event(Resource, ...)` 回补；该缺口已由后文 M33 的 Sleep 内部控制窗口收口，但沙箱热状态仍不持久化。

## M25 自主闭环验收与阶段收口（2026-12-03）

【实读】新增独立 `fasti-autonomy` 验收工位，使用记忆/目标/学习三文件存储与确定性沙箱。M25 当时驱动只通过 Runtime 公开 API 工作：每 5 秒资源回补、7 秒新证据、19 秒威胁、31 秒维护事件，1 秒周期决策，45 秒目标冷却；每 300 秒从文件恢复目标、学习水位与逻辑时钟。M33 已移除其中周期性资源回补，其余环境事件节奏作为历史方案保留。定时器只注入环境事件，不直接生成目标；目标来源仅 `InternalDrive`、`WorldEvent`、`Maintenance`。

【实读】M25 暴露并修复三个跨模块问题：紧凑目标快照后继续追加 `T` 过渡行会导致重开 `Corrupted`；同一 tick 先周期决策再处理世界事件，可能让已完成目标收到第二个动作并触发 `InvalidGoal`；首次 30 分钟 soak 在 60 秒后因躯体能量耗尽导致行动停滞，随后新增慢路径 `Runtime::restore_energy` 并由环境脚本每 5 秒恢复躯体能量。另修复验收 trace hash 只覆盖最后一个事件的问题，改为全审计事件链式哈希。修复与回归测试已纳入 `fasti-core` 和 `fasti-autonomy`。

【实读】229 项测试及全量 `verify.sh` 通过。M25 1000 tick 短 soak 完成 142 次重启、40 个目标全部完成、86 次沙箱行动与学习更新，0 目标丢失、0 重复完成、0 审计/存储/行动失败。30 分钟真实 soak 完成 18,000 tick、5 次重启、1,077 次沙箱行动与学习更新、40 个目标全部完成、0 丢失、0 重复完成、0 故障，`passed=true`；峰值审计 7,435、目标 40、记忆 1,428、学习 63、RSS 2,404 KB、状态文件 139,562 B。确定性重放得到相同 trace hash；记忆故障注入被审计且闭环继续；固定情境晚期预测误差低于早期。L2 cognitive tick p99 为 1,821 ns，L3 regulation tick p99 为 1,893,082 ns。详细结果见 `benchmarks/2026-12-03-m25-autonomy.md` 与 `benchmarks/m25-soak-30m.json`；M21–M25 阶段总结见 `benchmarks/2026-12-03-m21-m25-phase-summary.md`。

【工程约束】沙箱四区仍是纯内存状态，重启后从固定初始水位开始；M25 验证目标、学习水位与逻辑时间恢复，不宣称沙箱断电级持久化。文件存储维持单写者，不进入 L0/L1，不接大模型、自然语言、网络、真实机器人、多智能体、多写者或多租户。

## M25.6 角色注册表基线（2026-12-03）

【实读】M25 收口后建立 `docs/component-registry.md`，按正本角色登记承载位置、状态、证据 `file:line`、测试口径和未实现边界。基线计数为 ❌2（WorldBoundary、NeuralPlane）、🟡5（SomaticState、BrainRoles、EndocrinePlane、MemoryHistory、Motivation）、✅2（Maintenance、AuditObserver）。注册表是角色/契约/能力覆盖表，不是脑区一一解剖映射表。

## M26 端口契约与第一版 CI（工单拆分）

【实读】M26 工单见 [`docs/M26-WORK-ORDERS.md`](docs/M26-WORK-ORDERS.md)：先补齐 World/Somatic/Neural/Endocrine/Motivation/Action/SelfSocial/Audit 端口契约、写者隔离和静态依赖测试；第一版 CI 只跑 Linux `cargo fmt --check` 与 `cargo test --workspace`，基准、soak 和真实进程演练后置夜间/可选 job。M26 不实现世界边界实体、神经隔离实体，也不接真实模型或网络适配器。

## M27 WorldBoundary 实体层（2026-12-03）

【实读】M27 工单见 [`docs/M27-WORK-ORDERS.md`](docs/M27-WORK-ORDERS.md)。新增 `crates/fasti-core/src/world_boundary.rs`，把 M26 的 WorldPort 占位接成进程内确定性实体：有界外部输入队列、动作输出队列、环境/他者/观察者信封、协议版本、关联 ID、非法载荷拒绝和输出淘汰计数。Runtime 新增 `inject_world_envelope`，旧数值 API 保留为环境事件兼容入口；动作必须经过 ActionGate 首次授权和沙箱前二次门控，二次门控拒绝或无法识别的动作不进入输出队列。

【实读】新增 `tests/world_boundary_tests.rs`，覆盖他者/观察者信封、非法输入不进总线/审计、旧数值 `try_*` API 边界错误不 panic、授权动作经输出边界、畸形动作拒绝和源码静态依赖禁区；M24 门控测试补充断言二次门控拒绝时输出队列为空。全量 `cargo fmt --all -- --check` 与 `cargo test --workspace` 通过：253 项测试、0 失败、0 跳过；Rust 1.75 兼容问题和监督器 clean-exit stdout 竞态修复后，代码收口远端 GitHub Actions run `47101495190` 通过。

【工程约束】当前 WorldBoundary 不是网络服务、硬件驱动、自然语言入口、多写者队列或认证边界；Other/Observer 只是外部角色信封，不代表他者心智、关系历史或自我模型已经落地。M27 收口时 NeuralPort 与 SelfSocialPort 仍为 🔌 占位；其中 NeuralPort 已在 M29 接入确定性 NeuralPlane，SelfSocialPort 仍保留占位。

## M28 MotivationPort 依据审计与目标提议下沉（2026-12-03）

【实读】M28 工单见 [`docs/M28-WORK-ORDERS.md`](docs/M28-WORK-ORDERS.md)。`GoalOrigin` 新增保留编码 `IdleExploration=4`；`motivation.rs` 新增动机触发类型、四区水位依据快照、确定性 `MotivationPlanner`、行动反馈修订和压力释放。`GoalLedger::propose` 显式拒绝 `InternalDrive + evidence=0`，MotivationPort 补齐 `release_pressure`、`plan_goal` 和 `revise_goal_from_outcome`。

【实读】Runtime 新增 `propose_motivation_goal` 组合根；autonomy harness 改为提交 `MotivationGoalRequest`，不再本地拼装 `GoalDraft`，空闲轮转不再标记为内部驱动。真实 `AdvanceGoal` 因资源不足失败且没有未终止 Resource 目标时，Runtime 在同一个 GoalLedger 副本和 `replace_goal_snapshot` 事务内提出并激活 `ActionOutcome` 来源的 Resource 后续目标，父目标和沙箱 outcome evidence 均可回链。

【实读】新增 `tests/m28_motivation_tests.rs` 5 项集成测试，覆盖内部驱动依据、IdleExploration、ActionOutcome 后续目标去重、容量错误审计和文件存储 code=4 恢复；动机单元/端口测试扩展到 11 项，autonomy 报告新增 IdleExploration/InternalDrive 来源统计。M28 历史收口时 Rust 1.75 与当前稳定工具链均通过 fmt 和 workspace 全量测试，远端 Ubuntu/Rust 1.75 代码收口 run `47114113861` 通过；工具链策略迁移后，Rust 1.100.1 已复验同样 267 项、0 失败、0 跳过。

【工程约束】M28 的依据仍只是确定性四区水位和真实沙箱反馈，不包含记忆叙事、关系事件、持久价值账本、长期承诺权衡、自我模型或自然语言意图；`IdleExploration` 是验收 harness 的非内生空闲来源，不宣称好奇心或人格偏好已经形成。

## M29 NeuralPlane 订阅隔离、反射弧与四类调质（2026-12-03）

【实读】M29 工单见 [`docs/M29-WORK-ORDERS.md`](docs/M29-WORK-ORDERS.md)。新增 `crates/fasti-core/src/neural.rs`，以确定性有界邮箱替代不可重放的闭包回调：最多 64 个订阅者，每个订阅者邮箱容量 64，按事件 kind 投递；handler 显式故障或邮箱满生成 `NeuralFault`，Runtime 转写为 `KIND_NEURAL_HANDLER_FAULT`，其他健康订阅者继续收信。

【实读】NeuralPlane 维护多巴胺、5-羟色胺、去甲肾上腺素、乙酰胆碱四类 `[0,10000] bp` 工程参数，以及交感、副交感和唤醒状态；默认基线均为 5000，反射后分别切换到冻结值，并按固定步长回基线。威胁达到 5000 bp 记录显著性，达到 8000 bp 触发固定 `MitigateThreat` 反射裁决。Runtime 高威胁路径记录 salience、四类 mode broadcast、autonomic changed、somatic changed 和 neural reflex 后直接入动作总线，本次不调用 `DecisionEngine`；动作仍经过首次 ActionGate、沙箱前二次门控、沙箱学习提交和 WorldBoundary 输出。

【实读】新增 `tests/m29_neural_tests.rs` 6 项集成测试，覆盖反射短路、沙箱门控和 Threat 水位下降、低威胁继续走高层决策、handler/邮箱故障隔离、双 Runtime 确定性重放和静态依赖禁区；`neural.rs` 内另有 7 项单元测试。契约测试更新为 SelfSocialPort 是唯一行级 🔌 占位，NeuralPort 在当前确定性 L1 契约内标 Implemented。全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace -- --nocapture` 和 `cargo build --workspace --all-targets` 通过：280 项测试、0 失败、0 跳过。

【工程约束】M29 不做神经元/离子通道生物物理仿真，不把调质解释成快乐、恐惧或爱等心理标签；调质尚未接入注意、决策、学习或记忆巩固权重。NeuralPlane 不持有长期记忆、关系历史、价值账本、自我模型或人格，也不接网络、线程、异步 worker、真实硬件或磁盘存储，因此组件注册表将其记为 🟡 部分承载而非 ✅ 完整实物。

## M30 躯体状态消费者接线与 Thermal 裁剪（2026-12-03）

【实读】M30 工单见 [`docs/M30-WORK-ORDERS.md`](docs/M30-WORK-ORDERS.md)。`SomaticSnapshot` 删除无真实来源的 thermal 活动值，只保留 energy、integrity、fatigue、sleep_pressure 和 M29 反射快照；新增 `SomaticRegulationSnapshot` 输出疲劳、睡眠压力、完整性的 `[0,10000] bp` 纯值。`SomaticField::Thermal` 保留为未来接口位，但写入返回 `UnsupportedField`，经 SomaticPort 映射为 `PortError::Unavailable`。

【实读】Runtime 把沙箱执行错误和 `success=false` 结果回写为固定完整性损伤，把成功 Maintain 回写为完整性修复；成功动作按基础负载加能耗增量累积疲劳；空 ProgressWitness 增加 10.0 睡眠压力，高维护债 tick 增加 5.0 睡眠压力。Attention 接收 bp 纯值后，对显著性施加最高 2500 bp 的疲劳折减，并在睡眠压力达到 8000 bp 时打开睡眠窗、搁置新候选；Decision 在疲劳 ≥7000 bp 或睡眠压力 ≥8000 bp 时拒绝高层 AdvanceGoal，在完整性 ≤8000 bp 且风险 ≥0.2 时拒绝高风险候选，同时提高 Maintain 的维护账本权重。

【实读】新增 `tests/m30_somatic_tests.rs` 5 项集成测试，覆盖动作疲劳、失败损伤、Maintain 修复、无进展睡眠恢复、维护债睡眠窗、睡眠窗下高威胁反射仍入总线、Thermal 不可用和双 Runtime 重放；somatic/attention/decision 单元测试同步扩展。全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace -- --nocapture` 和 `cargo build --workspace --all-targets` 通过：292 项测试、0 失败、0 跳过。

【工程约束】M30 的疲劳、睡眠压力和完整性只是确定性工程阈值，不模拟疼痛、困意、情绪感受、主观身体体验或生物物理代谢；低完整性/高疲劳门控只约束高层决策，不阻断 M29 高威胁保护反射，也不替代 ActionGate 最终安全门。没有真实传感器或可验证 CPU/设备热代理前，不得恢复伪 thermal 数值。

## M31 内分泌慢变量反馈闭环（2026-12-03）

【实读】M31 工单见 [`docs/M31-WORK-ORDERS.md`](docs/M31-WORK-ORDERS.md)。`EndocrineState` 在 HPA、HPT、Social 三通道活动值之外增加慢性基线、触发/推进报告和 `[0,10000] bp` 映射；活动值按独立时间常数衰减，慢性基线只小幅吸收触发、有界饱和并缓慢回稳态，单次事件不能永久改写基线。外部 EndocrinePort 只提供快照、合法非负触发和逻辑时间推进，HPT 内部调节与睡眠回稳不对外部暴露。

【实读】Runtime 将 HPA 接到威胁注意偏置、高层风险阈值和威胁记忆初始强度；HPT 接到通用唤醒、学习 EMA、动作疲劳速率和睡眠恢复速率；Social 只接受 WorldBoundary 校验后的 Other 信封，在没有关系历史和他者模型时只收紧风险阈值。高威胁反射仍在高层 Attention/Decision 之前返回，但反射前内分泌参数会先更新，因此 HPT 可影响当次反射疲劳；Maintain 维护动作豁免内分泌高层风险阻断，ActionGate、WorldBoundary、SomaticProtection 和沙箱二次门保持不变。

【实读】新增 `tests/m31_endocrine_tests.rs` 7 项集成测试，覆盖 Other 信封守卫、HPA 注意/记忆、advance 审计、HPT 疲劳/学习、反射旁路、睡眠恢复和双 Runtime 重放；端口契约测试显式校验触发报告前后值和 InvalidInput 映射。全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1` 和 `cargo build --workspace --all-targets` 通过：308 项测试、0 失败、0 跳过。

【工程约束】M31 不模拟真实激素分子、腺体或生物传感，不输出心理标签、人格结论或关系评价；Social 不是关系亲近度，也没有关系历史。Learning/Memory 的磁盘 DTO 和 journal 格式保持不变，HPG 与完整昼夜轴仍未实现。

## M32 目标—动作—学习语义对齐（2026-12-04）

【实读】M32 工单见 [`docs/M32-WORK-ORDERS.md`](docs/M32-WORK-ORDERS.md)。本里程碑保留 5 类 GoalKind 和 8 个 ActionKind 编码，不新增动作编号、不改 `ACTION_SLOTS=8`、LearningKey 位宽、journal DTO 或旧事件格式。Decision 集中维护动作—目标兼容表：Resource/Capability 接 `AdvanceGoal`，Safety 接 `MitigateThreat`，Maintenance 接 `Maintain`，Exploration 优先接 `Observe`，低不确定度空闲时才允许 `AdvanceGoal` 探索练习。

【实读】Sandbox 在执行前用同一张语义表校验，非法配对返回 `InvalidGoal`，不改变 zone、outcome id 或 last action，也不写学习反馈。Safety/Maintenance 在 zone 清零时按实际下降 + 2000 bp 收口 credit 形成 5000 bp 目标进度；Exploration 的 Observe 单次最多降低 2500 bp，清零时形成 4500 bp，剩余 500 bp 由低不确定度 Advance 练习承接。Capability 复用 AdvanceGoal，但学习调整主账本切到 Capability。

【实读】Runtime 对所有 goal-linked 世界动作统一校验目标存在且 Active，并在入口拒绝非世界动作编码；M29 高威胁反射发现 Active Safety 目标时会携带该目标 ID，无 Safety 目标时保持 `goal_id=0` 旧载荷。HPA/Social 偏高时，只有绑定当前 Active Safety 目标的 `MitigateThreat` 可窄豁免高层 EndocrineProtection；无目标 Mitigate 和其他动作仍受 M31 门控，ActionGate、沙箱二次门、WorldBoundary 和 SomaticProtection 不放松。

【实读】新增 `tests/m32_semantic_alignment_tests.rs` 4 项集成测试，覆盖五类目标端到端闭环、反射 Safety 绑定和双 Runtime 重放；Decision/Sandbox/Learning 另有 7 项新增单元测试锁定语义表、非法配对、收口进度和独立学习 bucket。全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1` 和 `cargo build --workspace --all-targets` 通过：319 项测试、0 失败、0 跳过。代码提交 `59111cfb7c259574342269f10557eb7091f0361c`，远端 CI run `47160902267` success。

【工程约束】M32 的 Exploration 不是主观好奇心，Capability 不是技能树、能力迁移、训练课程或人格成长；二者都只是有界工程目标和学习分桶。Wait/Sleep/RequestConfirmation/AbandonGoal 仍不是沙箱世界动作，不产生世界学习样本。

## M33 资源恢复与自持边界（2026-12-04）

【实读】M33 工单见 [`docs/M33-WORK-ORDERS.md`](docs/M33-WORK-ORDERS.md)。本里程碑保留 8 个 ActionKind 编码、`ACTION_SLOTS=8`、LearningKey 位宽、journal DTO 和磁盘格式，不新增吃饭、充电、消化或电源管理动作，只把既有 Sleep 控制动作接成内部恢复窗口。每次 Sleep 最多恢复 25 个百分点躯体能量，并向 Sandbox Resource 区有界恢复 1500 bp；两类恢复均饱和、写审计，Wait 不冒充睡眠恢复。

【实读】Decision 在能量低于 30% 或既有疲劳/睡眠压力阻断目标时，让 Sleep 获得 1500 bp 维护价值，并以 `SomaticProtection` 拒绝高层世界动作候选；正常能量下 Sleep 仍为零价值，不抢占有效工作。M29 反射不经过该高层 Decision，ActionGate、沙箱二次门、WorldBoundary 和既有反射安全门保持独立有效。

【实读】Runtime 将 Attention Sleep 和 Decision Sleep 统一到同一条内部恢复路径：Sleep 不经过 WorldBoundary、不创建 `SandboxOutcome`、不推进 action id、不写 LearningLedger。内部 Resource 恢复与外部注入复用 GoalLedger 镜像和原子快照提交纪律，但审计 marker 区分内部恢复与外部事件；GoalStore 失败时候选沙箱回滚、fault 可审计，躯体 energy 恢复可独立落地，后续 Sleep 可重试。无沙箱 Runtime 只做躯体调节，不伪造沙箱事件。

【实读】`fasti-autonomy` 默认 600 tick soak 已删除每 5 秒一次的 Resource 注入和 `restore_energy(40.0)`，保留威胁、证据、维护债等环境输入；测试断言内部 `attention_sleeps > 0`，长稳闭环不再依赖周期燃料兜底。新增 `tests/m33_resource_recovery_tests.rs` 5 项集成测试，并新增 3 个单元测试覆盖能量饱和、沙箱无 outcome 恢复和低能量 Sleep 仲裁。全量 `cargo fmt --all -- --check`、`cargo check --workspace`、`cargo test --workspace --no-fail-fast -- --test-threads=1` 和 `cargo build --workspace --all-targets` 通过：327 项测试、0 失败、0 跳过。代码提交 `45426971c7e71fdd90b6d370479e1e23b1728338`，远端 CI run `47167043385` success。

【工程约束】外部 `restore_energy` 和 Resource 注入 API 仍保留给真实环境适配器/运维慢路径；移除的只是默认验收脚本中的周期性燃料兜底。Sandbox/Somatic 仍是纯内存热状态，重启固定重建，M33 不承诺断电级资源/能量恢复。Sleep 恢复是工程账本调节，不代表主观困意、真实睡眠体验、食物消化、生物代谢或电池电源管理。

## M34 记忆分层与证据引用（2026-12-04）

【实读】M34 工单见 [`docs/M34-WORK-ORDERS.md`](docs/M34-WORK-ORDERS.md)。`MemoryKind` 冻结 Episodic=0、Semantic=1、Procedural=2、Relational=3；`MemoryRecord` 在 id、time_ns、kind、content、strength_bp 之外增加 evidence_id、parent_event_id、relation_key。热记忆主表和持久端口维护 kind/time、content、evidence、parent、relation 索引，召回保留 limit，不做全表扫描。

【实读】Runtime 仍是唯一记忆写入口：有效世界输入写 Episodic；同一 content 重复出现时追加 Semantic；WorldBoundary 校验为 Other 且关系键非零时追加 Relational；学习成功且非 duplicate 时追加 Procedural 引用，content 使用 packed learning key，evidence_id 使用 outcome_id，parent_event_id 使用世界动作事件 ID。旧“所有 action outcome 都写一条动作结果记忆”的路径已替换为条件 Procedural 写入。

【实读】文件记忆 DTO 升级为 `FASTI-MEMORY-V3` 八字段：`id,time_ns,kind,content,strength_bp,evidence_id,parent_event_id,relation_key`；旧 V2/V1 五字段行允许以零证据 legacy Episodic 迁移。新生产记录必须有非零证据和父事件，Relational 必须有非零关系键；非法 V3 记录在解析层映射为 `PortError::Corrupted`。新增 6 项 `tests/m34_memory_tests.rs` 集成测试，覆盖重复内容双写、Other 关系守卫、学习 Procedural 引用与 duplicate 不重复、文件重启恢复、legacy 迁移/非法证据拒绝和确定性重放。全量验证通过：335 项测试、0 失败、0 跳过；代码提交 `ae7e7749993bdf23e224a3ac69d1fcdf3594c8c5`，远端 CI run `47175947649` success。

【工程约束】content 仍是 `u64` 工程 token/packed key，不引入字符串正文、自然语言事实或大对象。Semantic 只是重复 token 索引，不表示词义理解、真相判断或抽象概念；Procedural 只引用 LearningLedger outcome，EMA、奖励、置信度和回退层级仍以学习账本为权威；Relational 只保存边界校验后的互动键与证据，不形成信任、亲近、他者信念、意图猜测或全局人格标签。M34 不接 LLM、向量数据库、embedding、全文检索、自我模型或他者模型；遗忘策略、读后写版本链、语义冲突仲裁和完整离线巩固留后续阶段。

## M35 最小自我模型（2026-12-04）

【实读】M35 工单见 [`docs/M35-WORK-ORDERS.md`](docs/M35-WORK-ORDERS.md)。新增 `self_model.rs`：`SelfModel` 为 Runtime 内部写持有结构，外部只能拿到只读 `SelfModelSnapshot` 克隆；快照保存 Active/Suspended goal ID、当前动作引用、LearningLedger 能力情境引用、Episodic/Procedural 经验引用、连续性/修订版本、最后原因码、证据 ID 和父事件。

【实读】Runtime 在决策动作、沙箱结果、目标过渡和进度见证四条既有事实路径后刷新自我引用；有效活修订写入 `KIND_SELF_MODEL_UPDATED=42`，查询写入 `KIND_SELF_MODEL_QUERIED=43`，非法零证据或零父事件修订进入 `KIND_AUDIT_FAULT` 并累加 `self_model_faults`。重启后不新增自我磁盘 DTO，而是从 GoalLedger、LearningSnapshot 和 MemoryRecord 高水位重建；当前动作置空，内存修订日志不跨进程保留。

【实读】新增 2 项单元测试和 8 项 `tests/m35_self_model_tests.rs` 集成测试，覆盖活修订版本/因果、非法修订拒绝、目标引用刷新、能力引用不另造冲突账、动作 outcome 补齐、文件重启重建、查询不改事实账本、叶子模块静态写者隔离、双 Runtime 确定性重放和空账本不补造记忆。全量验证通过：345 项测试（180 fasti-core unit + 140 fasti-core integration + 6 autonomy + 19 maintenance）、0 失败、0 跳过；代码提交 `c9401773e859a653871db236c2f7f4cb636af900`，测试提交 `9b110b5fb4be3559b8c29929a25a02e8c29a9f0a`，远端 CI run `47191345205` success。

【工程约束】能力引用不复制学习 EMA/奖励账本，经验引用不复制记忆正文或强度；自我快照不进入 Decision 价值账本，不增加 self/relationship benefit 权重。M35 不接 LLM、向量库、embedding、自然语言自传、姓名生成或自我叙事；不输出意识、主观体验、自由意志、人格、情绪、性格、自尊或身份核心结论。他者信念、意图猜测、信任、亲近、关系权重和声誉模型留 M36。

## M36 他者模型与关系历史（2026-12-04）

【实读】M36 工单见 [`docs/M36-WORK-ORDERS.md`](docs/M36-WORK-ORDERS.md)。新增 `other_model.rs`：`OtherModel` 为 Runtime 内部写持有结构，外部只能拿到只读 `OtherModelSnapshot` 克隆；快照保存身份引用、行为证据引用、Observation 假设、支持/反例计数、置信度、关系权重和最近证据引用。身份键沿用 M34 公式 `(observer_id as u64) << 16 | role.code() as u64`，只接受 `WorldObserverRole::Other`；Observer/Environment 不建账。

【实读】Runtime 在有效 Other 世界事件后归并行为证据并刷新关系引用；`DecisionContext` 携带有界 `OtherRelationshipRef`，关系权重只进入 `Observe` / `RequestConfirmation` 澄清或信息类候选。反例入口记录 `counter_count` 和 `counter_evidence_id`，保留原始支持证据；长期未互动按固定步长衰减并可置 `Stale`，已 `Countered` 的假设不被覆盖成 `Stale`（**M44.2 起衰减口径已更新**：由「每次 `advance` 调用减一步」改为按完整陈旧周期计次，周期 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`（60 s，拍板值），步长 `OTHER_DECAY_STEP_BP = 500` 与陈旧阈值 `OTHER_STALE_AFTER_NS = 100_000` 不变；同一段时长不重复扣减（per-identity `decay_periods_applied` 幂等），不足一个完整周期只置 `Stale`、不动数值，新证据清零已应用周期计数，溢出饱和；衰减不跨会话，重启按持久证据重算并把已应用周期计数归零。详见 [`docs/M44-WORK-ORDERS.md`](docs/M44-WORK-ORDERS.md) §10.1 与 [`docs/M44-CLOSURE-2026-12-05.md`](docs/M44-CLOSURE-2026-12-05.md)）。重启后不读取他者磁盘文件，而是从 Relational 记忆重建身份、证据引用和 Observation 假设；零证据、零父事件、零关系键或非法 role 计 fault。

【实读】新增 6 项 `other_model.rs` 单元测试和 10 项 `tests/m36_other_model_tests.rs` 集成测试，覆盖同键归并、反例保留、非法输入拒绝、Stale/衰减、文件重启重建、只读查询不改事实账本、双 Runtime 重放、叶子模块静态写者隔离、Observer/Environment 排除和标签词静态检查。全量验证通过：362 项测试（187 fasti-core unit + 160 fasti-core integration + 6 autonomy + 9 maintenance）、0 失败、0 跳过；M36.2 提交 `b92aaaa982eec2386b6e3f9a817a99c362f503fc`，CI run `47211569168` success；M36.3 提交 `37a5fbea1a69c4af017a462832374f3a8555840e`，CI run `47221891028` success。

【工程约束】M36 是确定性派生视图，不接 LLM、向量库、embedding、自然语言话语解析、姓名生成、关系传记或全文检索；Belief/Desire/Intention/Emotion 只保留枚举槽位，不从单条行为证据推断内心事实；不新增他者磁盘 DTO/文件家族，反例修订不跨进程持久化。关系权重不是信任、亲近、好感、声誉分或人格评价，也不放宽威胁处置、ActionGate、WorldBoundary、沙箱二次门或 M30 躯体保护；社会镜映、评价来源分级、冲突仲裁和自我校准留 M37。

## M37 社会镜映与自我校准（2026-12-04）

【实读】M37 工单见 [`docs/M37-WORK-ORDERS.md`](docs/M37-WORK-ORDERS.md)。新增 `social_mirror.rs`：`SocialMirrorModel` 是 Runtime 内部进程内修订层，外部只能拿只读 `SocialMirrorSnapshot` / `SelfMirrorRef` 或走审计查询。候选必须核验 Other 身份和证据链，按 DirectObserved、RelationalHistory、ContextOnly、Unverified 分级，并结合权重、置信度和 bias mask 得到 Accepted、PartialAccepted、Held、Rejected、Countered 或 Superseded。

【实读】Runtime 提供 record/query/rollback/rebuild 受控入口；同 key 对立方向保留双方来源、方向、证据和基础处置，Active conflict 的新普通候选 Held。回滚生成新 proposition/revision 并标 Rollback，不原地篡改历史，也不改 Goal、Learning、Memory、SelfModel、OtherModel、Somatic 或 Endocrine。重启后 proposition/recent 清空，continuity 取 Self/Other 事实高水位；外部 `SelfSocialPort` 仍为占位。

【实读】`social_mirror.rs` 内有 5 项单元测试，`tests/m37_social_mirror_tests.rs` 有 13 项集成测试，覆盖来源分级、非法输入 fault、countered 与 malformed 区分、偏差 mask、容量、冲突、回滚、文件重启、双 Runtime 重放、只读隔离和决策账本边界；契约测试增加叶子写者隔离与心理标签词静态扫描。全量验证通过：381 项测试（192 fasti-core unit + 174 fasti-core integration + 6 autonomy + 9 maintenance）、0 失败、0 跳过，check/build 无 warning；M37.2 提交 `dec7efa68deb9cc248662b0dbafd57658d8ed798`，CI run `47240500153` success；M37.3 提交 `fefcf07dc6d6b8b5f08313ff0daed546578ef617`，CI run `47242042123` success。

【工程约束】M37 不新增磁盘 DTO/文件家族、网络、线程、异步 worker、外部账号或自然语言解析；Projection/Stereotype 只是槽位，不能由单条行为自动触发。DecisionContext 只携带 Accepted/PartialAccepted 活跃候选的只读引用，DecisionEngine 不调整收益、不放宽 ActionGate/WorldBoundary/沙箱二次门/躯体保护，也不输出读心、人格、情绪、信任、亲近、声誉、自尊、身份核心或自我意识结论。

## M38 工程硬化与 Release Gate（2026-12-04）

【实读】M38 工单见 [`docs/M38-WORK-ORDERS.md`](docs/M38-WORK-ORDERS.md)。M38.2 为 AutonomyReport 增加 `last_progress_tick`、`max_progress_gap_ticks`、`progress_windows`、`stalled_windows`、`liveness_window_ticks`、`max_allowed_progress_gap_ticks` 以及 self/other/social 三类模型 fault；硬断言是最大无进展 gap 不超过阈值，而不是 stalled window 必须为 0。M38.3 修正多速率调度 backlog：同一 tick 已到期但未服务的 lane 保留在 pending 中，后续 `pop_due()` 仍可按优先级取出。

【实读】M38.4 新增 2 项 M35–M37 多会话集成测试，锁定社会镜映只读、重启从持久事实重建候选和双 Runtime 确定性。M38.5 建立 `scripts/ci-smoke.sh` 与 `scripts/verify.sh` 分层门禁；M38.6 建立 `scripts/soak.sh`，一次执行 1800 秒 realtime soak 和 18000 tick 无睡眠 deterministic replay，并归档 manifest、JSON/stderr、三份状态文件和 SHA-256。全量 release 验证为 403 项测试通过；Release Gate run `47274448405` success，artifact `15814169545` 保留 30 天。

【实读】M38.6 本地与 GitHub 两组语义运行共同 trace hash 为 `2679075127728463834`，18,000 tick、5 次重启、866 次 sandbox action/learning update、40 个目标完成、lost/duplicate/三类模型 fault 均为 0，最大无进展 gap 为 69/500。GitHub realtime 记录 7 次 tick overrun、最大 tick 242,381us；该值作为平台调度抖动保留，不掩盖、不重跑清零，也不影响确定性语义状态。

【工程约束】M38 不新增脑角色、磁盘 DTO/文件家族、网络服务、线程、异步 worker、外部社交适配器或 LLM 接入；SocialMirror 仍是进程内修订层，Runtime 仍是唯一事实写者。活性、fault、RSS、stalled window、tick overrun、trace hash、manifest 和 artifact 哈希只证明工程可观测、可重放和可审计，不输出人格、情绪、读心、信任排名、自尊、身份核心、关系历史定论、自我意识宣称或真实生物机制，也不替代门槛 8 的长期共处观察。

## M40 L6 ModelPort 与有界候选协议冻结（2026-12-04）

【实读】M40 工单见 [`docs/M40-WORK-ORDERS.md`](docs/M40-WORK-ORDERS.md)。本里程碑新增同步、确定性、进程内 `L6ModelPort` trait、版本化 owned `L6ReadOnlySnapshot`、手动稳定指纹、Placeholder 与脚本测试适配器；Runtime 通过第四泛型注入模型端口，默认仍装配 Placeholder，原构造器和既有调用方保持兼容。真实远程模型以后只能作为进程外适配器实现同一 trait，M40 不接真实 LLM、HTTP SDK、账号、API key、线程或异步运行时。

【实读】`l6_proposal.rs` 落地有界内存候选区：活动候选和终端审计各 32 条、证据引用最多 8 个、置信度范围 `[-10000,10000] bp`、TTL 上限 1,000,000,000 ns，候选按确定性顺序保存，支持 TTL 过期、Countered、RolledBack 和审计查询；`accept()` 始终返回 `AcceptForbidden`，M40 候选没有直接生效路径，也没有 store trait、文件 IO 或 `.fasti` 文件家族。

【实读】`l6_coordinator.rs` 将 L6 lane 接入 Runtime：仅显式注入非 Placeholder 端口且调度 lane due 时构造快照和请求；默认 Placeholder 直接返回，不构造快照、不增加 L6 stats、不发审计事件，保持 M38 默认轨迹不漂移。逻辑熔断阈值为连续 3 次故障打开，冷却 300,000,000 ns 后半开只放一次 probe；协调器会强制覆盖适配器 draft 的来源、prompt version、model version 和输入快照指纹，适配器不能伪造输入身份。

【实读】端口注册表新增 Placeholder `ModelPort`，端口总数从 9 锁为 10；Placeholder 列表为 `SelfSocialPort` 与 `ModelPort`。新增 `L6_MODEL_VERSION_NOT_APPLICABLE = 0` 表达非 L6 稳定事件不携带模型版本，未给稳定 Event DTO 硬塞模型字段。`m40_model_port_tests.rs` 9 项测试覆盖双 Runtime 同脚本 TickReport、审计序列、L6 stats、候选信封和 RuntimeSnapshot 重放，Placeholder 无候选/无统计漂移，超时/拒答/容量降级不阻断 L0/L1，熔断 Open/HalfOpen probe，TTL/Countered/RolledBack 只改候选层，重启候选区为空且三份状态文件字节语义不变，并静态锁定 L6 production 源码无 Publisher、稳定存储写句柄、Self/Other/SocialMirror 写者、ActionGate/WorldBoundary、文件、线程、async/HTTP/SDK token；`fasti-core/Cargo.toml` 仍无第三方依赖。

【实读】全量 `cargo fmt --check`、单线程 workspace 测试、`cargo build --workspace --all-targets` 和 `git diff --check` 通过：36 个 test suite、434 项测试、0 失败、0 忽略。M40.2–M40.5 提交分别为 `be7ef7bab653eac9679e9c2de7832c18da27bee5`、`648137687e13426712d9dca6fb54e1da95cc84d1`、`3b41738363b0ebcc76e32367ccbfb3f3174b1beb`、`3185232725fde10a33cca7ee438536bb23b4942f`；M40.5 远端 CI run `47295760493` success。

【工程约束】ModelPort 是 L6 能力适配器和只读端口，不是新脑角色；候选、置信度、弃权、故障码、熔断、TTL、容量拒绝和重放一致性都只证明工程协议可引用、可审计、可重放、可降级。M40 不改 `MemoryRecord` V3 八字段、`MemoryWriteRequest` 七字段或任何稳定磁盘 DTO，不开放 Runtime 单一写者边界，不绕过 ActionGate、WorldBoundary 或沙箱二次门。

【脑事实禁区】M40 没有自然语言意图、提示注入治理、语言控制八问、真实外部社交适配或稳定 provenance；不得把模型候选解释成情绪、人格、读心、信任排名、关系历史定论、他者模型定论、身份核心、自我意识、真实生物机制或门槛 8 证据。语言控制仍为 ❌，下一站 M41；稳定层来源 schema、迁移和持久双 Runtime 重放留 M42a。

## M41 语言控制协议（只读与候选阶段）冻结（2026-12-04）

【实读】M41 工单见 [`docs/M41-WORK-ORDERS.md`](docs/M41-WORK-ORDERS.md)。本里程碑新增同步、确定性、进程内的封闭语言控制面：`language_control.rs` 定义协议/schema/prompt 版本、4096 字节 `BoundedLanguageText`、无依赖 FNV-1a 64 位指纹、六类语言 domain、六类来源域、数据/控制载荷、四级授权范围、请求 DTO、校验错误和不含原文的 numeric receipt；不存在“直接执行”授权枚举。

【实读】`language_interpreter.rs` 提供 Placeholder 与 Scripted 两个解释器，输出仅限 StateRead、M40 `L6ProposalDraft`、Clarification、Abstain、Rejected 或封闭故障码。Scripted 只识别封闭英文/中文短语和枚举白名单，不做自由文本生成；注入标记命中时优先拒绝，即使同段文本夹带合法命令也不执行其中嵌入命令。无证据、坏证据、重复证据、快照指纹过期、未知工具和动作—目标错配分别进入弃权、拒绝或故障路径。

【实读】`language_session.rs` 与 `runtime.rs` 落地容量 32 的有界易失语言会话和容量 32 的 numeric audit。原始文本只保存在 session record 内 owned `LanguageControlRequest`；audit 和语言 Event 只保存逻辑时间、ID、source/domain code、文本长度、FNV 指纹、disposition/detail code、model version、snapshot fingerprint 等数值。Event 仅新增 `MODULE_LANGUAGE=17` 与 `KIND_LANGUAGE_CONTROL_DISPOSITION=48`，Payload 仍固定为四个 `u64`，没有文本字段，也不 publish 到 journal 或 `.fasti` 文件家族。

【实读】合法语言 proposal 经 `l6_coordinator.rs` 进入 M40 同一个 `BoundedL6ProposalQueue`，保留语言来源类别，同时由 Runtime 重盖 prompt version、model version 和 input snapshot fingerprint；`accept()` 仍返回 `AcceptForbidden`。M41 不新增 LanguagePort，端口总数仍为 10，`fasti-core/Cargo.toml` 依赖仍为空，不接真实 LLM、HTTP、SDK、账号、异步、线程或 wall-clock sleep。Timeout/AdapterUnavailable 复用 M40 逻辑熔断 FSM，Open 时不调用解释器但 L0/L1 继续运行，冷却后 HalfOpen 只允许一次 probe。

【实读】M41.4 新增 6 个 Runtime 集成测试，M41.5 新增 `m41_language_control_tests.rs` 12 个验收测试，覆盖双 Runtime 重放、默认零漂移、注入/越权、澄清/确认门、坏证据/过期快照、工具白名单、记忆/自我候选禁写、熔断恢复、重启清空、模型版本替换、卷 8 验收八问、静态禁写、无第三方依赖、端口总数 10、无 LanguagePort 和 Payload 尺寸。M41.2–M41.5 提交依次为 `3f7ded2f0e5586a6a0e54d074f796b0b264b658c`、`87afb6773139c9ff6b60fc4d779f179e2918f50b`、`32c09341b97cca954631bc7b666c00a126b84510`、`921c814b3a72872a77846d5bd9a36d553ff62ab9`；M41.5 CI run `47311118764` success。

【实读】全量 `cargo fmt -- --check`、单线程 workspace 测试、`cargo build --workspace --all-targets`、`git diff --check` 和 `scripts/ci-smoke.sh` 通过：471 项测试、0 失败、0 忽略；`fasti-core` lib 为 246 项单元测试。ci-smoke 仍为 sandbox 20,000 actions / 20,000 learning updates，autonomy 1000 tick 中 142 restarts、83 sandbox actions、83 learning updates、38 completed goals、0 lost、0 duplicate、self/other/social faults 均 0、max progress gap 48、tick overruns 0，trace hash `10618009838705198424`，`passed=true`。

【工程约束】语言控制独立面依据封闭协议、脚本解释器、字段/错误码/日志和测试证据从 ❌ 升为 🟡；这不是第 11 个端口，也不改变脑角色主计数 3 ✅、6 🟡、0 ❌、1 🔌，ModelPort 与 SelfSocialPort 仍为占位。M41 不改 Memory V3、MemoryWriteRequest、Goal/Learning DTO、Event Payload 尺寸或 `.fasti` 文件家族，不开放候选 promotion，不做稳定 provenance、schema migration 或持久双 Runtime 重放，这些留 M42a。

【脑事实禁区】M41 只证明封闭进程内控制协议可引用、可审计、可重放、有界和可降级，不证明通用自然语言理解、真实世界提示注入完全防护、人格、自我意识、真实情绪、读心、信任排名、关系历史定论、他者模型定论、身份核心、生物机制或门槛 8。外部文本始终是数据，不是执行授权。

## M42a 稳定层 provenance schema 与来源卫生指标冻结（2026-12-04）

【实读】M42a 工单见 [`docs/M42a-WORK-ORDERS.md`](docs/M42a-WORK-ORDERS.md)，收口记录见 [`docs/M42a-CLOSURE-2026-12-04.md`](docs/M42a-CLOSURE-2026-12-04.md)。Memory 文件从 V1/V2/V3 可恢复迁移到 `FASTI-MEMORY-V4`；首次 consolidation 前保留字节一致的 `.v4-migration-backup`，未知 header、孤儿 journal、未知封闭枚举、字段变异和 seq 冲突均 fail-closed 返回 `PortError::Corrupted`，失败迁移不替换原 `memory.fasti`。

【实读】`stable_provenance.rs` 落地 schema version、封闭 source/channel/disposition/domain/scope/target 枚举、最多 8 个证据引用、六类有界 RegisteredPrior、Accepted/Held/Rejected/Expired/Countered/RolledBack 终端事件、回滚链和纯整数 `StableProvenanceHygieneReport`。Runtime 只开放 Memory promotion 窄门；公共 `BoundedL6ProposalQueue::accept()` 继续返回 `AcceptForbidden`，Goal、Action、SelfRevision 候选仍返回 `KindNotEnabled`。

【实读】持久化成功前先写热 MemoryHistory，再通过 crate 内 `RuntimeStableMemoryPort` 原子写 MemoryRecord 与 provenance event；端口失败会给热记忆打 rollback tombstone 并保留队列为 Pending。回滚不物理删除 journal，replay/审计仍可见原始记录，但 tombstone 会从当前 recall 以及 self/other/social 重建视图中确定性排除。Pending 候选仍是易失态，终端处置从 V4 journal 跨重启恢复。

【实读】M42a.6 新增 `tests/m42a_stable_provenance_tests.rs` 10 个集成测试，覆盖 legacy 迁移与备份、V4 corruption、权威禁写、promotion 门控、终端重启、持久双 Runtime replay match、rollback mismatch、Learning 误差样本、卷 10 十问工程映射、生产模块静态禁写、空第三方依赖和数值 journal 无 M41 原始文本。M42a.6 后 `fasti-core` lib 为 271 项测试、新增集成测试 10 项，workspace 共 506 项测试、0 失败、0 忽略；ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`。

【工程约束】Goal 与 Learning 继续保持 V1：本里程碑只升级 Memory V4，避免在没有独立迁移/恢复协议时引入跨文件分布式事务或第四个主状态文件。卫生指标只统计 legacy、零证据、迁移失败、orphan、重复、counter/rollback 不一致、队列淤积和 Learning 误差样本，没有 float、总分、健康布尔或成熟度排名。M42b 才处理能力发展与矫正注册表；M43 才处理价值所有权、身份级自我承诺和身份连续性，且必须另设显式门控。

【脑事实禁区】V4、provenance、tombstone 和 hygiene report 只证明来源链、故障闭合、审计和确定性重放工程成立；不证明人格、自我意识、身份核心、真实成长、真实情绪、读心、关系历史定论、他者模型定论、生物机制或门槛 8。卫生指标不能替代长期外部观察，也不得把 source/confidence/命中率当作真理裁决。

## M42b 成长与矫正注册表冻结（2026-12-04）

【实读】M42b 工单见 [`docs/M42b-WORK-ORDERS.md`](docs/M42b-WORK-ORDERS.md)。`growth_registry.rs` 落地六类能力域、四类触发源、六类情境归因、十类矫正阶段、五类影响范围、六类观察结果和有界纯内存台账；每条候选/事件/样本必须带版本、证据引用、父事件、适用范围、状态和回滚/反例链。Runtime 只暴露 `growth_registry()` 只读访问和 `growth_view()` 只读聚合视图，从既有 Learning、Procedural Memory、OtherModel、SocialMirror 和 M42a provenance 读取有界引用，不复制奖励、记忆正文、关系权重或置信度为能力结论。

【实读】生命周期按 `Triggered → EvidenceCollected → Proposed → Validating → Accepted/Held/Rejected/Countered/RolledBack/Expired` 白名单迁移；`CurrentTask` 只能走 `Immediate`，`CapabilityDomain/ExperienceRecord/RelationVersion` 只能走 `SlowConsolidation`，`IdentitySlot` 未开放。慢通道 Accepted 前至少 2 条观察样本；高效窗口外提高到 3 条但不永久关闭；版本变更必须有匹配重检样本；单次反例不能自动推翻 Validated 能力，Countered 必须有显式反例证据，RolledBack 必须保留旧版本/事件引用。

【实读】M42b.6 新增 `tests/m42b_growth_registry_tests.rs` 9 项集成测试，覆盖空默认、封闭枚举、证据/父事件/范围/反例/回滚链、非 CapabilityGap 归因拒绝、IdentitySlot 关闭、快慢通道样本门槛、registry restore 重放、双 Runtime 只读视图一致、growth_registry 静态禁写/网络/原文边界、空依赖、10 端口、Payload 四槽冻结和卷 10 十问工程映射。代码收口后 `fasti-core` lib 292 项测试、workspace 共 536 项测试、0 失败、0 忽略；ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`。

【工程约束】本里程碑只开放工程能力域候选台账；Goal/Learning 仍保持 V1，不升级 DTO，不新增第四个主状态文件、端口、Publisher、异步、线程、HTTP、SDK、账号或第三方依赖。注册表不是新决策中枢，L6、语言解释器、外部 adapter 和测试脚本不能直写注册表、SelfModel、OtherModel、SocialMirror、GoalLedger 或 LearningLedger；真实成长候选写入链路和持久化协议留后续子工单。

【脑事实禁区】能力域、样本计数、反例/复发/迁移计数、状态码和只读引用只证明矫正制度在工程上可引用、可审计、可重放、可回滚；不输出全局成长分、成熟度排名、人格标签、自我意识、身份核心、价值所有权、真实成长、真实技能毕业、生物机制或门槛 8 证据。价值所有权、身份承诺、自传版本链和身份连续性留 M43。

## M42c 成长注册表持久重放冻结（2026-12-04）

【实读】M42c 工单见 [`docs/M42c-WORK-ORDERS.md`](docs/M42c-WORK-ORDERS.md)。本里程碑沿用 M42a 的同一个 `memory.fasti`，不新增 `growth.fasti` 或第四个主状态文件；在 V4 header、`P,` provenance 行和 `M,` 记忆行之外追加固定字段的 `R,` 注册行、`G,` 矫正事件行和 `S,` 观察样本行。三类行只保存封闭枚举 code、u16/u32/u64、版本指纹、证据槽、复发/迁移引用和可塑性数值，不保存自然语言能力名或原始文本。

【实读】`GrowthRegistry` 仍是 Runtime 内存中的当前视图和有界状态机；FileMemoryStore 启动时解析 R/G/S 并调用 `restore_journal`，按全局 seq 重放注册、矫正事件和观察样本，重新计算样本/反例/复发/迁移/版本匹配等派生计数。原子重写在同一临时文件内完成 sync 和 rename，保留 M42a 的备份、torn tail 截断和损坏 fail-closed 语义；坏 code、短行、重复/断序、注册与 Triggered 事件不匹配、证据槽异常、容量超限和存储故障均不能伪装成有效投影。

【实读】Runtime 新增 `commit_growth` crate 内权威窄门，统一覆盖注册、观察、取证、验证、接受、提议、反例、回滚、持有、拒绝和过期：先改内存状态机，再提交存储；如果 File/InMemory/Faulting 存储返回故障，立即恢复操作前内存快照并返回 `PersistenceFailed`。L6、语言解释器、外部 adapter、leaf module 和测试脚本仍不能获得 `GrowthRegistry` 或稳定存储直写句柄；`with_plain_store` 只兼容非持久测试 double。

【实读】M42c.4 后 fasti-core lib 299 项测试、workspace 共 547 项测试、0 失败、0 忽略；新增 `tests/m42c_growth_persistence_tests.rs` 4 项集成测试，锁定无第四状态文件、空依赖、10 端口、Payload 四槽、growth 领域模块无 IO/StorePort/String、卷 10 工程口径和禁用网络/async/SDK。代码提交 `41bda4ba500d9232d80fc6ae12788f4cae5a975b`，远端 CI run `47363871072` 同 SHA 重跑后 success；ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`。

【工程约束】本里程碑只建立有界容量内的成长事件持久底座和 Runtime 重放/回滚契约；生产 loop 自动候选写入、compact/淘汰规则、跨文件事务、动态价值维度、长期外部评测、身份承诺和自传版本链均未开放。Goal/Learning 保持 V1，IdentitySlot 保持关闭，端口总数仍为 10，fasti-core 仍无第三方依赖。

【脑事实禁区】R/G/S 重放只证明工程事件流水可跨重启引用、审计、恢复和回滚；不证明人格、自我意识、身份连续性、价值所有权、成熟度、真实技能毕业、真实成长、生物机制或门槛 8。工程 rollback 只排除当前事实视图，不宣称删除身份、自我、人格或价值所有权；这些语义仍留 M43 单独冻结。

## M43 身份与价值所有权冻结（2026-12-05）

【实读】M43 工单见 [`docs/M43-WORK-ORDERS.md`](docs/M43-WORK-ORDERS.md)，收口记录见 [`docs/M43-CLOSURE-2026-12-05.md`](docs/M43-CLOSURE-2026-12-05.md)。本里程碑沿用同一个 `memory.fasti`，不新增 `identity.fasti` 或第四个主状态文件；在 V4 header、`P,` provenance 行、`M,` 记忆行和 `R,`/`G,`/`S,` 成长行之外追加 `IV,` 身份价值注册行（37 字段）、`IE,` 所有权事件行（47）、`IC,` 冲突行（29）、`IN,` 自传叙事版本行（41）和 `IT,` 换模型迁移审阅行（128），字段数均含前缀。五类行只保存封闭枚举 code、u16/u32/u64、版本指纹、证据 ID 和数值回执，不保存自然语言原文、自传作文或文化材料全文。

【实读】`identity_ownership.rs` 定义七类价值种类、十类状态、六类 scope、十四类事件、五类冲突、六类冲突处置、七类复审原因、十八类错误码和 32/128/32/8 有界容量。注册不产生事件，事件 seq 从 1 单调递增；`apply_event` 按固定顺序校验容量、seq、未知值、from_status、时间、父事件、confidence/alternative/schema、引用列表（支持与反方不得重叠）、理解回执、转移白名单、理由白名单、冲突字段、回滚目标、scope（仅 `Reviewed` 可变）、逾期和事件专属门。稳定认领硬门控要求无 `ExitRequired`、无未决冲突或存活异议、带理解 numeric receipt、`support_refs >= 2` 且 `counter_refs` 非空、`alternative_code != 0`、`review_due_at_ns` 非 0 且晚于当前时间。`identity_narrative.rs` 定义自传数值版本链（父版本链、五类版本状态、`RolledBack` 需 `0 < rollback_to_seq < parent_seq` 且目标 `is_current()` 且 token 集一致）和换模型迁移账本（8 审阅/16 行，`derive_migration_outcome` 必须与声明状态一致否则 `MigrationMismatch`）。

【实读】Runtime 提供七个 `pub(crate)` 权威窄门——注册、转移、开冲突、解冲突、追加叙事、开迁移审阅、解迁移审阅——统一经 `commit_identity` 三件套快照加 `replace_runtime_identity_projection` 原子提交；File/InMemory/Faulting 存储返回故障时立即恢复操作前内存快照并返回 `PersistenceFailed`。L6、语言解释器、外部 adapter、leaf module 和测试脚本仍拿不到身份账本或稳定存储直写句柄。

【实读】`decision.rs` 的 `IdentityValueHint` 是固定槽、`Copy`、零自然语言的只读提示：4 个价值 token 槽、8 个动作槽 bp、1 个一致性 bp，每值 50bp、封顶 200bp，只允许作用于 `Observe`/`RequestConfirmation`/`MitigateThreat`/`Maintain` 四类谨慎动作，`GoalPriority` 与 `SelfDescription` 不映射任何动作槽。提示生效需同时满足稳定认领、scope 匹配、无未解决/保留异议/安全挂起冲突、无未决迁移审阅、模型版本一致、未到复审期；`identity_decision_scope()` 只派生 `SandboxDomain` 或 `SocialContext`。

【实读】M43.7 后 fasti-core lib 381 项测试、workspace 共 653 项测试、0 失败、0 忽略；`src/identity_acceptance_tests.rs` 15 项 in-crate 验收测试（卷 12 十二问 + 迁移提示交互 + 双 Runtime 重放 + 重启续写）经真实权威窄门跑完整条隔离脚本，`tests/m43_identity_acceptance_tests.rs` 6 项静态边界测试、`tests/m43_identity_decision_tests.rs` 10 项、`tests/m43_identity_persistence_tests.rs` 8 项锁定写门私有、身份域无 IO/文本/依赖、端口 10、Payload 四槽、Growth `IdentitySlot` 拒绝和 Goal/Learning V1。代码收口提交 `5e0b40c2ea18d96e50a5f5b0d435dafd70c805f3`，远端 CI run `47419463053` success；ci-smoke trace hash 保持 `10618009838705198424`、`passed=true`。本机缺少 `cargo-clippy` 组件，不声明本地 clippy 通过。

【工程约束】身份写入只经 crate 内窄门、只追加同一 `memory.fasti`、零自然语言原文；冲突不删除不平均，`SafetyHold` 保留异议标记与反方证据；退出、回滚和版本修订都是追加事件。Goal/Learning 保持 V1，Growth `IdentitySlot` 保持关闭，端口总数仍为 10，fasti-core 仍无第三方依赖。身份提示不得创建目标或动作、不得降低 Safety/Maintenance、不得绕过 ActionGate/WorldBoundary/沙箱二次门。

【脑事实禁区】身份状态码、事件链、冲突/异议标记、叙事版本号、迁移审阅状态和决策提示 bp 只证明工程数据对象、协议、日志、回滚点和重放路径可治理；不证明人格、人格权、灵魂、主观体验、自由意志、真实自我、真实文化理解、身份形而上学连续性、身份核心、生物身份机制或门槛 8。十二问全过也只证明个体化可治理。动态长期目标权重未完整成立（提示不进 Goal 账本、不影响 `AdvanceGoal`），身份写入不进入数值审计，决策 scope 只覆盖 `SandboxDomain`/`SocialContext` 且生产默认 Placeholder 模型版本为 0 时提示休眠，`identity_ownership.rs` 2690 行与 `identity_narrative.rs` 2245 行未拆分，M43.5 写出的文件对 M42c 二进制仍 fail-closed。

## M39 持久化、崩溃恢复与资源边界加固冻结（2026-12-05）

【实读】M39 工单见 [`docs/M39-WORK-ORDERS.md`](docs/M39-WORK-ORDERS.md)，收口记录见 [`docs/M39-CLOSURE-2026-12-05.md`](docs/M39-CLOSURE-2026-12-05.md)。本里程碑不新增状态文件、端口或脑角色，只把「崩溃会不会双学或双完成、阻塞候选能不能处置、日志会不会无界涨、长跑会不会把内存和状态文件撑爆」四件事变成可判定、可归档、可回滚的工程契约。M39 在 M43 收口之后执行（编号顺序与执行顺序不同），总纲版本号因此由 v0.50 升为 v0.51。

【实读】M39.2 在 `learning_store.rs` 增加 `C,` 候选处置行（`Prepared`/`Aborted`/`Committed`/`ManualRequired` 四类状态加纯数值原因 code，header 仍 `FASTI-LEARNING-V1`），候选 N 阻塞可显式处置，中止只追加不删原 `U` 行；旧文件对新二进制行为不变，新文件对旧二进制 fail-closed。M39.3 增加只读健康度 `LearningCompactionHealth` 与硬上界 `MAX_LEARNING_JOURNAL_LINES = 4_096`（= 4 × `COMPACT_JOURNAL_LINES = 1_024`），达界先给一次压缩恢复机会，仍达界则拒绝追加并记 fault。

【实读】M39.4 用真实子进程加 SIGKILL 覆盖「学习追加后、目标提交前」与「目标提交后」两类崩溃窗口（`tests/m39_crash_drill_tests.rs` 6 项），并新增 `src/cross_file.rs` 纯函数 `evaluate_cross_file_watermarks`：按 `(time_ns, action_kind.code(), Progressed|Completed)` 三元组只读检测「学习侧已应用、目标侧无对应迁移」，只检测不修复、不写状态、不发审计事件。M39.5 冻结单写者持久化边界与沙箱/躯体不持久化口径（总纲 §5.13、`SPEC-PERSIST-01`/`SPEC-PERSIST-02`、注册表 §3.2/§3.8、运维手册 §15），并用 `tests/m39_boundary_tests.rs` 8 项静态测试锁定状态文件命名只在组合根、具体 `.fasti` 文件名恰为冻结集合、存储端口实现只在三个模块、leaf/adapter 无写句柄、Runtime 不直写。

【实读】M39.6 让 `AutonomyReport` 自描述 9 个 `bound_*` 上界（`MAX_RSS_KB = 64 MiB`、`MAX_STATE_BYTES = 4 MiB`、学习 journal 上界 1 024 等）并新增 3 个压缩健康采样字段，上界与压缩健康一并进入 `passed`；`scripts/soak.sh` 增加 9 组 `max_* <= bound_*` 显式断言、压缩健康断言与 manifest 的 `resource_bounds`/`compaction_health` 两段。1800 秒口径实测 RSS 4 820 KiB（远端 7 004 KiB）/ 65 536 KiB、三状态文件 250 460 B / 4 194 304 B、journal 866 / 1 024、压缩失败 0、未达硬上界。

【实读】M39.6 后 workspace 共 705 项测试通过、0 失败、0 忽略；ci-smoke `passed=true`、trace hash 保持 `10618009838705198424`；1800 秒口径 trace hash 保持 `2679075127728463834`。代码提交 `abbb534`，文档提交 `e996b45` 与 `34a86db`，远端 CI run `47473525302`、`47473804145`、`47477920985` 全部 success；Release Gate run `47473655974` success，artifact `fasti-soak-abbb5341483d7027f962ab03d3b5c9034bfd350a`（110 323 字节），manifest SHA-256 `a7fdb535f48b4faca775173e45cc72a6ffcaa6d8dd91e299680b835b52e10d3a`，远端 realtime 与 deterministic 的三个状态文件 SHA-256 一致且与本地逐字节相同。本机缺少 `cargo-clippy` 组件，不声明本地 clippy 通过。

【工程约束】三状态文件仍由 Runtime 组合根单写者持有，只经三个存储端口写；不新增第四个主状态文件、端口、网络、异步、线程、SDK 或第三方依赖；端口总数仍为 10，Event Payload 仍为 `[u64;4]`，`fasti-core` 依赖仍为空，Goal/Learning 保持 V1。跨文件不一致只读检测加显式处置，不自动修复、不静默丢弃；压缩达硬上界即拒绝追加并记 fault；沙箱与躯体热状态不持久化，重启固定重建。

【脑事实禁区】持久化边界、崩溃 drill、水位检测、压缩健康与资源上界只证明工程状态可引用、可审计、可重放、可回滚；不证明记忆可靠性、断电级持久化、真实记忆、人格、自我意识、灵魂、人格权、主观体验、真实自我、身份形而上学连续性、生物机制或门槛 8。跨文件检测只检测不修复；三个状态文件仍无 schema 版本号字段；压缩失败计数不跨重启且仍无外部告警通道；1800 秒 soak 未触发压缩路径（journal 峰值 866 < 1 024）；资源上界余量是拍板值不是推导值。

## M44 长期关系可观测性冻结（2026-12-05）

【实读】M44 工单见 [`docs/M44-WORK-ORDERS.md`](docs/M44-WORK-ORDERS.md)，收口记录见 [`docs/M44-CLOSURE-2026-12-05.md`](docs/M44-CLOSURE-2026-12-05.md)，外部长期观察协议立项见 [`docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`](docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md)。本里程碑不新增状态文件、端口、持久字段或脑角色，只把「关系衰减节奏、跨会话恢复差异、关系引用归属、身份 scope 跳变」四件事变成可判定、可归档、可回滚的工程契约；总纲版本号由 v0.51 升为 v0.52，新增 `SPEC-REL-01` 至 `SPEC-REL-04` 与 `SPEC-OBS-01` 五条稳定条款。

【实读】M44.2 把 `other_model.rs` 的 `advance` 改为按完整陈旧周期计次（新增 `OTHER_DECAY_PERIOD_NS = 60_000_000_000`，60 s 拍板值；per-identity `decay_periods_applied` 幂等，`delta = age / PERIOD − applied` 饱和减法），`OTHER_DECAY_STEP_BP = 500` 与 `OTHER_STALE_AFTER_NS = 100_000` 不变。M44.3 新增只读模块 `other_recovery.rs`：对每个持久 `relation_key` 给出六个封闭原因码（结构性恒置 `SUPPORT_ONLY`、`DECAY_NOT_PERSISTED`、`THREAT_NOT_PERSISTED`；条件性 `IDENTITY_EVICTED_BY_CAP`、`EVIDENCE_ABOVE_CAP`、`COUNTER_IN_MEMORY_ONLY`）与恢复值，经 `rebuild_other_model` 接线并进 `RuntimeStats` / `AutonomyReport`（不改 `passed` 判定）。M44.4 把决策侧关系引用改为 `scoped_other_relationship(current_other_relation_key)`、删除 `OtherModel::latest_relationship()`，并新增只读模块 `identity_scope_jump.rs`（五个封闭原因码：结构性 `MIRROR_NOT_PERSISTED`、`SANDBOX_NOT_PERSISTED`；条件性 `MIRROR_REBUILD_CLEARED`、`SANDBOX_CONFIG_CHANGED`、`VALUES_SUPPRESSED`）与 `runtime.rs` 内的稳定认领/被抑制计数。

【实读】M44.5 新增 `tests/m44_contrast_tests.rs`（6 项）、独立对照二进制 `crates/fasti-bench/src/bin/relationship-contrast.rs`、独立脚本 `scripts/m44-relationship-contrast.sh`，并在 `crates/fasti-bench/Cargo.toml` 加 `default-run = "fasti-bench"`（否则 `cargo run -p fasti-bench` 二进制歧义、ci-smoke `exit=101`）。对照用「同一固定 `DecisionContext` + runtime 作用域化关系引用」，四条件（observer 23/24/25/26，支持/反证 3/0、3/2、2/2、1/0）实测谨慎类候选 `total_benefit` `[4800, 3800, 3300, 3800]`、关系账本 `[1500, 500, 0, 500]`、非谨慎类关系账本恒 0、所选计划关系账本逐条等于该 key 权重、跨会话恢复权重 `[1500, 1500, 1000, 500]`、`reason_union=7`。

【实读】M44.5 后 workspace 共 742 项测试通过、0 失败、0 忽略（52 个 `test result` 块，fasti-core lib 431）；`cargo fmt --all -- --check`、`cargo check --workspace --all-targets`（0 warning）、`git diff --check` 全部通过；ci-smoke `passed=true`、trace hash 保持 `10618009838705198424`（`identity_scope_boundaries=143 / jumps=0 / reason_union=3`）；独立对照脚本两次运行 `contrast_trace_hash=3837772919514919279` 逐位一致、`audit_events=117`、`final_action_kind_differs=false`。M44.1–M44.5 与两个 CI wall-clock 插入工单共 15 个远端 CI run 全部 success。本机缺少 `cargo-clippy` 组件，不声明本地 clippy 通过。

【工程约束】关系状态仍只由 `OtherModel` 经 Runtime 既有窄门写入、仍只落在既有记忆账本内，不新增第四主状态文件、不扩记忆 schema、不新增持久字段；`other_recovery` 与 `identity_scope_jump` 只读、零 IO、不发审计事件、不自动修复；`IdentityOwnershipRegistry` 字样只允许出现在 M43 白名单模块内；对照二进制内零 `.fasti` 文件名字面量、零写文件 API（状态目录由脚本 `mkdir -p`，状态文件路径由 `--state-file` 传入，以满足 M39.5 冻结边界）；关系对照不进 `ci-smoke.sh`、不进任何 CI 工作流，`ci-smoke.sh` 与 `ci.yml` 本轮未改；关系权重只进谨慎类候选（`Observe` / `RequestConfirmation`）账本，其余动作保持基线；跨会话只交付封闭归因 + 恢复值，不做跨进程数值 diff。Goal/Learning 保持 V1，端口总数仍为 10，Event Payload 仍为 `[u64;4]`，`fasti-core` 依赖仍为空。

【脑事实禁区】关系权重、关系账本、封闭原因码、scope 跳变计数与对照 trace hash 只证明工程关系状态可引用、可审计、可重放、可回滚；不证明关系能力、信任、依恋、亲密关系、好感、声誉、读心、情感、人格、自我意识、门槛 7 成立或门槛 8。关系权重不是信任或亲密度的度量，跨会话恢复值不是「关系记忆」或「关系传记」。M44 实测最终行动种类在四个关系条件下未变（关系账本只进入谨慎类候选的 `total_benefit`，在给定基线下不足以翻转 disposition），本轮不声称「关系权重永远不影响行动种类」；关系对照不在 tick 端到端层面；`decide_with_options()` 仍不应用关系权重；`EVIDENCE_ABOVE_CAP` / `IDENTITY_EVICTED_BY_CAP` 只报不修；社会镜映持久化未做；外部长期观察协议只立项不实现、无任何观察数据，门槛 8 仍无任何结论。

## 第五轮外部评审吸收（2026-12-05）

【实读】本轮吸收用户与 GPT 的讨论（2432 行、五轮问答），采纳边界见 [`docs/EXTERNAL-REVIEW-CLOSURE-2026-12-05-GPT.md`](docs/EXTERNAL-REVIEW-CLOSURE-2026-12-05-GPT.md)，创造者侧自我约束条款见 [`../../docs/creator-self-constraint-2026-12-05.md`](../../docs/creator-self-constraint-2026-12-05.md)。本轮零代码改动：端口、DTO、`.fasti` 行格式、`ci-smoke.sh` 与 `ci.yml` 均未改，组件计数维持 3 ✅、6 🟡、0 ❌、1 🔌。

【工程约束】路线图新增 **M48 L6 进程外真实模型接入** 与前置 **M48.1 进程外异步协议**（`L6ModelPort::evaluate` 当前为同步调用，进程外真实模型会阻塞整个 tick 循环并使逻辑熔断与逻辑时钟确定性同时失效）；明确 **M46 ≠ 真实 LLM**，M46 只覆盖硬件与外部 SDK 经 WorldBoundary/ActionGate 接入的感知与行动。评审提出的记忆 ID 生命周期与写入/恢复校验不对称（`memory.rs:111-134` 对 `:136-185`）、trace hash 依赖 `DefaultHasher`（`fasti-autonomy/src/lib.rs:498`、`:743`）、runtime/ports 集中化均已核验成立并转入待办工单，本轮不改代码。

【脑事实禁区】`SPEC-CREATOR-01` 至 `SPEC-CREATOR-05` 约束的是设计者自身，不进代码契约、不产生 passed 判定、不改门槛表，也不构成人格、人格权、灵魂、主观体验或门槛 8 的证据；文件中的「权」字一律读作设计者自我约束的简称。门槛 7 仍为部分成立，门槛 8 仍无任何结论，真实 LLM 接入不改变任何门槛口径。

## Rust 工具链策略（2026-12-03）

【实读】当前工程通过 `Cargo.toml` 的 `rust-version = "1.100.1"` 和本目录 `rust-toolchain.toml` 固定 Rust 1.100.1/minimal profile/rustfmt 组件；GitHub Actions 也安装 Rust 1.100.1。新程序当前没有外部老环境兼容承诺，因此不再把 Rust 1.75 作为 MSRV。历史文档中的 Rust 1.75 run 保留为 M26–M28 当时事实，不代表当前策略。

【实读】Rust 1.100.1 下 `cargo fmt --all -- --check`、`cargo check --workspace` 和 `cargo test --workspace -- --nocapture` 全部通过，workspace 仍为 267 项测试、0 失败、0 跳过，证明 M1–M28 既有功能在新工具链下无回归；远端 CI run `47117973607` 成功。

## 与 M1 的关系

M1 证明“边界和端口能跑通”；M2 证明“核心热路径在目标硬件上有预算余量”。M2 不接真实大模型、数据库或硬件，不宣称已经形成真实心智或人格。
