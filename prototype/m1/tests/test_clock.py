from __future__ import annotations

import unittest

from fasti_m1.clock import LogicalClock


class LogicalClockTests(unittest.TestCase):
    def test_advance_and_event_ids_are_deterministic(self):
        clock = LogicalClock()
        first = clock.make_event("A", "B", "test", {"x": 1})
        clock.advance(5)
        second = clock.make_event("B", "C", "test", parents=(first.event_id,))

        self.assertEqual(first.event_id, 1)
        self.assertEqual(first.time, 0)
        self.assertEqual(second.event_id, 2)
        self.assertEqual(second.time, 5)
        self.assertEqual(second.parents, (1,))

    def test_negative_advance_is_rejected(self):
        with self.assertRaises(ValueError):
            LogicalClock().advance(-1)


if __name__ == "__main__":
    unittest.main()
