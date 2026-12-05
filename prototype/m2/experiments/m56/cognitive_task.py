"""认知任务生命周期 + 留痕账本 —— 按 `docs/M56.1-SIDECAR-CONTRACT-2026-12-06.md` §4 实现。

内核现状（已核实 `l6_outbound.rs:838-862`）：**已拒绝**三种旧结果 ——
``Expired`` / ``FingerprintMismatch`` / ``ModelVersionMismatch``。
**真正缺的：过期后没有重新评估路径**，只丢弃并继续签发（M48.5 实测签发不停）。

本模块补的是**实验期**的重新评估路径（不改内核）：

1. 记录状态版本：快照指纹 + 模型版本 + 上下文指纹 + 采样参数 + 请求指纹。
2. 进程外运行（快速层不阻塞）。
3. 响应返回 → 先校验请求是否仍在、快照指纹、模型版本、上下文指纹。
4. 有效 → 进门控与提交流程。
5. 过期 / 失配 → **重新评估**：不直接接受旧结果；判断当前状态能否由新请求覆盖，
   必要时重建上下文；旧结果留痕为 ``Expired`` / ``Mismatch``，**不进稳定层**。
6. 提交结果回写经验系统。

确定性两条（M56.1 §4.3，与 M50 已定一致）：
* 内核确定性 —— 相同状态与事件产生相同结果。
* 认知留痕可重放 —— 重放使用**原始响应**，不重新采样。
"""

from __future__ import annotations

import json
import os
import time
from dataclasses import dataclass, field, asdict
from typing import Any, Callable

# 与内核 l6_outbound 处置对齐的封闭集合；本模块额外提供「重新评估」出口。
DISPOSITIONS = (
    "Valid",
    "Expired",
    "SnapshotMismatch",
    "ModelVersionMismatch",
    "ContextMismatch",
    "RequestGone",
)
REASSESS_ACTIONS = ("Accept", "RebuildContext", "Discard")


class LedgerError(Exception):
    pass


@dataclass
class StateVersion:
    """认知任务发起时的状态版本（生命周期第 1 步）。"""

    snapshot_fingerprint: str
    model_version: str
    context_fingerprint: str
    sampling_params: dict[str, Any]
    request_fingerprint: str

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


@dataclass
class CognitiveTask:
    """一次认知任务。``state_version`` 在发起时冻结，响应返回后用于校验。"""

    task_id: int
    created_ns: int
    deadline_ns: int
    state_version: StateVersion
    prompt_messages: list[dict[str, str]] = field(default_factory=list)
    status: str = "Pending"  # Pending | Completed | Expired | Mismatch
    response: dict[str, Any] | None = None
    disposition: str | None = None
    reassess_action: str | None = None
    history: list[dict[str, Any]] = field(default_factory=list)

    def to_dict(self) -> dict[str, Any]:
        data = asdict(self)
        data["state_version"] = self.state_version.to_dict()
        return data


@dataclass
class ValidationOutcome:
    disposition: str
    detail: str
    reassess_action: str | None = None

    def __post_init__(self) -> None:
        if self.disposition not in DISPOSITIONS:
            raise LedgerError(f"disposition 必须属于 {DISPOSITIONS}")
        if self.reassess_action is not None and self.reassess_action not in REASSESS_ACTIONS:
            raise LedgerError(f"reassess_action 必须属于 {REASSESS_ACTIONS}")


