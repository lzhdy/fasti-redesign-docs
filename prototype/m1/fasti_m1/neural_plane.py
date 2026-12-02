from __future__ import annotations

from typing import Any, Callable

from .contracts import Event, NeuralPort


class NeuralPlane:
    def __init__(self, clock, audit, write_reflex_snapshot: Callable[[str | None, str], Event]) -> None:
        self._clock = clock
        self._audit = audit
        self._write_reflex_snapshot = write_reflex_snapshot
        self._subscribers: dict[str, list[Callable[[Event], None]]] = {}
        self._modes = {
            "dopamine": 0.5,
            "serotonin": 0.5,
            "norepinephrine": 0.5,
            "acetylcholine": 0.5,
        }

    def publish(self, event: Event) -> None:
        self._audit.record(event)
        for handler in tuple(self._subscribers.get(event.kind, ())):
            try:
                handler(event)
            except Exception as exc:  # fault isolation is part of the M1 contract
                fault = self._clock.make_event(
                    source="NeuralPlane",
                    target="AuditObserver",
                    kind="neural.handler_failed",
                    payload={
                        "original_event": event.event_id,
                        "handler": getattr(handler, "__name__", repr(handler)),
                        "error": f"{type(exc).__name__}: {exc}",
                    },
                    parents=(event.event_id,),
                )
                self._audit.record(fault)

    def subscribe(self, kind: str, handler: Callable[[Event], None]) -> None:
        self._subscribers.setdefault(kind, []).append(handler)

    def unsubscribe(self, kind: str, handler: Callable[[Event], None]) -> None:
        handlers = self._subscribers.get(kind, [])
        if handler in handlers:
            handlers.remove(handler)

    def set_mode(self, mode: str, value: float, reason: str) -> Event:
        if mode not in self._modes:
            raise ValueError(f"unknown neuromodulator: {mode}")
        if not 0.0 <= value <= 1.0:
            raise ValueError("mode value must be in [0, 1]")
        self._modes[mode] = float(value)
        event = self._clock.make_event(
            source="NeuralPlane",
            target="BrainRoles",
            kind="neural.mode",
            payload={"mode": mode, "value": value, "reason": reason},
        )
        self.publish(event)
        return event

    def trigger_reflex(self, state: str, reason: str) -> Event:
        self._write_reflex_snapshot(state, reason)
        event = self._clock.make_event(
            source="NeuralPlane",
            target="BrainRoles",
            kind="neural.reflex",
            payload={"state": state, "reason": reason},
        )
        self.publish(event)
        return event

    def modes(self) -> dict[str, float]:
        return dict(self._modes)
