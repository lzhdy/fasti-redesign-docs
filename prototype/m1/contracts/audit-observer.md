# 审计观察面契约卡

- 实现：`fasti_m1/audit.py::InMemoryAuditLog`、`AuditObserver`
- 端口：`AuditSink`、`AuditReader`
- 时间尺度：全系统只读观察

## 状态所有权

`InMemoryAuditLog` 是审计记录的唯一写者。`AuditObserver` 只暴露查询，不暴露 `record` 或 `append`。

## 输入与输出

- 输入：各模块发布的事件与故障事件。
- 输出：不可变事件快照、因果链查询。

## 不变量

1. 审计观察面不得反向直写运行时状态。
2. 审计不得参与决策调用链。
3. 查询返回元组快照，调用方不能修改日志内部列表。
4. 所有事件保留逻辑时间、来源、目标、载荷与因果父节点。

## 失败语义

- M1 内存日志无持久化失败模式。
- 观察者自身不捕获业务异常，也不改写业务状态。

## 审计事件

- 所有运行时事件。
- `neural.handler_failed`
- `endocrine.subscriber_failed`

## 契约测试

- `AuditObserver` 没有写方法。
- 后续查询不会改变先前返回的快照。