class TaskLedger:
    """认知任务账本 + 留痕（JSONL 追加，可重放）。

    ``append_path`` 为 ``None`` 时纯内存；非空时每次状态变更追加一行。
    **实验期不写仓库内文件** —— 落点必须由调用方给到仓库外（如 ``/tmp``），
    以遵守 M39「不新增第 4 个主状态文件」。
    """

    def __init__(self, append_path: str | None = None) -> None:
        self.append_path = append_path
        self.tasks: dict[int, CognitiveTask] = {}
        self.records: list[dict[str, Any]] = []
        self._next_id = 1

    # --- 发起 ---
    def issue(
        self,
        state_version: StateVersion,
        prompt_messages: list[dict[str, str]],
        ttl_ms: int = 10_000,
        now_ns: int | None = None,
    ) -> CognitiveTask:
        now = now_ns if now_ns is not None else time.time_ns()
        task = CognitiveTask(
            task_id=self._next_id,
            created_ns=now,
            deadline_ns=now + ttl_ms * 1_000_000,
            state_version=state_version,
            prompt_messages=prompt_messages,
        )
        self._next_id += 1
        self.tasks[task.task_id] = task
        self._record("issue", task, {"ttl_ms": ttl_ms})
        return task

    # --- 校验：生命周期第 3 步 ---
    def validate(
        self,
        task_id: int,
        current: StateVersion,
        now_ns: int | None = None,
    ) -> ValidationOutcome:
        """响应返回后校验。**过期 / 失配不直接丢弃** —— 给出重新评估动作。

        这正是内核当前缺的那条路径（内核只拒绝并继续签发）。
        """
        now = now_ns if now_ns is not None else time.time_ns()
        task = self.tasks.get(task_id)
        if task is None or task.status != "Pending":
            outcome = ValidationOutcome("RequestGone", f"task_id={task_id} 不在 pending")
            self._record("validate", task, outcome.__dict__)
            return outcome

        issued = task.state_version
        if now > task.deadline_ns:
            outcome = ValidationOutcome(
                "Expired",
                f"超过 deadline（超 {(now - task.deadline_ns) / 1e6:.0f} ms）",
                reassess_action="RebuildContext",
            )
        elif current.snapshot_fingerprint != issued.snapshot_fingerprint:
            outcome = ValidationOutcome(
                "SnapshotMismatch",
                "快照指纹已变",
                reassess_action="RebuildContext",
            )
        elif current.model_version != issued.model_version:
            outcome = ValidationOutcome(
                "ModelVersionMismatch",
                f"{issued.model_version} -> {current.model_version}",
                reassess_action="Discard",
            )
        elif current.context_fingerprint != issued.context_fingerprint:
            outcome = ValidationOutcome(
                "ContextMismatch",
                "上下文指纹已变",
                reassess_action="RebuildContext",
            )
        else:
            outcome = ValidationOutcome("Valid", "状态版本一致", reassess_action="Accept")

        task.disposition = outcome.disposition
        task.reassess_action = outcome.reassess_action
        if outcome.disposition == "Valid":
            task.status = "Completed"
        elif outcome.disposition == "Expired":
            task.status = "Expired"
        else:
            task.status = "Mismatch"
        self._record("validate", task, outcome.__dict__)
        return outcome

    # --- 提交：生命周期第 4 步 ---
    def commit(self, task_id: int, response: dict[str, Any]) -> None:
        """仅 ``Valid`` 任务可提交进稳定层。"""
        task = self.tasks.get(task_id)
        if task is None:
            raise LedgerError(f"task_id={task_id} 不存在")
        if task.disposition != "Valid":
            raise LedgerError(
                f"task_id={task_id} 处置为 {task.disposition}，**不得进稳定层**"
            )
        task.response = response
        self._record("commit", task, {"response_sha256": response.get("response_sha256")})

    # --- 过期结果留痕：生命周期第 5 步 ---
    def archive_stale(self, task_id: int) -> None:
        """旧结果留痕但**不进稳定层**（M56.1 §4.2 第 5 步）。"""
        task = self.tasks.get(task_id)
        if task is None:
            raise LedgerError(f"task_id={task_id} 不存在")
        if task.disposition == "Valid":
            raise LedgerError("Valid 任务不应走 archive_stale")
        self._record("archive_stale", task, {"disposition": task.disposition})

    # --- 自描述上界 ---
    def describe_bounds(self) -> dict[str, Any]:
        by_status: dict[str, int] = {}
        for task in self.tasks.values():
            by_status[task.status] = by_status.get(task.status, 0) + 1
        return {
            "tasks_total": len(self.tasks),
            "by_status": by_status,
            "records_len": len(self.records),
        }

    def snapshot(self) -> dict[str, Any]:
        return {
            "bounds": self.describe_bounds(),
            "tasks": [t.to_dict() for t in self.tasks.values()],
            "records": list(self.records),
        }

    # --- 重放：确定性第二条 ---
    @staticmethod
    def replay_from_records(records: list[dict[str, Any]]) -> list[dict[str, Any]]:
        """从留痕重放。**使用原始响应，不重新采样**（M56.1 §4.3）。"""
        replayed = []
        for record in records:
            if record.get("event") != "commit":
                continue
            replayed.append(
                {
                    "task_id": record.get("task_id"),
                    "response": record.get("payload", {}).get("response_sha256"),
                    "note": "重放使用留痕原始响应，不重新采样",
                }
            )
        return replayed

    # --- 内部 ---
    def _record(self, event: str, task: CognitiveTask | None, payload: dict[str, Any]) -> None:
        record = {
            "event": event,
            "task_id": task.task_id if task else None,
            "at_ns": time.time_ns(),
            "payload": payload,
        }
        self.records.append(record)
        if self.append_path:
            # 追加写；仓库外落点由调用方保证（M39：不新增第 4 主状态文件）。
            directory = os.path.dirname(self.append_path)
            if directory:
                os.makedirs(directory, exist_ok=True)
            with open(self.append_path, "a", encoding="utf-8") as handle:
                handle.write(json.dumps(record, ensure_ascii=False) + "\n")


def build_state_version(
    snapshot: dict[str, Any],
    model_version: str,
    context_block: str,
    sampling_params: dict[str, Any],
    request_fingerprint: str,
) -> StateVersion:
    """从快照 / 上下文 / 参数构造状态版本（生命周期第 1 步）。"""
    import hashlib

    def digest(obj: Any) -> str:
        if isinstance(obj, str):
            payload = obj
        else:
            payload = json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
        return hashlib.sha256(payload.encode("utf-8")).hexdigest()

    return StateVersion(
        snapshot_fingerprint=digest(snapshot),
        model_version=model_version,
        context_fingerprint=digest(context_block),
        sampling_params=sampling_params,
        request_fingerprint=request_fingerprint,
    )


def reassess(
    outcome: ValidationOutcome,
    rebuild: Callable[[], str] | None = None,
) -> dict[str, Any]:
    """重新评估出口（M56.1 §4.2 第 5 步）。

    * ``Accept`` —— 状态未变，结果可提交。
    * ``RebuildContext`` —— 状态已变，重建上下文后**重发新请求**；旧结果留痕不进稳定层。
    * ``Discard`` —— 模型版本已变，旧结果作废。
    """
    if outcome.disposition == "Valid":
        return {"action": "Accept", "context": None}
    if outcome.reassess_action == "RebuildContext" and rebuild is not None:
        return {"action": "RebuildContext", "context": rebuild()}
    return {"action": outcome.reassess_action or "Discard", "context": None}
