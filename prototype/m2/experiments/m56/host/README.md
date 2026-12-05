# M56 实验宿主（路径 B：外围 Rust 进程）

本目录是 M56 实验的外围宿主 crate，对应接线方案拍板文档
`docs/M56.4-WIRING-PLAN-2026-12-06.md` 的**路径 B**：进程内持有内核 `Runtime`，
周期读既有公开只读快照，交旁路，回写一律走既有门控。

## 边界（硬约束）

- 本 crate **不加入**根 `Cargo.toml` 的 workspace members；自带空 `[workspace]` 表，
  因此 `cargo check/test/build --workspace`、`ci-smoke.sh`、矩阵脚本都不编译本 crate，
  实验失败不污染确定性基线（874 passed）。
- **不改动** `crates/*/src`；不新增内核端口、主状态文件或 core 依赖。
- 回写只走内核既有门控（`propose_goal` 等），不直写记忆 / 目标 / 学习 / 激素账本。
- 实验产物（JSONL / ledger）不进仓库；本宿主为内存态，不跨会话持久化。

## 当前状态（M56.5 骨架）

- 旁路是 `NoopSidecar`：不读模型、不产候选，显式弃权。
- 装配确定性沙箱，逐逻辑 tick 推进，周期性注入世界事件，采集只读快照样本。
- 门控默认 dry-run：只构造示例草稿回显字段，不提交、不写账本。
- **本轮不接真实模型，不构成任何实验结论**；输出只记录可审计的结构计数与账本长度。

## 运行

在本目录下（独立 workspace）：

```bash
# dry-run（默认）：装配、逐 tick、采快照、门控 dry-run 回显
cargo run --quiet

# 门控自检：示例草稿走既有门控提交，记录落地目标 id 或拒绝原因（草稿为骨架占位，
# 不来自模型、不构成动机结论）
cargo run --quiet -- --commit-goal
```

报告为单行 JSON：`samples[]` 为周期快照样本，`final` 为结束时刻快照与统计，
`gate` 为门控处置（`dry-run` / `commit`）。

## 下一轮接线预留

- `SidecarBridge::observe` 是旁路抽象点；下一轮接 Python 子进程
  （`../adapter.py` / `../content_store.py` / `../cognitive_task.py`），首轮
  stdin/stdout JSON，并发 1，限流 / 503 按适配器契约留痕。
- 上下文只取结构化数值与封闭码表；激素内感受按封闭码表 + 档位，不进自然语言情绪词。
- 证据纪律：不以模型自陈（「在想 / 长大 / 难过 / 记得」）为判据，一切以内核账本的
  可审计结构变化为准。
