from __future__ import annotations

from pathlib import Path
import unittest


class ArchitectureBoundaryTests(unittest.TestCase):
    def _source(self, name: str) -> str:
        root = Path(__file__).resolve().parents[1] / "fasti_m1"
        return (root / name).read_text(encoding="utf-8")

    def test_world_boundary_does_not_import_internal_modules(self):
        source = self._source("world_boundary.py")
        for forbidden in ("brain_roles", "runtime", "somatic_state", "memory_history"):
            self.assertNotIn(f"from .{forbidden}", source)
            self.assertNotIn(f"import .{forbidden}", source)

    def test_somatic_state_does_not_import_brain_or_runtime(self):
        source = self._source("somatic_state.py")
        self.assertNotIn("from .brain_roles", source)
        self.assertNotIn("from .runtime", source)

    def test_audit_log_does_not_import_runtime(self):
        source = self._source("audit.py")
        self.assertNotIn("from .runtime", source)


if __name__ == "__main__":
    unittest.main()
