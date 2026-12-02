# 维护与睡眠层契约卡

- 实现：`fasti_m1/maintenance.py::Maintenance`
- 端口：`SomaticPort`、`MemoryPort`
- 时间尺度：慢维护窗

## 状态所有权

唯一写者：`Maintenance`。拥有维护状态、维护计时、运维债和阈值。睡眠压力仍由 `SomaticState` 拥有。

## 输入与输出

- 输入：逻辑时钟、睡眠压力、应急事件、记忆状态。
- 输出：维护态切换、记忆巩固请求、睡眠压力调节请求。

## 不变量

1. 不得直写睡眠压力，只能调用 `SomaticPort.request_change`。
2. 睡眠压力达到阈值后进入维护态。
3. 维护完成必须触发记忆巩固。
4. 不得承诺睡眠必然产生洞见。

## 失败语义

- 负 tick 数抛出 `ValueError`。
- 记忆巩固失败时 M1 不自动重试，状态保留在维护态等待上层处理。

## 审计事件

- `maintenance.entered`
- `maintenance.completed`
- `maintenance.deferred`

## 契约测试

- 高睡眠压力进入并完成维护。
- 应急延期累积运维债。
