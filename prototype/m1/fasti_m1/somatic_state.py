from __future__ import annotations

from typing import Callable

from .contracts import Event, SomaticPort, SomaticSnapshot


_NUMERIC_FIELDS = {
    "energy": (0.0, 100.0),
    "thermal": (0.0, 100.0),
    "integrity": (0.0, 1.0),
    "fatigue": (0.0, 100.0),
    "sleep_pressure": (0.0, 100.0),
}


class SomaticState:
    def __init__(self, clock, audit, emit: Callable[[Event], None]) -> None:
        self._clock = clock
        self._audit = audit
        self._emit = emit
        self._energy = 100.0
        self._thermal = 0.0
        self._integrity = 1.0
        self._fatigue = 0.0
        self._sleep_pressure = 0.0
        self._action_schema: frozenset[str] = frozenset({"observe", "wait", "sleep"})
        self._current_action: str | None = None
        self._reflex_state: str | None = None

    def snapshot(self) -> SomaticSnapshot:
        return SomaticSnapshot(
            energy=self._energy,
            thermal=self._thermal,
            integrity=self._integrity,
            fatigue=self._fatigue,
            sleep_pressure=self._sleep_pressure,
            action_schema=self._action_schema,
            current_action=self._current_action,
            reflex_state=self._reflex_state,
        )

    def request_change(self, field_name: str, value: float, reason: str) -> Event:
        if field_name not in _NUMERIC_FIELDS:
            raise ValueError(f"unsupported somatic field: {field_name}")
        low, high = _NUMERIC_FIELDS[field_name]
        if not low <= value <= high:
            raise ValueError(f"{field_name} out of range: {value}")
        setattr(self, f"_{field_name}", float(value))
        event = self._clock.make_event(
            source="SomaticState",
            target="NeuralPlane",
            kind="somatic.changed",
            payload={"field": field_name, "value": value, "reason": reason},
        )
        self._emit(event)
        return event

    def consume_energy(self, amount: float, reason: str) -> Event:
        return self.request_change("energy", self._energy - amount, reason)

    def rest(self, amount: float, reason: str = "rest") -> Event:
        return self.request_change("energy", self._energy + amount, reason)

    def add_fatigue(self, amount: float, reason: str = "cognitive_load") -> Event:
        return self.request_change("fatigue", self._fatigue + amount, reason)

    def add_sleep_pressure(self, amount: float, reason: str = "wakefulness") -> Event:
        return self.request_change("sleep_pressure", self._sleep_pressure + amount, reason)

    def register_damage(self, amount: float, reason: str) -> Event:
        return self.request_change("integrity", self._integrity - amount, reason)

    def set_action_schema(self, actions: set[str], reason: str) -> Event:
        self._action_schema = frozenset(actions)
        event = self._clock.make_event(
            source="SomaticState",
            target="NeuralPlane",
            kind="somatic.action_schema",
            payload={"actions": sorted(self._action_schema), "reason": reason},
        )
        self._emit(event)
        return event

    def set_current_action(self, action: str | None, reason: str) -> Event:
        self._current_action = action
        event = self._clock.make_event(
            source="SomaticState",
            target="NeuralPlane",
            kind="somatic.current_action",
            payload={"action": action, "reason": reason},
        )
        self._emit(event)
        return event

    def set_reflex_snapshot(self, state: str | None, reason: str) -> Event:
        self._reflex_state = state
        event = self._clock.make_event(
            source="SomaticState",
            target="NeuralPlane",
            kind="somatic.reflex_snapshot",
            payload={"state": state, "reason": reason},
        )
        self._emit(event)
        return event
