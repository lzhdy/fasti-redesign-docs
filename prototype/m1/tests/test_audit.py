from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime


class AuditObserverTests(unittest.TestCase):
    def test_observer_exposes_query_but_no_write_method(self):
        runtime = Runtime()
        self.assertTrue(hasattr(runtime.audit, "query"))
        self.assertFalse(hasattr(runtime.audit, "record"))
        self.assertFalse(hasattr(runtime.audit, "append"))

    def test_query_returns_a_snapshot(self):
        runtime = Runtime()
        runtime.somatic.consume_energy(1, "test")
        first = runtime.audit.query()
        runtime.somatic.consume_energy(1, "test")
        second = runtime.audit.query()

        self.assertGreater(len(second), len(first))
        self.assertIsInstance(first, tuple)
        self.assertGreaterEqual(len(first), 1)


if __name__ == "__main__":
    unittest.main()
