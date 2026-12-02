# FasTI M6：调度器接线与过载降级基准

日期：2026-12-03  
环境：云主机沙箱，Linux x86_64，Rust 1.100.1 Release

## 实现

- `bounded_channel` 增加共享原子深度计数，发布成功加一、消费成功减一。
- `Runtime` 内置 `MultiRateScheduler`，新增 `tick(now_ns) -> TickReport`。
- 车道消费预算：L0=256、L1=128、L2=64、其余=16。
- 队列深度达到容量 75% 时自动降级：预算缩到 1/4（至少 1），并记录 `overload_ticks`。
- `TickReport` 返回 due lane、预算、处理数、降级标记和队列深度。

## 方法

- 每轮 100,000 次 tick，逻辑时钟每次推进 1 ms。
- 正常负载：每 tick 注入 32 个事件，不预填充。
- 高水位负载：预填充 80%，每 tick 注入 64 个事件。
- 总线容量 1,024；Release 构建；每种配置连续 3 轮。
- 每个 tick 后消费输出，避免输出队列溢出干扰结果。

## 结果

| 配置 | 轮次 | tick p99 | tick p99.9 | 降级 tick | 队列峰值 | 处理事件 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 正常 | 1 | 1.111 μs | 11.969 μs | 0 | 32 | 3,200,000 |
| 正常 | 2 | 0.793 μs | 4.676 μs | 0 | 32 | 3,200,000 |
| 正常 | 3 | 0.795 μs | 5.251 μs | 0 | 32 | 3,200,000 |
| 高水位 | 1 | 1.872 μs | 8.831 μs | 100,000 | 883 | 6,400,000 |
| 高水位 | 2 | 2.018 μs | 10.983 μs | 100,000 | 883 | 6,400,000 |
| 高水位 | 3 | 5.530 μs | 19.220 μs | 100,000 | 883 | 6,400,000 |

【实读】正常负载下未触发降级，队列峰值稳定在 32；高水位负载下每轮 100,000 次 tick 全部触发降级，队列峰值稳定在 883，没有持续增长。所有轮次处理事件数等于注入事件数，输出溢出为 0。

【推测】车道预算与 75% 水位降级已把高负载下的单次消费批量限制在 64，避免 L0 被无限排空；通用 Linux 的调度抖动仍会反映在 max 和 p99.9 上，不能据此宣称硬实时。

## 复现

```bash
cd prototype/m2
cargo run --release -p fasti-bench -- --mode scheduled \
  --iterations 100000 --burst-size 32 --bus-capacity 1024 --preload-percent 0
cargo run --release -p fasti-bench -- --mode scheduled \
  --iterations 100000 --burst-size 64 --bus-capacity 1024 --preload-percent 80
```

原始输出见 `m6-scheduled-runs.txt`。
