# 动机与目标层契约卡

- 实现：`fasti_m1/motivation.py::Motivation`
- 端口：`MotivationPort`
- 时间尺度：中速状态与快事件

## 状态所有权

唯一写者：`Motivation`。拥有压力、持久目标、承诺状态和行动候选序号。

## 输入与输出

- 输入：威胁、目标进展、状态变更、内部压力。
- 输出：自我打断候选、目标变更事件、压力释放事件。

## 不变量

1. 紧迫度与压力必须位于 `[0, 1]`。
2. 压力不得超过 `1.0`。
3. 用户即时满意不是唯一价值来源。
4. 目标更新必须通过 `update_goal` 或 `create_goal`。

## 失败语义

- 未注册目标抛出 `KeyError`。
- 非法紧迫度或负压力抛出 `ValueError`。

## 审计事件

- `motivation.pressure`
- `motivation.interrupt`
- `motivation.goal_created`
- `motivation.goal_updated`

## 契约测试

- 相同脚本产生相同压力与目标状态。
- 脑角色层通过 `MotivationPort` 请求自我打断。
