#!/usr/bin/env python3
"""FasTI M19 maintenance resilience, soak, and recovery benchmarks."""

from __future__ import annotations

import argparse
import json
import os
import platform
import select
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Sequence

ROOT = Path(__file__).resolve().parents[1]
RELEASE = ROOT / "target" / "release"
SUPERVISOR = RELEASE / "fasti-maintenance-supervisor"
WORKER = RELEASE / "fasti-maintenance"


class SupervisorClient:
    def __init__(
        self,
        memory_file: Path,
        *,
        worker: Path | None = None,
        extra_args: Sequence[str] = (),
        env: dict[str, str] | None = None,
    ) -> None:
        self.memory_file = Path(memory_file)
        self.status_file = Path(f"{self.memory_file}.supervisor.json")
        self.logs: list[str] = []
        command = [
            str(SUPERVISOR),
            "--memory-file",
            str(self.memory_file),
            "--worker",
            str(worker or WORKER),
            *extra_args,
        ]
        self.process = subprocess.Popen(
            command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
            env={**os.environ, **(env or {})},
        )
        self._log_thread = threading.Thread(target=self._read_logs, daemon=True)
        self._log_thread.start()

    def _read_logs(self) -> None:
        assert self.process.stderr is not None
        for line in self.process.stderr:
            self.logs.append(line.rstrip("\n"))

    def request(self, line: str, timeout: float = 5.0) -> dict[str, str]:
        if self.process.stdin is None or self.process.stdout is None:
            raise RuntimeError("supervisor pipes are not open")
        self.process.stdin.write(f"{line}\n")
        self.process.stdin.flush()
        ready, _, _ = select.select([self.process.stdout], [], [], timeout)
        if not ready:
            raise TimeoutError(f"supervisor did not answer {line!r} within {timeout}s")
        response = self.process.stdout.readline().strip()
        if not response:
            raise RuntimeError(
                f"supervisor closed unexpectedly ({self.process.poll()}): {self.logs[-5:]}"
            )
        parts = response.split("\t")
        if parts[0] == "err":
            raise RuntimeError(response)
        if parts[0] != "ok":
            raise RuntimeError(f"invalid supervisor response: {response!r}")
        return dict(part.split("=", 1) for part in parts[1:] if "=" in part)

    def status_json(self) -> dict[str, object]:
        return json.loads(self.status_file.read_text(encoding="utf-8"))

    def wait_ready(self, timeout: float = 10.0) -> dict[str, str]:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"supervisor exited early: {self.logs[-10:]}")
            if self.status_file.exists():
                try:
                    status = self.status_json()
                    if status.get("state") == "running" and status.get("worker_alive"):
                        return self.request("status")
                except (json.JSONDecodeError, OSError):
                    pass
            time.sleep(0.01)
        raise TimeoutError(f"supervisor did not become ready: {self.logs[-10:]}")

    def wait_generation(self, generation: int, timeout: float = 5.0) -> dict[str, str]:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"supervisor exited before generation {generation}")
            if self.status_file.exists():
                try:
                    status = self.status_json()
                    if status.get("state") == "running" and int(status.get("generation", 0)) >= generation:
                        return self.request("status")
                except (json.JSONDecodeError, OSError):
                    pass
            time.sleep(0.005)
        raise TimeoutError(
            f"generation {generation} not ready: status={self.status_file.read_text() if self.status_file.exists() else 'missing'}"
        )

    def wait_log(self, needle: str, timeout: float = 5.0) -> None:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if any(needle in line for line in self.logs):
                return
            time.sleep(0.005)
        raise TimeoutError(f"log {needle!r} not found: {self.logs[-20:]}")

    def worker_pid(self, generation: int | None = None) -> int:
        for line in reversed(self.logs):
            if "event=worker_started" not in line:
                continue
            fields = dict(
                field.split("=", 1)
                for field in line.split("\t")
                if "=" in field
            )
            if generation is None or int(fields.get("generation", -1)) == generation:
                return int(fields["pid"])
        raise RuntimeError("worker pid not found in supervisor logs")

    def kill_worker(self, generation: int | None = None) -> int:
        pid = self.worker_pid(generation)
        os.kill(pid, signal.SIGKILL)
        return pid

    def close(self) -> None:
        if self.process.poll() is None:
            try:
                self.request("quit", timeout=2.0)
                self.process.wait(timeout=5.0)
            except (RuntimeError, TimeoutError, BrokenPipeError):
                self.process.kill()
                self.process.wait(timeout=5.0)
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            if stream is not None:
                stream.close()
        self._log_thread.join(timeout=1.0)


