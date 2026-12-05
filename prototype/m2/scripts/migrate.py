#!/usr/bin/env python3
"""M49 device-to-device migration: byte-level export and import of the local
state directory, guarded by a self-verifying manifest.

Why this lives in ``scripts/`` and not in a crate
-------------------------------------------------
``crates/fasti-core/tests/m39_boundary_tests.rs`` freezes a hard boundary over
``crates/*/src/**/*.rs``: state file names may be named **only** by the
composition root ``crates/fasti-autonomy/src/lib.rs``, the set of concrete
``.fasti`` literals must stay exactly the frozen set, and file-write APIs are
restricted to a closed writer whitelist. A migration tool must name state files
and write them, so it cannot live inside that boundary without weakening it.

The boundary scopes itself to crate sources and explicitly leaves the rest to
deployment-side constraints, and ``scripts/backup-drill.sh`` already copies
state files at this level. So migration is an operations tool.

Scope discipline
----------------
- **No store port is opened and no runtime object is constructed.** Opening a
  store can write to disk, so export stays read-only. Rows are never parsed: a
  second parser would drift from the real one.
- **No key material and no audit ring crosses devices.** The audit ring is
  volatile, device-local and not a file; its ids and timestamps would fight the
  identity-scope and recovery-difference detectors. Both facts are written into
  the manifest as explicit declarations and are required on import.
- **No silent repair, no overwrite, no merge, no rollback.** Every mismatch is
  a refusal with a closed reason code, and the validation phase writes nothing.
- **No wall clock.** The manifest is a pure function of file contents, so
  exporting the same source twice yields byte-identical manifests.

Usage
-----
    python3 scripts/migrate.py export --state-dir P --bundle-dir P
    python3 scripts/migrate.py import --bundle-dir P --state-dir P
    python3 scripts/migrate.py --self-test

Exit codes: ``0`` success, ``1`` refused, ``2`` usage error.
"""

from __future__ import annotations

import argparse
import os
import sys

MANIFEST_VERSION = 1
MANIFEST_NAME = "migration-manifest.txt"
MANIFEST_HEADER = "fasti-migration-manifest"
MANIFEST_CHECKSUM_KEYWORD = "manifest-checksum"

# The two declarations that must be present, in this order.
DECLARATIONS = ["no-secrets", "no-audit-ring"]

# The closed allowlist of files that may cross devices, in manifest order.
#
# ``memory.fasti.tasks`` is the memory store's maintenance journal: it holds
# accepted-but-not-yet-applied maintenance tasks, so leaving it behind would
# lose data. No existing backup script covers it.
STATE_FILES = [
    "memory.fasti",
    "memory.fasti.tasks",
    "goals.fasti",
    "learning.fasti",
]

FNV1A64_OFFSET_BASIS = 0xCBF29CE484222325
FNV1A64_PRIME = 0x100000001B3
FNV1A64_MASK = 0xFFFFFFFFFFFFFFFF

# Closed refusal set. Codes are dense and round-trip; no other reason exists.
REFUSALS = [
    "source-dir-missing",
    "bundle-dir-missing",
    "bundle-not-empty",
    "manifest-missing",
    "manifest-malformed",
    "manifest-version-unsupported",
    "manifest-checksum-mismatch",
    "declaration-missing",
    "file-name-not-allowed",
    "file-missing",
    "file-bytes-mismatch",
    "file-lines-mismatch",
    "file-checksum-mismatch",
    "unexpected-bundle-file",
    "target-dir-missing",
    "target-not-empty",
    "write-failed",
    "read-failed",
]


class Refusal(Exception):
    """A refusal with a closed reason code."""

    def __init__(self, reason: str) -> None:
        if reason not in REFUSALS:
            raise AssertionError(f"unknown refusal reason: {reason}")
        super().__init__(reason)
        self.reason = reason
        self.code = REFUSALS.index(reason)


def fnv1a64(data: bytes) -> int:
    value = FNV1A64_OFFSET_BASIS
    for byte in data:
        value ^= byte
        value = (value * FNV1A64_PRIME) & FNV1A64_MASK
    return value


def describe(data: bytes) -> tuple[int, int, int]:
    """Return ``(bytes, newline_count, checksum)`` for a payload."""
    return len(data), data.count(b"\n"), fnv1a64(data)


