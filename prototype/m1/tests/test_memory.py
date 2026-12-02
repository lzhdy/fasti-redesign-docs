from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime


class MemoryHistoryTests(unittest.TestCase):
    def test_memory_is_accessed_through_port_methods(self):
        runtime = Runtime()
        record = runtime.memory.write("episodic", "met a friend", ("social",))
        recalled = runtime.memory.recall("friend")

        self.assertEqual(recalled[0].record_id, record.record_id)
        self.assertFalse(hasattr(runtime.world, "memory"))
        self.assertFalse(hasattr(runtime.audit, "memory"))

    def test_consolidation_increases_strength(self):
        runtime = Runtime()
        record = runtime.memory.write("semantic", "the sky is blue")
        consolidated = runtime.memory.consolidate()

        self.assertGreater(consolidated[0].strength, record.strength)


if __name__ == "__main__":
    unittest.main()
