# FasTI M5：10 分钟多生产者并发 soak

日期：2026-12-03  
环境：云主机沙箱，Linux x86_64，Rust 1.100.1 Release

## 配置

- 4 个生产者线程，持续非阻塞发布 `KIND_WORLD_ACTION`。
- 主线程循环调用 `pump_batch(64)` 并消费输出。
- 总线容量 1,024，运行 600 秒。
- 外层 Python 包装脚本通过 `resource.getrusage(RUSAGE_CHILDREN).ru_maxrss` 记录峰值 RSS。

## 结果

| 指标 | 数值 |
| --- | ---: |
| 运行时长 | 600.000 s |
| 接收事件 | 1,267,126,454 |
| 丢弃事件 | 37,817,556,162 |
| 丢弃率 | 96.7580% |
| 处理事件 | 1,267,126,454 |
| 消费输出 | 1,267,126,454 |
| 行动丢弃 | 0 |
| 输出溢出 | 0 |
| 接收吞吐 | 2,111,877 events/s |
| 外层峰值 RSS | 8,781,824 bytes |

【实读】正式 10 分钟运行满足 `accepted == handled == drained`，输出溢出为 0，峰值 RSS 约 8.38 MiB。高丢弃率来自生产者持续满速发布，而消费者每批最多处理 64 个事件；发布路径始终保持非阻塞。

【推测】该 soak 证明有界 pump 在持续并发下没有观察到内存增长、输出泄漏或消费者饥饿；96.76% 丢弃率是当前压力配置的预期结果，不代表正常负载。后续 M6 将用队列水位和车道预算进一步降低高优先级延迟。

## 复现

```bash
cd prototype/m2
cargo build --release -p fasti-bench
python3 scripts/bench-concurrent-soak.py \
  --seconds 600 --producers 4 --bus-capacity 1024 --max-batch 64 \
  --output benchmarks/m5-concurrent-soak-10m.txt
```

原始输出见 `m5-concurrent-soak-10m.txt`。