def render_manifest(entries: list[tuple[int, int, int]]) -> str:
    text = f"{MANIFEST_HEADER} {MANIFEST_VERSION}\n"
    for name, (size, lines, checksum) in zip(STATE_FILES, entries):
        text += f"file {name} {size} {lines} {checksum:016x}\n"
    for declaration in DECLARATIONS:
        text += f"declare {declaration}\n"
    text += f"{MANIFEST_CHECKSUM_KEYWORD} {fnv1a64(text.encode()):016x}\n"
    return text


def parse_manifest(text: str) -> list[tuple[int, int, int]]:
    """Parse and structurally validate a manifest, including its self-checksum."""
    expected_lines = 1 + len(STATE_FILES) + len(DECLARATIONS) + 1
    if not text.endswith("\n"):
        raise Refusal("manifest-malformed")
    lines = text.split("\n")
    if len(lines) != expected_lines + 1 or lines[expected_lines] != "":
        raise Refusal("manifest-malformed")
    body = lines[:expected_lines]

    header = body[0].split(" ")
    if len(header) != 2 or header[0] != MANIFEST_HEADER:
        raise Refusal("manifest-malformed")
    try:
        version = int(header[1])
    except ValueError as error:
        raise Refusal("manifest-malformed") from error
    if version != MANIFEST_VERSION:
        raise Refusal("manifest-version-unsupported")

    entries: list[tuple[int, int, int]] = []
    for index, name in enumerate(STATE_FILES):
        fields = body[1 + index].split(" ")
        if len(fields) != 5 or fields[0] != "file":
            raise Refusal("manifest-malformed")
        # The name must be exactly the allowlist entry at this position: order is
        # part of the format, and a name outside the allowlist is never accepted.
        if fields[1] != name:
            raise Refusal("file-name-not-allowed")
        try:
            size = int(fields[2])
            newline_count = int(fields[3])
            checksum = int(fields[4], 16)
        except ValueError as error:
            raise Refusal("manifest-malformed") from error
        entries.append((size, newline_count, checksum))

    declaration_start = 1 + len(STATE_FILES)
    for index, declaration in enumerate(DECLARATIONS):
        if body[declaration_start + index] != f"declare {declaration}":
            raise Refusal("declaration-missing")

    tail = body[expected_lines - 1].split(" ")
    if len(tail) != 2 or tail[0] != MANIFEST_CHECKSUM_KEYWORD:
        raise Refusal("manifest-malformed")
    try:
        declared_checksum = int(tail[1], 16)
    except ValueError as error:
        raise Refusal("manifest-malformed") from error
    prefix = "\n".join(body[: expected_lines - 1]) + "\n"
    if fnv1a64(prefix.encode()) != declared_checksum:
        raise Refusal("manifest-checksum-mismatch")

    return entries


def read_optional(path: str) -> bytes | None:
    if not os.path.exists(path):
        return None
    try:
        with open(path, "rb") as handle:
            return handle.read()
    except OSError as error:
        raise Refusal("read-failed") from error


def export_state(state_dir: str, bundle_dir: str) -> tuple[int, int, int]:
    """Export the state directory into an empty bundle directory. Reads only."""
    if not os.path.isdir(state_dir):
        raise Refusal("source-dir-missing")
    if not os.path.isdir(bundle_dir):
        raise Refusal("bundle-dir-missing")
    try:
        if os.listdir(bundle_dir):
            raise Refusal("bundle-not-empty")
    except OSError as error:
        raise Refusal("read-failed") from error

    entries: list[tuple[int, int, int]] = []
    payloads: list[bytes | None] = []
    for name in STATE_FILES:
        data = read_optional(os.path.join(state_dir, name))
        payloads.append(data)
        entries.append(describe(data if data is not None else b""))

    files = 0
    total = 0
    absent = 0
    try:
        for name, data in zip(STATE_FILES, payloads):
            if data is None:
                absent += 1
                continue
            with open(os.path.join(bundle_dir, name), "wb") as handle:
                handle.write(data)
            files += 1
            total += len(data)
        with open(os.path.join(bundle_dir, MANIFEST_NAME), "w", encoding="utf-8") as handle:
            handle.write(render_manifest(entries))
    except OSError as error:
        raise Refusal("write-failed") from error

    return files, total, absent


