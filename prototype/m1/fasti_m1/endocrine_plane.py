from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Callable

from .contracts import EndocrinePort, EndocrineSnapshot, Event


@dataclass(frozen=True)
class ChannelSpec:
    baseline: float
    decay_per_tick: float
    maximum: float = 1.0


class EndocrinePlane:
    def __init__(self, clock, audit, publish) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._specs = {
            "hpa": ChannelSpec(baseline=0.1, decay_per_tick=0.98),
            "hpt": ChannelSpec(baseline=0.5, decay_per_tick=0.999),
            "social": ChannelSpec(baseline=0.5, decay_per_tick=0.995),
        }
        self._values = {name: spec.baseline for name, spec in self._specs.items()}
        self._subscribers: list[Callable[[EndocrineSnapshot], None]] = []

    def subscribe(self, handler: Callable[[EndocrineSnapshot], None]) -> None:
        self._subscribers.append(handler)

    def _notify(self) -> None:
        snapshot = self.snapshot()
        for handler in tuple(self._subscribers):
            try:
                handler(snapshot)
            except Exception as exc:
                fault = self._clock.make_event(
                    source="EndocrinePlane",
                    target="AuditObserver",
                    kind="endocrine.subscriber_failed",
                    payload={"handler": getattr(handler, "__name__", repr(handler)), "error": f"{type(exc).__name__}: {exc}"},
                )
                self._publish(fault)

    def trigger(self, channel: str, intensity: float, reason: str) -> Event:
        if channel not in self._specs:
            raise ValueError(f"unknown endocrine channel: {channel}")
        if intensity < 0:
            raise ValueError("intensity must be non-negative")
        spec = self._specs[channel]
        self._values[channel] = min(spec.maximum, self._values[channel] + intensity)
        event = self._clock.make_event(
            source="EndocrinePlane",
            target="BrainRoles",
            kind="endocrine.triggered",
            payload={"channel": channel, "intensity": intensity, "value": self._values[channel], "reason": reason},
        )
        self._publish(event)
        self._notify()
        return event

    def advance(self, ticks: int) -> None:
        if ticks < 0:
            raise ValueError("ticks must be non-negative")
        if ticks == 0:
            return
        for name, spec in self._specs.items():
            self._values[name] = spec.baseline + (self._values[name] - spec.baseline) * (spec.decay_per_tick ** ticks)
        event = self._clock.make_event(
            source="EndocrinePlane",
            target="BrainRoles",
            kind="endocrine.advanced",
            payload={"ticks": ticks, "values": dict(self._values)},
        )
        self._publish(event)
        self._notify()

    def snapshot(self) -> EndocrineSnapshot:
        return EndocrineSnapshot(
            hpa=self._values["hpa"],
            hpt=self._values["hpt"],
            social=self._values["social"],
        )
