from __future__ import annotations

import unittest

from fasti_m1.brain_roles import BrainRoles
from fasti_m1.runtime import Runtime


class ReplayBrain(BrainRoles):
    def __init__(self, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.seen: list[int] = []

    def handle(self, event) -> None:
        self.seen.append(event.event_id)


class DeterministicRuntimeTests(unittest.TestCase):
    def _run_script(self) -> Runtime:
        runtime = Runtime()
        runtime.inject_world_event("world.event", {"content": "hello", "threat": 0.2})
        runtime.advance(3)
        runtime.somatic.consume_energy(5, "observe")
        runtime.endocrine.trigger("hpa", 0.4, "world_threat")
        runtime.advance(7)
        return runtime

    def test_same_script_produces_same_snapshot(self):
        first = self._run_script()
        second = self._run_script()
        self.assertEqual(first.snapshot(), second.snapshot())

    def test_world_boundary_cannot_call_brain_or_runtime(self):
        runtime = Runtime()
        self.assertFalse(hasattr(runtime.world, "brain"))
        self.assertFalse(hasattr(runtime.world, "runtime"))
        self.assertFalse(hasattr(runtime.world, "inject_world_event"))


if __name__ == "__main__":
    unittest.main()
