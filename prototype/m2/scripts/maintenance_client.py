#!/usr/bin/env python3
"""Python client for the FastI standalone maintenance worker."""

from __future__ import annotations

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Iterable, Sequence


class MaintenanceProtocolError(RuntimeError):
    pass


def default_exe() -> Path:
    root = Path(__file__).resolve().parents[1]
    windows_exe = root / "target" / "release" / "fasti-maintenance.exe"
    if windows_exe.exists():
        return windows_exe
    return root / "target" / "release" / "fasti-maintenance"


class MaintenanceClient:
    def __init__(self, memory_file: Path, exe: Path | None = None) -> None:
        self.memory_file = Path(memory_file)
        self.exe = Path(exe) if exe is not None else default_exe()
        if not self.exe.exists():
            raise FileNotFoundError(f"maintenance worker not found: {self.exe}")
        self.process = subprocess.Popen(
            [str(self.exe), str(self.memory_file)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )

    def _request(self, line: str) -> dict[str, str]:
        if self.process.stdin is None or self.process.stdout is None:
            raise RuntimeError("maintenance worker is not open")
        self.process.stdin.write(f"{line}\n")
        self.process.stdin.flush()
        response = self.process.stdout.readline().strip()
        if not response:
            stderr = self.process.stderr.read() if self.process.stderr is not None else ""
            raise RuntimeError(
                f"maintenance worker closed unexpectedly ({self.process.poll()}): {stderr}"
            )
        parts = response.split("\t")
        if parts[0] == "err":
            raise MaintenanceProtocolError(response)
        if parts[0] != "ok":
            raise MaintenanceProtocolError(f"invalid worker response: {response!r}")
        return dict(part.split("=", 1) for part in parts[1:] if "=" in part)

    def accept(self, task_ids: Iterable[int]) -> dict[str, str]:
        values = ",".join(str(int(task_id)) for task_id in task_ids)
        return self._request(f"accept\t{values}")

    def resume(self) -> dict[str, str]:
        return self._request("resume")

    def compact(self) -> bool:
        return self._request("compact")["compacted"] == "1"

    def status(self) -> dict[str, str]:
        return self._request("status")

    def close(self) -> None:
        if self.process.poll() is None:
            self._request("quit")
            self.process.wait(timeout=10)
        self._close_pipes()

    def kill(self) -> None:
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=10)
        self._close_pipes()

    def _close_pipes(self) -> None:
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            if stream is not None:
                stream.close()

    def __enter__(self) -> "MaintenanceClient":
        return self

    def __exit__(self, exc_type, exc, traceback) -> None:
        self.close()


def self_test() -> None:
    with tempfile.TemporaryDirectory(prefix="fasti-m15-python-") as directory:
        path = Path(directory) / "memory.txt"
        path.write_text("1,0,1,10,5000\n", encoding="utf-8")
        with MaintenanceClient(path) as client:
            assert client.status()["pending"] == "0"
            assert client.accept([1, 2])["accepted"] == "2"
            assert client.resume()["applied"] == "2"
            assert client.status()["last_task_id"] == "2"
            assert client.accept([3, 4])["pending"] == "2"
            client.kill()

        with MaintenanceClient(path) as restarted:
            status = restarted.status()
            assert status["last_task_id"] == "4"
            assert status["pending"] == "0"
            assert restarted.compact()
        lines = path.read_text(encoding="utf-8").splitlines()
        # M42a 起 compact 原子重写为 V4：header = last_task_id,schema_version,next_seq；
        # 其后是 provenance journal 的 P 行，记忆记录为 M 行（V3 八字段 + provenance seq）。
        assert lines[0] == "FASTI-MEMORY-V4,4,1,6"
        assert len(lines) == 7, "header + 5 条 provenance 行 + 1 条记录行"
        assert all(line.startswith("P,") for line in lines[1:-1])
        assert lines[-1] == "M,1,0,0,10,9000,0,0,0,1"
    print("maintenance-client-self-test: ok")


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        self_test()
        return 0
    parse_args(["--help"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
