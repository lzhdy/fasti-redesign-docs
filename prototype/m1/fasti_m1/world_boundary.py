from __future__ import annotations

from collections import deque
from typing import Any, Mapping

from .contracts import Event, WorldPort


class WorldBoundary:
    def __init__(self, clock, audit) -> None:
        self._clock = clock
        self._audit = audit
        self._inputs: deque[Event] = deque()
        self._outputs: list[Event] = []

    def inject(self, kind: str, payload: Mapping[str, Any] | None = None) -> Event:
        event = self._clock.make_event(
            source="World",
            target="NeuralPlane",
            kind=kind,
            payload={} if payload is None else dict(payload),
        )
        self._inputs.append(event)
        return event

    def perceive(self) -> tuple[Event, ...]:
        events = tuple(self._inputs)
        self._inputs.clear()
        return events

    def act(self, action: str, payload: Mapping[str, Any] | None = None) -> Event:
        event = self._clock.make_event(
            source="WorldBoundary",
            target="World",
            kind="world.action",
            payload={"action": action, "data": {} if payload is None else dict(payload)},
        )
        self._outputs.append(event)
        self._audit.record(event)
        return event

    def outputs(self) -> tuple[Event, ...]:
        return tuple(self._outputs)
