# 躯体状态面契约卡

- 实现：`fasti_m1/somatic_state.py::SomaticState`
- 端口：`SomaticPort`
- 时间尺度：快状态与快事件

## 状态所有权

唯一写者：`SomaticState`。拥有能量、热状态、完整性、疲劳、睡眠压力、行动图式、当前动作和反射状态快照。

## 输入与输出

- 输入：资源消耗、恢复、损伤、睡眠压力变化、当前动作与反射快照。
- 输出：不可变 `SomaticSnapshot`、`somatic.changed` 等事件。

## 不变量

1. 数值字段使用白名单与范围校验。
2. 外部模块只能通过 `request_change` 请求变更。
3. 不发布恐惧、愤怒、信任、爱等心理标签。
4. 只保存反射状态快照，不拥有反射逻辑。

## 失败语义

- 未注册字段或越界数值抛出 `ValueError`，状态不变。
- 状态事件发布失败不改变已提交的本地状态；组合根负责故障隔离。

## 审计事件

- `somatic.changed`
- `somatic.action_schema`
- `somatic.current_action`
- `somatic.reflex_snapshot`

## 契约测试

- 快照不可变。
- 非法字段和越界数值被拒绝。
- 世界边界不能引用躯体状态。
