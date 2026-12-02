# 行动门控契约卡

- 实现：`fasti_m1/brain_roles.py::ActionGate`
- 端口：`ActionPort`
- 时间尺度：快事件

## 状态所有权

拥有行动候选序号与门控结果。实际动作状态仍由 `SomaticState` 和 `WorldBoundary` 分别拥有。

## 输入与输出

- 输入：行动名称、风险、可逆性、理由。
- 输出：`ActionCandidate`、授权结果、世界动作事件。

## 不变量

1. 风险值必须位于 `[0, 1]`。
2. 高风险动作只有在可逆时才自动放行；不可逆高风险动作必须拒绝。
3. 执行前必须授权。
4. 世界边界不得自行发起动作。

## 失败语义

- 未授权执行抛出 `PermissionError`。
- 世界动作失败由组合根或上层策略处理，M1 不提供自动重试。

## 审计事件

- `action.authorization`
- `world.action`
- `somatic.current_action`

## 契约测试

- 世界边界不能绕过行动门控。
- 行动候选与授权过程可重放。
