from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Mapping, Protocol, runtime_checkable


@dataclass(frozen=True)
class Event:
    event_id: int
    time: int
    source: str
    target: str
    kind: str
    payload: Mapping[str, Any] = field(default_factory=dict)
    parents: tuple[int, ...] = ()


@dataclass(frozen=True)
class SomaticSnapshot:
    energy: float
    thermal: float
    integrity: float
    fatigue: float
    sleep_pressure: float
    action_schema: frozenset[str]
    current_action: str | None
    reflex_state: str | None


@dataclass(frozen=True)
class EndocrineSnapshot:
    hpa: float
    hpt: float
    social: float


@dataclass(frozen=True)
class MemoryRecord:
    record_id: int
    kind: str
    content: str
    tags: tuple[str, ...]
    created_at: int
    strength: float


@dataclass(frozen=True)
class Goal:
    goal_id: int
    description: str
    status: str = "active"
    progress: float = 0.0
    priority: float = 0.5


@dataclass(frozen=True)
class ActionCandidate:
    action_id: int
    name: str
    risk: float
    reversible: bool
    reason: str


@dataclass(frozen=True)
class SelfSocialSnapshot:
    self_model: Mapping[str, Any]
    other_models: Mapping[str, Mapping[str, Any]]


@runtime_checkable
class AuditSink(Protocol):
    def record(self, event: Event) -> None: ...


@runtime_checkable
class AuditReader(Protocol):
    def query(self) -> tuple[Event, ...]: ...


@runtime_checkable
class WorldPort(Protocol):
    def perceive(self) -> tuple[Event, ...]: ...
    def act(self, action: str, payload: Mapping[str, Any] | None = None) -> Event: ...


@runtime_checkable
class SomaticPort(Protocol):
    def snapshot(self) -> SomaticSnapshot: ...
    def request_change(self, field_name: str, value: float, reason: str) -> Event: ...


@runtime_checkable
class NeuralPort(Protocol):
    def publish(self, event: Event) -> None: ...
    def subscribe(self, kind: str, handler: Any) -> None: ...
    def set_mode(self, mode: str, value: float, reason: str) -> Event: ...


@runtime_checkable
class EndocrinePort(Protocol):
    def trigger(self, channel: str, intensity: float, reason: str) -> Event: ...
    def advance(self, ticks: int) -> None: ...
    def snapshot(self) -> EndocrineSnapshot: ...
    def subscribe(self, handler: Any) -> None: ...


@runtime_checkable
class MemoryPort(Protocol):
    def write(self, kind: str, content: str, tags: tuple[str, ...] = ()) -> MemoryRecord: ...
    def recall(self, query: str, limit: int = 10) -> tuple[MemoryRecord, ...]: ...
    def replay(self, since: int = 0) -> tuple[MemoryRecord, ...]: ...
    def consolidate(self) -> tuple[MemoryRecord, ...]: ...


@runtime_checkable
class MotivationPort(Protocol):
    def propose_interrupt(self, reason: str, urgency: float) -> ActionCandidate | None: ...
    def update_goal(self, goal_id: int, *, progress: float | None = None, status: str | None = None) -> Goal: ...


@runtime_checkable
class ActionPort(Protocol):
    def propose(self, name: str, risk: float, reversible: bool, reason: str) -> ActionCandidate: ...
    def authorize(self, candidate: ActionCandidate) -> bool: ...
    def execute(self, candidate: ActionCandidate) -> Event: ...


@runtime_checkable
class SelfSocialPort(Protocol):
    def update(self, *, self_model: Mapping[str, Any] | None = None, other_id: str | None = None, other_update: Mapping[str, Any] | None = None) -> Event: ...
    def query(self) -> SelfSocialSnapshot: ...
