# 世界边界层契约卡

- 实现：`fasti_m1/world_boundary.py::WorldBoundary`
- 端口：`WorldPort`
- 时间尺度：快事件

## 状态所有权

拥有外部输入队列与动作输出队列。不得拥有或引用躯体、脑角色、记忆、动机的实例。

## 输入与输出

- 输入：外部适配器调用 `inject(kind, payload)`。
- 输出：`perceive()` 返回世界事件；`act()` 记录动作结果。

## 不变量

1. 世界事件只能进入 `WorldBoundary`，不能直接调用内部模块。
2. 外部文本不得被标记为内部动机。
3. 所有输出动作必须经过 `ActionGate`。
4. 世界边界不导入 `brain_roles`、`runtime`、`somatic_state` 或 `memory_history`。

## 失败语义

- 非法载荷在适配器层拒绝。
- 世界边界自身不捕获内部模块异常，异常由组合根和神经平面的故障隔离边界处理。

## 审计事件

- `world.event`：由组合根发布到神经平面后记录。
- `world.action`：动作执行结果，由世界边界直接记录。

## 契约测试

- 世界边界没有 `somatic`、`brain`、`memory`、`runtime` 属性。
- 世界边界不得直接导入内部模块。
