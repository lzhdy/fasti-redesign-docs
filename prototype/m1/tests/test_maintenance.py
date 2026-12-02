from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime


class MaintenanceTests(unittest.TestCase):
    def test_high_sleep_pressure_enters_and_completes_maintenance(self):
        runtime = Runtime()
        runtime.somatic.request_change("sleep_pressure", 70.0, "test")
        runtime.maintenance.advance(10)

        self.assertEqual(runtime.maintenance.state, "awake")
        self.assertEqual(runtime.somatic.snapshot().sleep_pressure, 0.0)
        kinds = [event.kind for event in runtime.audit.query()]
        self.assertIn("maintenance.entered", kinds)
        self.assertIn("maintenance.completed", kinds)

    def test_emergency_deferral_accumulates_debt(self):
        runtime = Runtime()
        runtime.maintenance.emergency_defer(3, "emergency")
        runtime.maintenance.emergency_defer(4, "emergency")
        self.assertEqual(runtime.maintenance.debt, 7.0)


if __name__ == "__main__":
    unittest.main()