def import_state(bundle_dir: str, state_dir: str) -> tuple[int, int, int]:
    """Import a bundle into a state directory whose allowlist files are all
    absent or zero-length.

    The whole validation phase writes nothing. Writes are not transactional
    across files: a failure part-way returns ``write-failed`` and leaves the
    files already written in place. There is no rollback, because rollback would
    be a silent repair.
    """
    if not os.path.isdir(bundle_dir):
        raise Refusal("bundle-dir-missing")
    manifest_path = os.path.join(bundle_dir, MANIFEST_NAME)
    if not os.path.exists(manifest_path):
        raise Refusal("manifest-missing")
    try:
        with open(manifest_path, "r", encoding="utf-8") as handle:
            manifest_text = handle.read()
    except OSError as error:
        raise Refusal("read-failed") from error
    entries = parse_manifest(manifest_text)

    payloads: list[bytes | None] = []
    for name, (size, newline_count, checksum) in zip(STATE_FILES, entries):
        if size == 0:
            # Recorded as absent: nothing to verify and nothing to restore.
            payloads.append(None)
            continue
        path = os.path.join(bundle_dir, name)
        if not os.path.exists(path):
            raise Refusal("file-missing")
        data = read_optional(path)
        if data is None:
            raise Refusal("file-missing")
        actual_size, actual_lines, actual_checksum = describe(data)
        if actual_size != size:
            raise Refusal("file-bytes-mismatch")
        if actual_lines != newline_count:
            raise Refusal("file-lines-mismatch")
        if actual_checksum != checksum:
            raise Refusal("file-checksum-mismatch")
        payloads.append(data)

    # The bundle must contain the manifest and the allowlist files and nothing
    # else, so nothing can be smuggled across devices.
    try:
        present = os.listdir(bundle_dir)
    except OSError as error:
        raise Refusal("read-failed") from error
    for name in present:
        if name != MANIFEST_NAME and name not in STATE_FILES:
            raise Refusal("unexpected-bundle-file")

    if not os.path.isdir(state_dir):
        raise Refusal("target-dir-missing")
    for name in STATE_FILES:
        path = os.path.join(state_dir, name)
        if os.path.exists(path):
            try:
                if os.path.getsize(path) != 0:
                    raise Refusal("target-not-empty")
            except OSError as error:
                raise Refusal("read-failed") from error

    files = 0
    total = 0
    absent = 0
    try:
        for name, data in zip(STATE_FILES, payloads):
            if data is None:
                absent += 1
                continue
            with open(os.path.join(state_dir, name), "wb") as handle:
                handle.write(data)
            files += 1
            total += len(data)
    except OSError as error:
        raise Refusal("write-failed") from error

    return files, total, absent


def self_test() -> int:
    """Internal invariants that need no filesystem."""
    if len(REFUSALS) != 18:
        print(f"SELF_TEST: failed reason=refusal-count {len(REFUSALS)}", file=sys.stderr)
        return 1
    if len(set(REFUSALS)) != len(REFUSALS):
        print("SELF_TEST: failed reason=refusal-duplicate", file=sys.stderr)
        return 1
    if f"{fnv1a64(b''):016x}" != "cbf29ce484222325":
        print("SELF_TEST: failed reason=empty-checksum", file=sys.stderr)
        return 1
    entries = [describe(b"a\nb\n"), describe(b""), describe(b"c"), describe(b"d\ne")]
    text = render_manifest(entries)
    if parse_manifest(text) != entries:
        print("SELF_TEST: failed reason=manifest-round-trip", file=sys.stderr)
        return 1
    if render_manifest(entries) != text:
        print("SELF_TEST: failed reason=manifest-not-deterministic", file=sys.stderr)
        return 1
    if len(text.split("\n")) != 9:
        print("SELF_TEST: failed reason=manifest-line-count", file=sys.stderr)
        return 1
    for reason in REFUSALS:
        if Refusal(reason).code != REFUSALS.index(reason):
            print(f"SELF_TEST: failed reason=code-drift {reason}", file=sys.stderr)
            return 1
    print("SELF_TEST: passed=true refusals=18")
    return 0


def main(argv: list[str]) -> int:
    if len(argv) == 1 and argv[0] == "--self-test":
        return self_test()

    parser = argparse.ArgumentParser(prog="migrate.py", add_help=True)
    parser.add_argument("action", choices=["export", "import"])
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--bundle-dir", required=True)
    try:
        args = parser.parse_args(argv)
    except SystemExit:
        return 2

    try:
        if args.action == "export":
            files, total, absent = export_state(args.state_dir, args.bundle_dir)
        else:
            files, total, absent = import_state(args.bundle_dir, args.state_dir)
    except Refusal as refusal:
        print(
            f"MIGRATION: refused action={args.action} code={refusal.code} "
            f"reason={refusal.reason}",
            file=sys.stderr,
        )
        return 1
    print(
        f"MIGRATION: ok action={args.action} files={files} bytes={total} absent={absent}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
