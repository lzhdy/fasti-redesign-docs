from __future__ import annotations

import compileall
from pathlib import Path
import sys
import unittest


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))


def run_tests() -> bool:
    suite = unittest.defaultTestLoader.discover(str(ROOT / "tests"))
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    return result.wasSuccessful()


def deterministic_replay() -> bool:
    from fasti_m1.runtime import Runtime

    def script() -> Runtime:
        runtime = Runtime()
        runtime.inject_world_event("world.event", {"content": "hello", "threat": 0.2})
        runtime.advance(3)
        runtime.somatic.consume_energy(5, "observe")
        runtime.endocrine.trigger("hpa", 0.4, "world_threat")
        runtime.advance(7)
        return runtime

    return script().snapshot() == script().snapshot()


def architecture_boundaries() -> bool:
    package = ROOT / "fasti_m1"
    world = (package / "world_boundary.py").read_text(encoding="utf-8")
    somatic = (package / "somatic_state.py").read_text(encoding="utf-8")
    audit = (package / "audit.py").read_text(encoding="utf-8")

    forbidden_world = ("from .brain_roles", "from .runtime", "from .somatic_state", "from .memory_history")
    return (
        all(token not in world for token in forbidden_world)
        and "from .brain_roles" not in somatic
        and "from .runtime" not in somatic
        and "from .runtime" not in audit
    )


def contract_cards() -> bool:
    required = {
        "README.md",
        "world-boundary.md",
        "somatic-state.md",
        "neural-plane.md",
        "brain-roles.md",
        "action-gate.md",
        "endocrine-plane.md",
        "memory-history.md",
        "motivation.md",
        "maintenance.md",
        "audit-observer.md",
        "runtime.md",
    }
    actual = {path.name for path in (ROOT / "contracts").glob("*.md")}
    return required.issubset(actual)


def main() -> int:
    checks: list[tuple[str, bool]] = []
    compiled = compileall.compile_dir(str(ROOT / "fasti_m1"), quiet=1)
    compiled = compiled and compileall.compile_dir(str(ROOT / "tests"), quiet=1)
    checks.append(("compileall", compiled))
    checks.append(("unittest", run_tests()))
    checks.append(("deterministic_replay", deterministic_replay()))
    checks.append(("architecture_boundaries", architecture_boundaries()))
    checks.append(("contract_cards", contract_cards()))

    print("\nM1 verification")
    for name, ok in checks:
        print(f"[{'PASS' if ok else 'FAIL'}] {name}")
    return 0 if all(ok for _, ok in checks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
