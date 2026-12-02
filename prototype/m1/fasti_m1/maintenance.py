from __future__ import annotations

from .contracts import Event, MemoryPort, SomaticPort


class Maintenance:
    def __init__(self, clock, audit, publish, somatic: SomaticPort, memory: MemoryPort) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._somatic = somatic
        self._memory = memory
        self._state = "awake"
        self._debt = 0.0
        self._maintenance_ticks = 0
        self._threshold = 60.0
        self._duration = 10

    @property
    def state(self) -> str:
        return self._state

    @property
    def debt(self) -> float:
        return self._debt

    def advance(self, ticks: int) -> None:
        if ticks < 0:
            raise ValueError("ticks must be non-negative")
        snapshot = self._somatic.snapshot()
        if self._state == "awake" and snapshot.sleep_pressure >= self._threshold:
            self._enter_maintenance("sleep_pressure_threshold")
        if self._state == "maintenance":
            self._maintenance_ticks += ticks
            if self._maintenance_ticks >= self._duration:
                self._complete_maintenance()

    def _enter_maintenance(self, reason: str) -> None:
        self._state = "maintenance"
        self._maintenance_ticks = 0
        event = self._clock.make_event(
            source="Maintenance",
            target="NeuralPlane",
            kind="maintenance.entered",
            payload={"reason": reason},
        )
        self._publish(event)

    def _complete_maintenance(self) -> None:
        consolidated = self._memory.consolidate()
        self._somatic.request_change("sleep_pressure", 0.0, "maintenance_complete")
        self._state = "awake"
        event = self._clock.make_event(
            source="Maintenance",
            target="NeuralPlane",
            kind="maintenance.completed",
            payload={"consolidated": [r.record_id for r in consolidated]},
        )
        self._publish(event)

    def emergency_defer(self, ticks: int, reason: str) -> Event:
        if ticks < 0:
            raise ValueError("ticks must be non-negative")
        self._debt += ticks
        event = self._clock.make_event(
            source="Maintenance",
            target="AuditObserver",
            kind="maintenance.deferred",
            payload={"ticks": ticks, "debt": self._debt, "reason": reason},
        )
        self._publish(event)
        return event
