from __future__ import annotations

from typing import Any, Callable, Mapping

from .contracts import (
    ActionCandidate,
    ActionPort,
    EndocrinePort,
    Event,
    MemoryPort,
    MotivationPort,
    SelfSocialPort,
    SelfSocialSnapshot,
    SomaticPort,
    WorldPort,
)


class ActionGate:
    def __init__(self, clock, audit, publish, world: WorldPort, set_current_action: Callable[[str | None, str], Event]) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._world = world
        self._set_current_action = set_current_action
        self._next_id = 1

    def propose(self, name: str, risk: float, reversible: bool, reason: str) -> ActionCandidate:
        if not 0.0 <= risk <= 1.0:
            raise ValueError("risk must be in [0, 1]")
        candidate = ActionCandidate(
            action_id=self._next_id,
            name=name,
            risk=risk,
            reversible=reversible,
            reason=reason,
        )
        self._next_id += 1
        return candidate

    def authorize(self, candidate: ActionCandidate) -> bool:
        authorized = candidate.risk <= 0.8 or candidate.reversible
        event = self._clock.make_event(
            source="ActionGate",
            target="AuditObserver",
            kind="action.authorization",
            payload={"action_id": candidate.action_id, "authorized": authorized, "risk": candidate.risk},
        )
        self._publish(event)
        return authorized

    def execute(self, candidate: ActionCandidate) -> Event:
        if not self.authorize(candidate):
            raise PermissionError(f"action {candidate.action_id} is not authorized")
        self._set_current_action(candidate.name, f"action_{candidate.action_id}")
        try:
            return self._world.act(candidate.name, {"action_id": candidate.action_id, "reason": candidate.reason})
        finally:
            self._set_current_action(None, f"action_{candidate.action_id}_complete")


class SelfSocialStore:
    def __init__(self, clock, audit, publish) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._self_model: dict[str, Any] = {"capabilities": ["observe", "wait", "sleep"]}
        self._other_models: dict[str, dict[str, Any]] = {}

    def update(
        self,
        *,
        self_model: Mapping[str, Any] | None = None,
        other_id: str | None = None,
        other_update: Mapping[str, Any] | None = None,
    ) -> Event:
        if self_model is not None:
            self._self_model = dict(self_model)
        if other_id is not None and other_update is not None:
            self._other_models[other_id] = dict(other_update)
        event = self._clock.make_event(
            source="SelfSocialStore",
            target="BrainRoles",
            kind="self_social.updated",
            payload={"other_id": other_id, "self_keys": sorted(self._self_model)},
        )
        self._publish(event)
        return event

    def query(self) -> SelfSocialSnapshot:
        return SelfSocialSnapshot(
            self_model=dict(self._self_model),
            other_models={key: dict(value) for key, value in self._other_models.items()},
        )


class BrainRoles:
    def __init__(
        self,
        clock,
        audit,
        publish,
        somatic: SomaticPort,
        endocrine: EndocrinePort,
        memory: MemoryPort,
        motivation: MotivationPort,
        action: ActionPort,
        self_social: SelfSocialPort,
    ) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._somatic = somatic
        self._endocrine = endocrine
        self._memory = memory
        self._motivation = motivation
        self._action = action
        self._self_social = self_social

    def handle(self, event: Event) -> None:
        if event.kind == "world.event":
            self._handle_world_event(event)
        elif event.kind == "somatic.changed":
            self._handle_somatic_change(event)

    def _handle_world_event(self, event: Event) -> None:
        payload = event.payload
        content = str(payload.get("content", ""))
        threat = float(payload.get("threat", 0.0))
        self._memory.write("episodic", content, tags=("world",))
        if threat > 0:
            self._endocrine.trigger("hpa", threat, "world_threat")
            self._motivation.propose_interrupt("world_threat", threat)
        candidate = self._action.propose(
            name="observe",
            risk=0.05,
            reversible=True,
            reason=f"world_event_{event.event_id}",
        )
        try:
            self._action.execute(candidate)
        except PermissionError:
            pass

    def _handle_somatic_change(self, event: Event) -> None:
        field_name = str(event.payload.get("field", ""))
        value = event.payload.get("value")
        current = self._self_social.query().self_model
        updated = dict(current)
        updated[field_name] = value
        self._self_social.update(self_model=updated)
