from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime
from test_deterministic_replay import ReplayBrain


class BrainRoleTests(unittest.TestCase):
    def test_brain_roles_can_be_replaced_without_rewiring_world(self):
        runtime = Runtime()
        replacement = ReplayBrain(
            runtime.clock,
            runtime.audit_log,
            runtime._publish,
            runtime.somatic,
            runtime.endocrine,
            runtime.memory,
            runtime.motivation,
            runtime.action,
            runtime.self_social,
        )
        runtime.replace_brain(replacement)
        event = runtime.inject_world_event("world.event", {"content": "hello", "threat": 0.0})

        self.assertEqual(replacement.seen, [event.event_id])

    def test_subscriber_failure_is_isolated_and_audited(self):
        runtime = Runtime()

        def failing_handler(event):
            raise RuntimeError("boom")

        runtime.neural.subscribe("world.event", failing_handler)
        runtime.inject_world_event("world.event", {"content": "hello", "threat": 0.0})

        kinds = [event.kind for event in runtime.audit.query()]
        self.assertIn("neural.handler_failed", kinds)
        self.assertIn("memory.written", kinds)

    def test_irreversible_high_risk_action_is_denied(self):
        runtime = Runtime()
        candidate = runtime.action.propose("dangerous", 0.9, False, "test")

        self.assertFalse(runtime.action.authorize(candidate))
        with self.assertRaises(PermissionError):
            runtime.action.execute(candidate)
        self.assertEqual(runtime.world.outputs(), ())

    def test_current_action_is_cleared_when_world_action_fails(self):
        runtime = Runtime()
        candidate = runtime.action.propose("observe", 0.1, True, "test")

        def fail_action(action, payload=None):
            raise RuntimeError("world failed")

        runtime.world.act = fail_action  # type: ignore[method-assign]
        with self.assertRaises(RuntimeError):
            runtime.action.execute(candidate)
        self.assertIsNone(runtime.somatic.snapshot().current_action)


if __name__ == "__main__":
    unittest.main()
