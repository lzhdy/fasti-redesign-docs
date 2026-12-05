#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

SOAK_DURATION_SEC="${SOAK_DURATION_SEC:-1800}"
SOAK_TICK_MS="${SOAK_TICK_MS:-100}"
SOAK_RESTART_SEC="${SOAK_RESTART_SEC:-300}"
SOAK_DECISION_MS="${SOAK_DECISION_MS:-1000}"
SOAK_GOAL_COOLDOWN_SEC="${SOAK_GOAL_COOLDOWN_SEC:-45}"
SOAK_PROGRESS_SEC="${SOAK_PROGRESS_SEC:-60}"
SOAK_TICK_COUNT="$((SOAK_DURATION_SEC * 1000 / SOAK_TICK_MS))"
ARTIFACT_DIR="${SOAK_ARTIFACT_DIR:-target/soak-artifacts/soak-${GITHUB_SHA:-local}}"

mkdir -p "$ARTIFACT_DIR/state-realtime" "$ARTIFACT_DIR/state-deterministic"

REALTIME_JSON="$ARTIFACT_DIR/soak-realtime.json"
REALTIME_ERR="$ARTIFACT_DIR/soak-realtime.stderr.log"
DETERMINISTIC_JSON="$ARTIFACT_DIR/soak-deterministic.json"
DETERMINISTIC_ERR="$ARTIFACT_DIR/soak-deterministic.stderr.log"

REALTIME_CMD=(
  cargo run --release -p fasti-autonomy --
  --state-dir "$ARTIFACT_DIR/state-realtime"
  --duration-sec "$SOAK_DURATION_SEC"
  --tick-ms "$SOAK_TICK_MS"
  --restart-sec "$SOAK_RESTART_SEC"
  --decision-ms "$SOAK_DECISION_MS"
  --goal-cooldown-sec "$SOAK_GOAL_COOLDOWN_SEC"
  --progress-sec "$SOAK_PROGRESS_SEC"
)

DETERMINISTIC_CMD=(
  cargo run --release -p fasti-autonomy --
  --state-dir "$ARTIFACT_DIR/state-deterministic"
  --ticks "$SOAK_TICK_COUNT"
  --tick-ms "$SOAK_TICK_MS"
  --restart-sec "$SOAK_RESTART_SEC"
  --decision-ms "$SOAK_DECISION_MS"
  --goal-cooldown-sec "$SOAK_GOAL_COOLDOWN_SEC"
  --progress-sec "$SOAK_PROGRESS_SEC"
)

echo "SOAK: realtime run for ${SOAK_DURATION_SEC}s (${SOAK_TICK_COUNT} logical ticks)"
"${REALTIME_CMD[@]}" >"$REALTIME_JSON" 2>"$REALTIME_ERR"

echo "SOAK: deterministic replay for ${SOAK_TICK_COUNT} ticks"
"${DETERMINISTIC_CMD[@]}" >"$DETERMINISTIC_JSON" 2>"$DETERMINISTIC_ERR"

ARTIFACT_DIR="$ARTIFACT_DIR" \
SOAK_DURATION_SEC="$SOAK_DURATION_SEC" \
SOAK_TICK_MS="$SOAK_TICK_MS" \
SOAK_RESTART_SEC="$SOAK_RESTART_SEC" \
SOAK_DECISION_MS="$SOAK_DECISION_MS" \
SOAK_GOAL_COOLDOWN_SEC="$SOAK_GOAL_COOLDOWN_SEC" \
SOAK_PROGRESS_SEC="$SOAK_PROGRESS_SEC" \
SOAK_TICK_COUNT="$SOAK_TICK_COUNT" \
REALTIME_JSON="$REALTIME_JSON" \
DETERMINISTIC_JSON="$DETERMINISTIC_JSON" \
REALTIME_CMD="${REALTIME_CMD[*]}" \
DETERMINISTIC_CMD="${DETERMINISTIC_CMD[*]}" \
python3 - <<'PY'
import hashlib
import json
import os
import platform
import subprocess
from datetime import datetime, timezone
from pathlib import Path

