from __future__ import annotations

from .contracts import ActionCandidate, Event, Goal, MotivationPort


class Motivation:
    def __init__(self, clock, audit, publish) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._goals: dict[int, Goal] = {}
        self._next_goal_id = 1
        self._next_action_id = 1
        self._pressure = 0.0

    def add_pressure(self, amount: float, reason: str) -> Event:
        if amount < 0:
            raise ValueError("pressure amount must be non-negative")
        self._pressure = min(1.0, self._pressure + amount)
        event = self._clock.make_event(
            source="Motivation",
            target="BrainRoles",
            kind="motivation.pressure",
            payload={"amount": amount, "pressure": self._pressure, "reason": reason},
        )
        self._publish(event)
        return event

    def propose_interrupt(self, reason: str, urgency: float) -> ActionCandidate | None:
        if not 0.0 <= urgency <= 1.0:
            raise ValueError("urgency must be in [0, 1]")
        effective = max(urgency, self._pressure)
        if effective < 0.5:
            return None
        candidate = ActionCandidate(
            action_id=self._next_action_id,
            name="attend_internal_signal",
            risk=0.1,
            reversible=True,
            reason=reason,
        )
        self._next_action_id += 1
        self._pressure = max(0.0, self._pressure - 0.2)
        event = self._clock.make_event(
            source="Motivation",
            target="BrainRoles",
            kind="motivation.interrupt",
            payload={"action_id": candidate.action_id, "reason": reason, "urgency": effective},
        )
        self._publish(event)
        return candidate

    def update_goal(self, goal_id: int, *, progress: float | None = None, status: str | None = None) -> Goal:
        goal = self._goals[goal_id]
        new_goal = Goal(
            goal_id=goal.goal_id,
            description=goal.description,
            status=goal.status if status is None else status,
            progress=goal.progress if progress is None else progress,
            priority=goal.priority,
        )
        self._goals[goal_id] = new_goal
        event = self._clock.make_event(
            source="Motivation",
            target="BrainRoles",
            kind="motivation.goal_updated",
            payload={"goal_id": goal_id, "progress": new_goal.progress, "status": new_goal.status},
        )
        self._publish(event)
        return new_goal

    def create_goal(self, description: str, priority: float = 0.5) -> Goal:
        goal = Goal(goal_id=self._next_goal_id, description=description, priority=priority)
        self._next_goal_id += 1
        self._goals[goal.goal_id] = goal
        event = self._clock.make_event(
            source="Motivation",
            target="BrainRoles",
            kind="motivation.goal_created",
            payload={"goal_id": goal.goal_id, "description": description, "priority": priority},
        )
        self._publish(event)
        return goal
