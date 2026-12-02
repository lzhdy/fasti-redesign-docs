from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime


class SomaticStateTests(unittest.TestCase):
    def test_snapshot_is_immutable_and_change_goes_through_writer(self):
        runtime = Runtime()
        before = runtime.somatic.snapshot()
        runtime.somatic.consume_energy(10, "test_action")
        after = runtime.somatic.snapshot()

        self.assertEqual(before.energy, 100.0)
        self.assertEqual(after.energy, 90.0)
        with self.assertRaises(AttributeError):
            after.energy = 1.0  # type: ignore[misc]

    def test_invalid_field_and_range_are_rejected(self):
        runtime = Runtime()
        with self.assertRaises(ValueError):
            runtime.somatic.request_change("water", 50.0, "invalid")
        with self.assertRaises(ValueError):
            runtime.somatic.request_change("energy", 101.0, "invalid")

    def test_world_boundary_has_no_somatic_reference(self):
        runtime = Runtime()
        self.assertFalse(hasattr(runtime.world, "somatic"))
        self.assertFalse(hasattr(runtime.world, "brain"))
        self.assertFalse(hasattr(runtime.world, "memory"))


if __name__ == "__main__":
    unittest.main()