artifact_dir = Path(os.environ["ARTIFACT_DIR"])
realtime_path = Path(os.environ["REALTIME_JSON"])
deterministic_path = Path(os.environ["DETERMINISTIC_JSON"])
realtime = json.loads(realtime_path.read_text(encoding="utf-8"))
deterministic = json.loads(deterministic_path.read_text(encoding="utf-8"))

expected_ticks = int(os.environ["SOAK_TICK_COUNT"])
# M39.6：资源上界由报告自描述（bound_* 字段），脚本只做显式复核，避免常量双份漂移。
BOUND_PAIRS = [
    ("max_queue_len", "bound_queue_len"),
    ("max_output_len", "bound_output_len"),
    ("max_audit_len", "bound_audit_len"),
    ("max_goal_len", "bound_goal_len"),
    ("max_memory_len", "bound_memory_len"),
    ("max_learning_entries", "bound_learning_entries"),
    ("max_rss_kb", "bound_rss_kb"),
    ("max_state_bytes", "bound_state_bytes"),
    ("max_learning_journal_lines", "bound_learning_journal_lines"),
]
for name, report in (("realtime", realtime), ("deterministic", deterministic)):
    assert report["passed"] is True, (name, report)
    assert report["ticks"] == expected_ticks, (name, report["ticks"], expected_ticks)
    assert report["lost_goals"] == 0, (name, report)
    assert report["duplicate_completions"] == 0, (name, report)
    assert report["completed_goals"] > 0, (name, report)
    assert report["self_model_faults"] == 0, (name, report)
    assert report["other_model_faults"] == 0, (name, report)
    assert report["social_mirror_faults"] == 0, (name, report)
    assert report["audit_faults"] == 0, (name, report)
    assert report["goal_store_failures"] == 0, (name, report)
    assert report["learning_store_failures"] == 0, (name, report)
    assert report["memory_write_failures"] == 0, (name, report)
    assert report["decision_safety_denied"] == 0, (name, report)
    assert (
        report["max_progress_gap_ticks"] <= report["max_allowed_progress_gap_ticks"]
    ), (name, report)
    assert report["trace_hash"] != 0, (name, report)
    for field, bound_field in BOUND_PAIRS:
        assert report[field] <= report[bound_field], (
            name,
            field,
            report[field],
            report[bound_field],
        )
    assert report["max_compaction_failures"] == 0, (name, report)
    assert report["learning_at_hard_bound"] is False, (name, report)
    # M45.3：报告自描述本次生效配置，脚本显式复核与 SOAK_* 环境一致。
    config = report["config"]
    assert config["tick_ms"] == int(os.environ["SOAK_TICK_MS"]), (name, config)
    assert config["restart_ms"] == int(os.environ["SOAK_RESTART_SEC"]) * 1000, (name, config)
    assert config["decision_ms"] == int(os.environ["SOAK_DECISION_MS"]), (name, config)
    assert (
        config["goal_cooldown_ms"] == int(os.environ["SOAK_GOAL_COOLDOWN_SEC"]) * 1000
    ), (name, config)
    assert config["progress_ms"] == int(os.environ["SOAK_PROGRESS_SEC"]) * 1000, (name, config)
    assert config["seed"] == 42, (name, config)
    assert config["bus_capacity"] == 256, (name, config)
    assert config["audit_capacity"] == 8192, (name, config)
    assert config["memory_capacity"] == 4096, (name, config)
    assert config["require_completion"] is True, (name, config)
    assert config["state_dir"].endswith("state-" + name), (name, config)
    if name == "realtime":
        assert config["duration_ms"] == int(os.environ["SOAK_DURATION_SEC"]) * 1000, (name, config)

