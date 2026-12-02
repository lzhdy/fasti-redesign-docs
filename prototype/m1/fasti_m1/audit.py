from __future__ import annotations

from .contracts import AuditReader, AuditSink, Event


class InMemoryAuditLog(AuditSink):
    def __init__(self) -> None:
        self._events: list[Event] = []

    def record(self, event: Event) -> None:
        self._events.append(event)

    def _snapshot(self) -> tuple[Event, ...]:
        return tuple(self._events)


class AuditObserver(AuditReader):
    def __init__(self, log: InMemoryAuditLog) -> None:
        self._log = log

    def query(self) -> tuple[Event, ...]:
        return self._log._snapshot()
