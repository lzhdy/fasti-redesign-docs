# FasTI M1：最小个体契约原型

M1 是 M0 模块边界的内存假实现。目标是先把“谁能写什么状态、谁通过什么端口调用谁、同一事件序列能否重放”变成可执行契约，而不是立即接入真实大模型、外部硬件或冻结代码仓。

## 范围

- 单进程 Python 标准库实现，无第三方依赖。
- 9 个 M0 模块的内存假实现：世界边界、躯体状态、神经平面、脑角色、行动门控、内分泌、记忆、动机、维护。
- 只读审计观察面与显式组合根。
- 逻辑时钟、事件序号、因果父节点、确定性重放。
- 契约测试与故障注入。

M1 不包含：真实大模型、真实机器人、数据库、网络服务、完整内分泌系统、完整昼夜轴、性腺轴、用户特权节点、角色卡、人设或人格注入。

## 目录

```text
prototype/m1/
  fasti_m1/
    contracts.py       端口协议与不可变数据契约
    clock.py           逻辑时钟与事件序号
    audit.py           只读审计观察面
    somatic_state.py   躯体状态唯一写者
    neural_plane.py    快事件路由与故障隔离
    endocrine_plane.py 慢变量通道
    memory_history.py  内存记忆与巩固
    motivation.py      压力、自我打断与目标
    maintenance.py     维护窗与睡眠压力调节
    brain_roles.py     脑角色、行动门控、自我/他者模型
    world_boundary.py  个体—世界边界
    runtime.py         组合根
  tests/               契约测试
  contracts/           契约卡
  scripts/verify.py    一键验证
```

## 运行验证

在 `prototype/m1` 目录执行：

```bash
python -m unittest discover -s tests -v
python scripts/verify.py
```

验证脚本会执行：

1. Python 字节码编译；
2. 全部 `unittest` 契约测试；
3. 确定性场景重放；
4. 架构边界静态检查；
5. M1 完成标准检查。

## 最小确定性场景

```python
from fasti_m1.runtime import Runtime

runtime = Runtime()
runtime.inject_world_event("world.event", {"content": "hello", "threat": 0.2})
runtime.advance(3)
runtime.somatic.consume_energy(5, "observe")
runtime.endocrine.trigger("hpa", 0.4, "world_threat")
runtime.advance(7)
print(runtime.snapshot())
```

相同脚本在两个全新 `Runtime` 上产生相同快照。

## M1 完成标准

M1 完成需同时满足：

1. 9 个模块都有内存假实现与契约卡；
2. 每份运行时状态只有一个权威写者；
3. 跨模块交互通过端口协议，世界边界不能引用内部模块；
4. 逻辑时钟支持事件因果、快进、激素衰减和维护窗；
5. 审计观察面只读，不能参与决策；
6. 内分泌通道不输出心理标签；
7. 脑角色实现可以替换，端口契约不变；
8. 单个订阅者故障被隔离并记录；
9. 相同事件序列重放出相同状态轨迹；
10. 全部测试通过，且不触碰冻结代码仓。
