# 内分泌平面契约卡

- 实现：`fasti_m1/endocrine_plane.py::EndocrinePlane`
- 端口：`EndocrinePort`
- 时间尺度：慢变量

## 状态所有权

唯一写者：`EndocrinePlane`。拥有 HPA、HPT、催产素/加压素社会通道的基线、上限和衰减系数。

## 输入与输出

- 输入：通道触发、逻辑时间推进。
- 输出：不可变 `EndocrineSnapshot`、慢变量广播、订阅通知。

## 不变量

1. 只允许 `hpa`、`hpt`、`social` 三个 M1 通道。
2. 强度不得为负。
3. 无触发时按时间常数向基线衰减。
4. 不得直接生成情绪内容，不得命名恐惧、愤怒、信任或爱。
5. HPG 与完整昼夜轴在 M1 留接口，不实现。

## 失败语义

- 未知通道或负强度抛出 `ValueError`，状态不变。
- 订阅者异常被隔离并记录为 `endocrine.subscriber_failed`。

## 审计事件

- `endocrine.triggered`
- `endocrine.advanced`
- `endocrine.subscriber_failed`

## 契约测试

- HPA 触发后上升，时间推进后向基线衰减。
- 审计载荷不含心理标签。
- 订阅者收到慢变量快照。