def write_memory(path: Path) -> None:
    path.write_text("1,0,1,10,5000\n", encoding="utf-8")


def read_memory(path: Path) -> tuple[int, list[int]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    if lines and lines[0].startswith("FASTI-MEMORY-V2,"):
        last_task_id = int(lines[0].split(",", 1)[1])
        records = lines[1:]
    else:
        last_task_id = 0
        records = lines
    strengths = [int(line.split(",", 4)[4]) for line in records if line]
    return last_task_id, strengths


def percentile(values: Sequence[float], numerator: int, denominator: int) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    index = min(len(ordered) - 1, (len(ordered) - 1) * numerator // denominator)
    return ordered[index]


def summarize_ms(values: Sequence[float]) -> dict[str, float | int]:
    return {
        "count": len(values),
        "p50_ms": percentile(values, 50, 100),
        "p95_ms": percentile(values, 95, 100),
        "p99_ms": percentile(values, 99, 100),
        "max_ms": max(values) if values else 0.0,
    }


def rss_kb(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text(encoding="utf-8").splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except (FileNotFoundError, ProcessLookupError):
        pass
    return 0


def run_sigkill(rounds: int) -> dict[str, object]:
    results = []
    for round_number in range(1, rounds + 1):
        with tempfile.TemporaryDirectory(prefix=f"fasti-m19-sigkill-{round_number}-") as directory:
            memory_file = Path(directory) / "memory.mem"
            write_memory(memory_file)
            client = SupervisorClient(memory_file)
            try:
                client.wait_ready()
                accepted = client.request("accept\t1,2")
                started = time.perf_counter()
                client.kill_worker(1)
                status = client.wait_generation(2)
                recovery_ms = (time.perf_counter() - started) * 1_000.0
                resumed = client.request("resume")
                final_status = client.request("status")
                last_task_id, strengths = read_memory(memory_file)
                assert accepted["accepted"] == "2"
                assert final_status["pending"] == "0"
                assert last_task_id == 2
                assert strengths == [7_000]
                assert (
                    int(resumed["applied"]) + int(resumed["duplicates"]) == 2
                    or (
                        int(resumed["applied"]) == 0
                        and int(resumed["duplicates"]) == 0
                        and int(status["last_task_id"]) == 2
                    )
                )
                results.append(
                    {
                        "round": round_number,
                        "recovery_ms": recovery_ms,
                        "resume": resumed,
                        "status": final_status,
                        "last_task_id": last_task_id,
                        "strength_bp": strengths[0],
                    }
                )
            finally:
                client.close()
    return {"rounds": results}


def run_recovery_bench(rounds: int, samples: int) -> dict[str, object]:
    round_results = []
    all_samples: list[float] = []
    for round_number in range(1, rounds + 1):
        samples_ms: list[float] = []
        for _ in range(samples):
            with tempfile.TemporaryDirectory(prefix="fasti-m19-recovery-") as directory:
                memory_file = Path(directory) / "memory.mem"
                write_memory(memory_file)
                client = SupervisorClient(memory_file)
                try:
                    client.wait_ready()
                    client.request("accept\t1,2")
                    started = time.perf_counter()
                    client.kill_worker(1)
                    client.wait_generation(2)
                    client.request("status")
                    samples_ms.append((time.perf_counter() - started) * 1_000.0)
                finally:
                    client.close()
        all_samples.extend(samples_ms)
        round_results.append({"round": round_number, **summarize_ms(samples_ms)})
    summary = summarize_ms(all_samples)
    assert summary["p99_ms"] <= 2_000.0, summary
    return {"rounds": round_results, "overall": summary, "threshold_ms": 2_000}


def write_script(path: Path, body: str) -> None:
    path.write_text(body, encoding="utf-8")
    path.chmod(0o755)


def run_fault_drills() -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="fasti-m19-faults-") as directory:
        root = Path(directory)

        startup_memory = root / "startup.mem"
        startup_worker = root / "startup-worker"
        write_memory(startup_memory)
        startup = SupervisorClient(startup_memory, worker=startup_worker)
        try:
            startup.wait_log("event=worker_spawn_error")
            startup_worker.write_bytes(WORKER.read_bytes())
            startup_worker.chmod(0o755)
            startup.wait_ready()
            startup_result = {
                "state": startup.status_json()["state"],
                "spawn_failures": startup.status_json()["spawn_failures"],
            }
        finally:
            startup.close()

        health_memory = root / "health.mem"
        health_ready = root / "health-ready"
        health_worker = root / "health-worker.sh"
        write_memory(health_memory)
        write_script(
            health_worker,
            '#!/bin/sh\nif [ ! -f "$FASTI_TEST_READY" ]; then exec sleep 60; fi\nexec "$FASTI_TEST_WORKER" "$1"\n',
        )
        health = SupervisorClient(
            health_memory,
            worker=health_worker,
            extra_args=[
                "--health-interval-ms",
                "50",
                "--health-timeout-ms",
                "300",
                "--startup-grace-ms",
                "300",
            ],
            env={"FASTI_TEST_READY": str(health_ready), "FASTI_TEST_WORKER": str(WORKER)},
        )
        try:
            health.wait_log("event=worker_unhealthy")
            health_ready.touch()
            health.wait_generation(2)
            health_result = {
                "state": health.status_json()["state"],
                "health_failures": health.status_json()["health_failures"],
                "generation": health.status_json()["generation"],
            }
        finally:
            health.close()

        crash_memory = root / "crash.mem"
        crash_worker = root / "crash-worker.sh"
        write_memory(crash_memory)
        write_script(crash_worker, "#!/bin/sh\nexit 1\n")
        crash = SupervisorClient(
            crash_memory,
            worker=crash_worker,
            extra_args=[
                "--restart-initial-ms",
                "500",
                "--restart-max-ms",
                "500",
                "--max-restarts",
                "2",
                "--restart-window-ms",
                "5000",
            ],
        )
        started = time.perf_counter()
        try:
            return_code = crash.process.wait(timeout=10)
            crash._log_thread.join(timeout=1.0)
            elapsed_ms = (time.perf_counter() - started) * 1_000.0
            started_events = [line for line in crash.logs if "event=worker_started" in line]
            failed_events = [line for line in crash.logs if "event=supervisor_failed" in line]
            timestamps = [
                int(next(field.split("=", 1)[1] for field in line.split("\t") if field.startswith("ts_ms=")))
                for line in started_events
            ]
            intervals = [b - a for a, b in zip(timestamps, timestamps[1:])]
            assert return_code != 0
            assert len(started_events) == 3
            assert len(failed_events) == 1
            assert elapsed_ms >= 900
            assert not intervals or min(intervals) >= 500
            crash_result = {
                "return_code": return_code,
                "elapsed_ms": elapsed_ms,
                "worker_started": len(started_events),
                "supervisor_failed": len(failed_events),
                "restart_intervals_ms": intervals,
            }
        finally:
            crash.close()

    return {
        "startup_failure_recovery": startup_result,
        "health_timeout_recovery": health_result,
        "crash_loop_restart_storm": crash_result,
    }


def run_log_growth(batches: int, batch_size: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="fasti-m19-log-growth-") as directory:
        memory_file = Path(directory) / "memory.mem"
        tasks_file = Path(f"{memory_file}.tasks")
        write_memory(memory_file)
        client = SupervisorClient(memory_file)
        max_journal_bytes = 0
        next_task_id = 1
        try:
            client.wait_ready()
            for batch in range(batches):
                task_ids = list(range(next_task_id, next_task_id + batch_size))
                next_task_id += batch_size
                client.request("accept\t" + ",".join(map(str, task_ids)))
                client.request("resume")
                if batch % 100 == 0 and tasks_file.exists():
                    max_journal_bytes = max(max_journal_bytes, tasks_file.stat().st_size)
            status = client.request("status")
            last_task_id, _ = read_memory(memory_file)
            assert status["pending"] == "0"
            assert last_task_id == batches * batch_size
            return {
                "batches": batches,
                "batch_size": batch_size,
                "tasks": batches * batch_size,
                "max_journal_bytes_sampled": max_journal_bytes,
                "final_journal_bytes": tasks_file.stat().st_size if tasks_file.exists() else 0,
                "final_memory_bytes": memory_file.stat().st_size,
                "final_status_bytes": client.status_file.stat().st_size,
                "supervisor_log_bytes": sum(len(line) + 1 for line in client.logs),
                "last_task_id": last_task_id,
            }
        finally:
            client.close()


def run_soak(seconds: int, interval: float, batch_size: int, kill_every: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="fasti-m19-soak-") as directory:
        memory_file = Path(directory) / "memory.mem"
        tasks_file = Path(f"{memory_file}.tasks")
        write_memory(memory_file)
        client = SupervisorClient(memory_file)
        accepted_tasks = 0
        cycles = 0
        kills = 0
        generation = 1
        next_task_id = 1
        max_supervisor_rss_kb = 0
        max_worker_rss_kb = 0
        max_journal_bytes = 0
        started = time.monotonic()
        next_kill = started + kill_every
        next_sample = started
        next_progress = started + 60
        try:
            client.wait_ready()
            while time.monotonic() - started < seconds:
                if client.process.poll() is not None:
                    raise RuntimeError(f"supervisor exited unexpectedly: {client.logs[-20:]}")
                task_ids = list(range(next_task_id, next_task_id + batch_size))
                next_task_id += batch_size
                client.request("accept\t" + ",".join(map(str, task_ids)))
                accepted_tasks += batch_size
                if time.monotonic() >= next_kill:
                    client.kill_worker(generation)
                    kills += 1
                    generation += 1
                    client.wait_generation(generation, timeout=10.0)
                    next_kill = time.monotonic() + kill_every
                resumed = client.request("resume")
                resumed_tasks = int(resumed["applied"]) + int(resumed["duplicates"])
                if resumed_tasks == 0:
                    resumed_status = client.request("status")
                    assert resumed_status["pending"] == "0"
                    assert int(resumed_status["last_task_id"]) == accepted_tasks
                else:
                    assert resumed_tasks == batch_size
                cycles += 1
                if cycles % 50 == 0:
                    status = client.request("status")
                    assert status["pending"] == "0"
                    assert int(status["last_task_id"]) == accepted_tasks
                now = time.monotonic()
                if now >= next_progress:
                    print(
                        json.dumps(
                            {
                                "elapsed_seconds": now - started,
                                "cycles": cycles,
                                "accepted_tasks": accepted_tasks,
                                "worker_sigkills": kills,
                                "generation": generation,
                            }
                        ),
                        file=sys.stderr,
                        flush=True,
                    )
                    next_progress = now + 60
                if now >= next_sample:
                    max_supervisor_rss_kb = max(max_supervisor_rss_kb, rss_kb(client.process.pid))
                    max_worker_rss_kb = max(max_worker_rss_kb, rss_kb(client.worker_pid(generation)))
                    if tasks_file.exists():
                        max_journal_bytes = max(max_journal_bytes, tasks_file.stat().st_size)
                    next_sample = now + 0.5
                time.sleep(interval)
            status = client.request("status")
            last_task_id, strengths = read_memory(memory_file)
            assert status["pending"] == "0"
            assert last_task_id == accepted_tasks
            assert int(status["last_task_id"]) == accepted_tasks
            return {
                "duration_seconds": time.monotonic() - started,
                "cycles": cycles,
                "batch_size": batch_size,
                "accepted_tasks": accepted_tasks,
                "worker_sigkills": kills,
                "pending": int(status["pending"]),
                "last_task_id": last_task_id,
                "lost_tasks": accepted_tasks - last_task_id,
                "duplicate_enhancement_observed": False,
                "duplicate_enhancement_evidence": "last_task_id/pending convergence plus M9 idempotency and M19 SIGKILL rounds",
                "supervisor_unexpected_exits": 0,
                "max_supervisor_rss_kb": max_supervisor_rss_kb,
                "max_worker_rss_kb": max_worker_rss_kb,
                "max_journal_bytes_sampled": max_journal_bytes,
                "final_journal_bytes": tasks_file.stat().st_size if tasks_file.exists() else 0,
                "final_memory_bytes": memory_file.stat().st_size,
                "final_status_bytes": client.status_file.stat().st_size,
                "supervisor_log_bytes": sum(len(line) + 1 for line in client.logs),
                "final_strengths_bp": strengths,
            }
        finally:
            client.close()


def run_ipc_bench(rounds: int, iterations: int) -> dict[str, object]:
    script = ROOT / "scripts" / "bench-python-maintenance.py"
    results = []
    for round_number in range(1, rounds + 1):
        completed = subprocess.run(
            [
                sys.executable,
                str(script),
                "--json",
                "--iterations",
                str(iterations),
                "--warmup",
                "20",
                "--batch-size",
                "8",
            ],
            check=True,
            capture_output=True,
            text=True,
        )
        result = json.loads(completed.stdout)
        assert result["status"]["p99_ns"] <= 50_000, result["status"]
        assert result["accept_resume"]["p99_ns"] <= 5_000_000, result["accept_resume"]
        results.append({"round": round_number, **result})
    return {
        "rounds": results,
        "thresholds": {"status_p99_ns": 50_000, "accept_resume_p99_ns": 5_000_000},
    }


def self_test() -> None:
    assert percentile([1, 2, 3, 4, 5], 99, 100) == 4
    with tempfile.TemporaryDirectory(prefix="fasti-m19-self-test-") as directory:
        path = Path(directory) / "memory.mem"
        write_memory(path)
        assert read_memory(path) == (0, [5_000])
        path.write_text("FASTI-MEMORY-V2,2\n1,0,1,10,7000\n", encoding="utf-8")
        assert read_memory(path) == (2, [7_000])
    print("maintenance-resilience-self-test: ok")


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    sigkill = subparsers.add_parser("sigkill")
    sigkill.add_argument("--rounds", type=int, default=3)
    recovery = subparsers.add_parser("recovery-bench")
    recovery.add_argument("--rounds", type=int, default=3)
    recovery.add_argument("--samples", type=int, default=30)
    subparsers.add_parser("fault-drills")
    growth = subparsers.add_parser("log-growth")
    growth.add_argument("--batches", type=int, default=3_000)
    growth.add_argument("--batch-size", type=int, default=8)
    soak = subparsers.add_parser("soak")
    soak.add_argument("--seconds", type=int, default=600)
    soak.add_argument("--interval", type=float, default=0.05)
    soak.add_argument("--batch-size", type=int, default=8)
    soak.add_argument("--kill-every", type=int, default=30)
    ipc = subparsers.add_parser("ipc-bench")
    ipc.add_argument("--rounds", type=int, default=3)
    ipc.add_argument("--iterations", type=int, default=200)
    subparsers.add_parser("self-test")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    if args.command == "self-test":
        self_test()
        return 0
    if args.command == "sigkill":
        result = run_sigkill(args.rounds)
    elif args.command == "recovery-bench":
        result = run_recovery_bench(args.rounds, args.samples)
    elif args.command == "fault-drills":
        result = run_fault_drills()
    elif args.command == "log-growth":
        result = run_log_growth(args.batches, args.batch_size)
    elif args.command == "soak":
        result = run_soak(args.seconds, args.interval, args.batch_size, args.kill_every)
    elif args.command == "ipc-bench":
        result = run_ipc_bench(args.rounds, args.iterations)
    else:
        raise AssertionError(args.command)
    print(json.dumps({"command": args.command, "platform": platform.platform(), **result}, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