semantic_fields = [
    "ticks",
    "logical_duration_ms",
    "restarts",
    "world_events",
    "decisions",
    "sandbox_actions",
    "sandbox_action_failures",
    "learning_updates",
    "goal_proposals",
    "goal_transitions",
    "accepted_goals",
    "idle_exploration_goals",
    "internal_drive_goals",
    "completed_goals",
    "abandoned_goals",
    "completed_transitions",
    "duplicate_completions",
    "lost_goals",
    "max_queue_len",
    "max_output_len",
    "max_audit_len",
    "max_goal_len",
    "max_memory_len",
    "max_learning_entries",
    "max_learning_journal_lines",
    "max_compaction_failures",
    "learning_at_hard_bound",
    "bound_queue_len",
    "bound_output_len",
    "bound_audit_len",
    "bound_goal_len",
    "bound_memory_len",
    "bound_learning_entries",
    "bound_rss_kb",
    "bound_state_bytes",
    "bound_learning_journal_lines",
    "attention_sleeps",
    "decision_safety_denied",
    "audit_faults",
    "self_model_faults",
    "other_model_faults",
    "social_mirror_faults",
    "last_progress_tick",
    "max_progress_gap_ticks",
    "progress_windows",
    "stalled_windows",
    "final_zones",
    "trace_hash",
    "passed",
]
mismatches = {
    field: (realtime.get(field), deterministic.get(field))
    for field in semantic_fields
    if realtime.get(field) != deterministic.get(field)
}
assert not mismatches, mismatches

def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()

def command_output(args: list[str]) -> str:
    return subprocess.run(args, check=True, text=True, capture_output=True).stdout.strip()

git_commit = os.environ.get("GITHUB_SHA")
if not git_commit:
    try:
        git_commit = command_output(["git", "rev-parse", "HEAD"])
    except (OSError, subprocess.CalledProcessError):
        git_commit = "unknown"

manifest = {
    "created_at_utc": datetime.now(timezone.utc).isoformat(),
    "git_commit": git_commit,
    "duration_sec": int(os.environ["SOAK_DURATION_SEC"]),
    "tick_ms": int(os.environ["SOAK_TICK_MS"]),
    "tick_count": expected_ticks,
    "commands": {
        "realtime": os.environ["REALTIME_CMD"],
        "deterministic": os.environ["DETERMINISTIC_CMD"],
    },
    "environment": {
        "runner_os": os.environ.get("RUNNER_OS", "local"),
        "python": platform.python_version(),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "rustc": command_output(["rustc", "--version"]),
        "cargo": command_output(["cargo", "--version"]),
        "uname": command_output(["uname", "-a"]),
    },
    "files": {},
    "resource_bounds": {
        field: {"measured": realtime[field], "bound": realtime[bound_field]}
        for field, bound_field in BOUND_PAIRS
    },
    "compaction_health": {
        "max_compaction_failures": realtime["max_compaction_failures"],
        "learning_at_hard_bound": realtime["learning_at_hard_bound"],
    },
    "realtime_summary": {key: realtime[key] for key in [
        "wall_duration_ms",
        "tick_overruns",
        "max_tick_us",
        "max_rss_kb",
        "max_state_bytes",
        "trace_hash",
        "restarts",
        "last_progress_tick",
        "max_progress_gap_ticks",
        "progress_windows",
        "stalled_windows",
    ]},
}
for path in sorted(artifact_dir.rglob("*")):
    if path.is_file():
        manifest["files"][str(path.relative_to(artifact_dir))] = {
            "bytes": path.stat().st_size,
            "sha256": sha256_file(path),
        }

(artifact_dir / "manifest.json").write_text(
    json.dumps(manifest, indent=2, sort_keys=True) + "\n",
    encoding="utf-8",
)
print(
    "SOAK VERIFY: passed=true "
    f"ticks={expected_ticks} trace_hash={realtime['trace_hash']} "
    f"restarts={realtime['restarts']} stalled_windows={realtime['stalled_windows']} "
    f"tick_overruns={realtime['tick_overruns']} "
    f"rss_kb={realtime['max_rss_kb']}/{realtime['bound_rss_kb']} "
    f"state_bytes={realtime['max_state_bytes']}/{realtime['bound_state_bytes']} "
    f"journal_lines={realtime['max_learning_journal_lines']}/"
    f"{realtime['bound_learning_journal_lines']} "
    f"compaction_failures={realtime['max_compaction_failures']} "
    f"artifact_dir={artifact_dir}"
)
PY
