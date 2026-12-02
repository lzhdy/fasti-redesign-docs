from __future__ import annotations

from .audit import AuditObserver, InMemoryAuditLog
from .brain_roles import ActionGate, BrainRoles, SelfSocialStore
from .clock import LogicalClock
from .endocrine_plane import EndocrinePlane
from .maintenance import Maintenance
from .memory_history import MemoryHistory
from .motivation import Motivation
from .neural_plane import NeuralPlane
from .somatic_state import SomaticState
from .world_boundary import WorldBoundary


class Runtime:
    def __init__(self) -> None:
        self.clock = LogicalClock()
        self.audit_log = InMemoryAuditLog()
        self.audit = AuditObserver(self.audit_log)
        self.somatic = SomaticState(self.clock, self.audit_log, self._publish)
        self.neural = NeuralPlane(self.clock, self.audit_log, self.somatic.set_reflex_snapshot)
        self.endocrine = EndocrinePlane(self.clock, self.audit_log, self._publish)
        self.memory = MemoryHistory(self.clock, self.audit_log, self._publish)
        self.motivation = Motivation(self.clock, self.audit_log, self._publish)
        self.world = WorldBoundary(self.clock, self.audit_log)
        self.action = ActionGate(self.clock, self.audit_log, self._publish, self.world, self.somatic.set_current_action)
        self.self_social = SelfSocialStore(self.clock, self.audit_log, self._publish)
        self.brain = BrainRoles(
            self.clock,
            self.audit_log,
            self._publish,
            self.somatic,
            self.endocrine,
            self.memory,
            self.motivation,
            self.action,
            self.self_social,
        )
        self.maintenance = Maintenance(self.clock, self.audit_log, self._publish, self.somatic, self.memory)
        self._subscribe_brain(self.brain)

    def _subscribe_brain(self, brain: BrainRoles) -> None:
        self.neural.subscribe("world.event", brain.handle)
        self.neural.subscribe("somatic.changed", brain.handle)

    def replace_brain(self, brain: BrainRoles) -> None:
        self.neural.unsubscribe("world.event", self.brain.handle)
        self.neural.unsubscribe("somatic.changed", self.brain.handle)
        self.brain = brain
        self._subscribe_brain(brain)

    def _publish(self, event) -> None:
        self.neural.publish(event)

    def inject_world_event(self, kind: str, payload: dict[str, object] | None = None):
        event = self.world.inject(kind, payload)
        self.neural.publish(event)
        return event

    def advance(self, ticks: int) -> None:
        self.clock.advance(ticks)
        self.endocrine.advance(ticks)
        self.maintenance.advance(ticks)

    def snapshot(self) -> dict[str, object]:
        return {
            "time": self.clock.now,
            "sequence": self.clock.sequence,
            "somatic": self.somatic.snapshot(),
            "endocrine": self.endocrine.snapshot(),
            "neural_modes": self.neural.modes(),
            "memory_records": len(self.memory.replay()),
            "maintenance_state": self.maintenance.state,
            "maintenance_debt": self.maintenance.debt,
            "self_social": self.self_social.query(),
            "outputs": self.world.outputs(),
        }
