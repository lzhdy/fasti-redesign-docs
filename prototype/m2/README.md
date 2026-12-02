# FasTI M2：Rust 核心与性能预算

M2 把 M1 的契约原型迁移到 Rust 核心运行时，并在个人电脑上建立第一份可复现性能基线。M1 Python 原型保留为契约与回归基线，不进入 M2 热路径。

## 已冻结决策

- 核心运行时：Rust。
- Python：离线测试编排、研究脚本、性能报告、慢速策略原型和模型适配层。
- C/C++：硬件驱动、现有 SDK、SIMD/专用计算，通过进程和端口隔离。
- 大模型推理：独立进程或服务，不进入 L0/L1 硬实时回路。
- 性能按时间尺度分层，不设单一总延迟。
- 所有数值先作为设计预算，必须由实机基准校准。

## 个人电脑基准

| 项目 | 配置 |
| --- | --- |
| 机型 | MSI Vector GP68HX 13VH |
| CPU | Intel Core i7-13700HX，16 核 24 线程 |
| 内存 | 32 GB（系统报告 34,045,472,768 字节） |
| GPU | NVIDIA GeForce RTX 4080 Laptop，12,282 MiB 显存 |
| 系统 | Windows 11 家庭中文版，64 位 |
| 工具链 | Rust 1.99.1、Python 3.13.18、Git |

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
│   │   │   ├── scheduler.rs   L0–L6 多速率调度
│   │   │   ├── somatic.rs     躯体状态单一写者
│   │   │   ├── endocrine.rs   HPA/HPT/社会通道慢变量
│   │   │   ├── motivation.rs  压力与自我打断
│   │   │   ├── memory.rs      有界内存记忆
│   │   │   ├── action.rs      行动候选与门控
│   │   │   ├── audit.rs       有界只读审计环
│   │   │   └── runtime.rs     最小闭环组合根
│   │   └── tests/             跨模块契约测试
│   └── fasti-bench/
│       └── src/main.rs        事件总线、闭环、调度器微基准
├── benchmarks/                实机基准报告
└── scripts/                   Windows/Linux 验证脚本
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

只跑基准：

```bash
cargo run --release -p fasti-bench -- --iterations 200000
```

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

## 与 M1 的关系

M1 证明“边界和端口能跑通”；M2 证明“核心热路径在目标硬件上有预算余量”。M2 不接真实大模型、数据库或硬件，不宣称已经形成真实心智或人格。
