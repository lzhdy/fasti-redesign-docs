# M1 契约卡索引

M1 契约卡只描述 `prototype/m1` 的内存假实现，不替代总纲正本。所有跨模块交互以 `fasti_m1/contracts.py` 中的端口协议为准。

| 契约卡 | 权威写者 | 主要端口 | 对应测试 |
| --- | --- | --- | --- |
| [世界边界层](world-boundary.md) | `WorldBoundary` | `WorldPort` | `test_somatic_state.py`、`test_deterministic_replay.py` |
| [躯体状态面](somatic-state.md) | `SomaticState` | `SomaticPort` | `test_somatic_state.py` |
| [神经平面](neural-plane.md) | `NeuralPlane` | `NeuralPort` | `test_brain_roles.py` |
| [脑角色层](brain-roles.md) | `BrainRoles`、`SelfSocialStore` | `SelfSocialPort` | `test_brain_roles.py` |
| [行动门控](action-gate.md) | `ActionGate` | `ActionPort` | `test_brain_roles.py` |
| [内分泌平面](endocrine-plane.md) | `EndocrinePlane` | `EndocrinePort` | `test_endocrine_plane.py` |
| [记忆与历史层](memory-history.md) | `MemoryHistory` | `MemoryPort` | `test_memory.py` |
| [动机与目标层](motivation.md) | `Motivation` | `MotivationPort` | `test_deterministic_replay.py` |
| [维护与睡眠层](maintenance.md) | `Maintenance` | `SomaticPort`、`MemoryPort` | `test_maintenance.py` |
| [审计观察面](audit-observer.md) | `InMemoryAuditLog` | `AuditSink`、`AuditReader` | `test_audit.py` |
| [组合根](runtime.md) | `Runtime` | 显式装配 | 全部测试 |

共同约束：单一写者、端口隔离、逻辑时钟、确定性事件序号、只读审计、故障隔离、内存假实现、无外部依赖。
