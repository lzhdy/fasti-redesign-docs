# FasTI M10 维护批量巩固与组提交

日期：2026-12-03
环境：云主机 Linux x86_64 沙箱，4 个可用逻辑核，文件系统 `hpvs_fs`
工具链：Rust 1.100.1、Python 3.12.11
代码范围：`prototype/m2/crates/fasti-core`、`prototype/m2/crates/fasti-bench`

## 结论

【实读】M10A 已实现同步批量巩固与文件组提交，并提交为 `d8fcf5a`。多个维护任务合并为一次文件原子替换，批量语义与逐任务顺序执行等价：零 ID 整体拒绝，重复或更小 ID 不重复增强，新任务按输入顺序增加强度，失败时端口内存状态、检查点和目标文件均不变。

【实读】相同 4,096 个任务下，batch=1/8/32/128 的文件吞吐分别为 468–484 / 3,612–3,799 / 15,152–16,379 / 59,089–61,126 任务/秒；同轮 batch=128 相对 batch=1 提升约 126–129 倍。

【工程约束】文件端口仍不进入 L0/L1，只作为 L5 或独立维护进程的同步组提交边界。当前不引入线程或异步 worker，也不宣称父目录 fsync 或断电级持久化。

## 契约变化

- `MemoryStorePort::consolidate_batch(&[u64]) -> Result<Vec<MaintenanceOutcome>, PortError>`：默认逐任务执行，具体端口可覆盖为组提交。
- `InMemoryStore::consolidate_batch`：一次计算整批重复/新增任务数，再一次性增强强度。
- `FileMemoryStore::consolidate_batch`：先计算整批新增任务数，增强记录后只调用一次 `rewrite_all_atomic`。
- `MemoryHistory::consolidate_by(steps)`：按实际新增任务数增强热记忆，强度封顶 10,000。
- `Runtime::consolidate_memory_batch(&[u64])`：端口成功后按实际新增任务数增强热记忆，为每个结果写巩固审计事件。
- `RuntimeStats` 新增 `memory_consolidation_batches` 与 `memory_consolidation_batch_failures`。

## 验证矩阵

| 场景 | 结果 |
| --- | --- |
| 批量与逐任务顺序执行 | 结果与最终强度一致 |
| 批内重复或更小 ID | `duplicate=true`，不重复增强 |
| 任意任务 ID 为 0 | 整批返回 `InvalidTask`，无部分应用 |
| 文件批量写入失败 | 内存状态、检查点和目标文件不变，可重试 |
| 运行时批量端口失败 | 热记忆强度不变，记录因果审计故障 |
| 运行时按新增任务数增强 | 请求条数不等于实际新增任务数 |
| 批内强度封顶 | 单次与批量增强均不超过 10,000 |

当前测试为 42 项单元测试 + 14 项契约测试 + 5 项过载测试，全量 `verify.sh` 通过。原始输出见 `m10-lifecycle-verify.txt`。

## 批量维护基准

命令：

```bash
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 4096 --batch-size 1
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 512 --batch-size 8
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 128 --batch-size 32
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 32 --batch-size 128
```

`--iterations` 表示批次数。以上四种配置每轮均处理 4,096 个任务、预置 256 条记录；分别测量内存批量、文件批量和文件重复任务批量。

| batch | 批次数 | 文件 p99 范围 ms | 文件吞吐范围 任务/秒 | 单任务摊薄 p99 范围 μs | 重复批量 p99 范围 μs |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 4,096 | 3.598–5.243 | 468–484 | 3,597.750–5,242.708 | 0.106–0.107 |
| 8 | 512 | 2.433–3.549 | 3,612–3,799 | 304.064–443.687 | 0.131–0.133 |
| 32 | 128 | 2.089–2.983 | 15,152–16,379 | 65.273–93.231 | 0.190–0.239 |
| 128 | 32 | 2.190–2.917 | 59,089–61,126 | 17.108–22.788 | 0.618–0.680 |

【实读】同轮 batch=128 相对 batch=1 的吞吐提升分别为 126.3×、129.0×、126.3×。文件批量 p99 主要稳定在约 2–3 ms，说明批量主要摊薄全量重写与 `sync_all` 的固定成本，而不是降低单次原子提交成本。

【说明】“单任务摊薄 p99”是批次 p99 除以 batch size，只用于比较组提交的摊薄效果，不代表某个单独任务的真实尾延迟。batch=1 的 p99 更容易受到文件系统抖动影响，因此以相同任务总量下的吞吐作为主要比较口径。原始输出见 `m10-maintenance-batch-runs.txt`。

## 热路径回归

【实读】Release 微基准连续 3 轮、每轮 200,000 次：最小闭环 p99 为 0.537–0.552 μs，p99.9 为 1.259–1.416 μs；事件总线 p99 为 0.070–0.086 μs。与 M9 的 0.556–0.582 μs 相比量级稳定，批量维护没有进入热路径。原始输出见 `m10-micro-runs.txt`。

## 边界

- 当前文件实现仍是契约与可靠性验证用假实现，不是生产数据库。
- 只支持单写者；并发写同一文件不在当前契约内。
- 已保证进程中断下的原子可见性和临时文件隔离；未实现父目录 fsync，不宣称断电级持久化保证。
- 批量接口是同步调用，调用线程会承担整批文件写入时间；不得放入 L0/L1。
- 更大的 batch 会提高单批等待时间，并增加调用方内存占用；当前基准只验证到 batch=128，生产参数需按维护窗口和任务积压量另定。
