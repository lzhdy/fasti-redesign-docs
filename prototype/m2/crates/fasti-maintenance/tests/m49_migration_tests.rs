//! M49 acceptance and static boundary contracts for device-to-device
//! migration.
//!
//! Migration itself lives in `scripts/migrate.py`, outside the crate sources:
//! `crates/fasti-core/tests/m39_boundary_tests.rs` freezes the rule that state
//! file names may be named only by the composition root and that file-write
//! APIs are restricted to a closed writer whitelist, and a migration tool must
//! do both. This test drives the script as a process so the behaviour stays
//! inside the `cargo test` gate without weakening that boundary.
//!
//! Every scenario uses synthetic bytes in a temporary directory. No store port
//! is opened, no runtime object is constructed, no wall clock is read and no
//! psychological property is claimed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const MANIFEST_NAME: &str = "migration-manifest.txt";
const STATE_FILES: [&str; 4] = [
    "memory.fasti",
    "memory.fasti.tasks",
    "goals.fasti",
    "learning.fasti",
];

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("scripts")
        .join("migrate.py")
}

fn temp_dir(label: &str) -> PathBuf {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fasti-m49-{label}-{}-{counter}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// Synthetic state that looks like real append-only rows, including a row
/// without a trailing newline so the newline count is exercised.
fn seed_state(dir: &Path, with_journal: bool) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("memory.fasti"), b"m 1 2 3\nm 4 5 6\n").unwrap();
    fs::write(dir.join("goals.fasti"), b"g 1\n").unwrap();
    fs::write(dir.join("learning.fasti"), b"l 1\nl 2\nl 3").unwrap();
    if with_journal {
        fs::write(dir.join("memory.fasti.tasks"), b"7 0\n8 1\n").unwrap();
    }
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Run {{ code: {}, stdout: {:?}, stderr: {:?} }}",
            self.code, self.stdout, self.stderr
        )
    }
}

impl Run {
    fn refused_code(&self) -> u16 {
        assert_eq!(self.code, 1, "expected a refusal, got {self:?}");
        let field = self
            .stderr
            .split_whitespace()
            .find(|token| token.starts_with("code="))
            .unwrap_or_else(|| panic!("no code field in {:?}", self.stderr));
        field["code=".len()..].parse().unwrap()
    }

    fn reason(&self) -> String {
        self.stderr
            .split_whitespace()
            .find(|token| token.starts_with("reason="))
            .expect("reason field")
            .trim_start_matches("reason=")
            .to_owned()
    }
}

fn run(args: &[&str]) -> Run {
    let output = Command::new("python3")
        .arg(script_path())
        .args(args)
        .output()
        .expect("spawn migrate.py");
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn export(source: &Path, bundle: &Path) -> Run {
    run(&[
        "export",
        "--state-dir",
        source.to_str().unwrap(),
        "--bundle-dir",
        bundle.to_str().unwrap(),
    ])
}

fn import(bundle: &Path, target: &Path) -> Run {
    run(&[
        "import",
        "--bundle-dir",
        bundle.to_str().unwrap(),
        "--state-dir",
        target.to_str().unwrap(),
    ])
}

fn manifest_of(bundle: &Path) -> String {
    fs::read_to_string(bundle.join(MANIFEST_NAME)).unwrap()
}

/// Every refusal must leave the directory byte-identical.
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut entries: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_str().unwrap().to_owned();
            let bytes = fs::read(entry.path()).unwrap_or_default();
            (name, bytes)
        })
        .collect();
    entries.sort();
    entries
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_identifier(haystack: &str, identifier: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = identifier.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    (0..=haystack.len() - needle.len()).any(|start| {
        &haystack[start..start + needle.len()] == needle
            && (start == 0 || !is_word_byte(haystack[start - 1]))
            && (start + needle.len() == haystack.len()
                || !is_word_byte(haystack[start + needle.len()]))
    })
}

fn core_source(relative: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fasti-core")
            .join("src")
            .join(relative),
    )
    .unwrap()
}

#[test]
fn the_script_self_test_passes() {
    let done = run(&["--self-test"]);
    assert_eq!(done.code, 0, "{done:?}");
    assert!(done.stdout.contains("SELF_TEST: passed=true refusals=18"));
}

#[test]
fn an_export_round_trips_byte_for_byte() {
    let source = temp_dir("rt-source");
    let bundle = temp_dir("rt-bundle");
    let target = temp_dir("rt-target");
    seed_state(&source, true);

    let exported = export(&source, &bundle);
    assert_eq!(exported.code, 0, "{exported:?}");
    assert!(exported.stdout.contains("files=4"));
    assert!(exported.stdout.contains("bytes=39"));
    assert!(exported.stdout.contains("absent=0"));

    let imported = import(&bundle, &target);
    assert_eq!(imported.code, 0, "{imported:?}");
    assert!(imported.stdout.contains("files=4"));
    assert!(imported.stdout.contains("bytes=39"));

    for name in STATE_FILES {
        assert_eq!(
            fs::read(source.join(name)).unwrap(),
            fs::read(target.join(name)).unwrap(),
            "{name} must survive the round trip byte for byte"
        );
    }
    // The manifest never lands in the state directory.
    assert!(!target.join(MANIFEST_NAME).exists());
}

#[test]
fn the_manifest_is_deterministic_and_self_verifying() {
    let source = temp_dir("det-source");
    seed_state(&source, true);
    let first = temp_dir("det-bundle-1");
    let second = temp_dir("det-bundle-2");

    assert_eq!(export(&source, &first).code, 0);
    assert_eq!(export(&source, &second).code, 0);

    let one = manifest_of(&first);
    let two = manifest_of(&second);
    assert_eq!(one, two, "the manifest must be a pure function of content");

    let lines: Vec<&str> = one.lines().collect();
    assert_eq!(lines.len(), 8);
    assert_eq!(lines[0], "fasti-migration-manifest 1");
    assert!(
        lines[1].starts_with("file memory.fasti 16 2 "),
        "{}",
        lines[1]
    );
    assert!(lines[2].starts_with("file memory.fasti.tasks 8 2 "));
    assert!(lines[3].starts_with("file goals.fasti 4 1 "));
    assert!(lines[4].starts_with("file learning.fasti 11 2 "));
    assert_eq!(lines[5], "declare no-secrets");
    assert_eq!(lines[6], "declare no-audit-ring");
    assert!(lines[7].starts_with("manifest-checksum "));

    // The self-checksum covers every byte before its own line.
    let prefix_len = one.len() - lines[7].len() - 1;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in one.as_bytes()[..prefix_len].iter() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    assert_eq!(lines[7], format!("manifest-checksum {hash:016x}"));
}

#[test]
fn an_absent_file_is_recorded_as_empty_and_not_restored() {
    let source = temp_dir("absent-source");
    let bundle = temp_dir("absent-bundle");
    let target = temp_dir("absent-target");
    seed_state(&source, false);

    let exported = export(&source, &bundle);
    assert_eq!(exported.code, 0, "{exported:?}");
    assert!(exported.stdout.contains("files=3"));
    assert!(exported.stdout.contains("absent=1"));

    let manifest = manifest_of(&bundle);
    assert!(
        manifest.contains("file memory.fasti.tasks 0 0 cbf29ce484222325"),
        "an absent file must be recorded as the empty checksum, not skipped"
    );
    assert!(!bundle.join("memory.fasti.tasks").exists());

    assert_eq!(import(&bundle, &target).code, 0);
    assert!(
        !target.join("memory.fasti.tasks").exists(),
        "an absent file must stay absent"
    );
    assert!(target.join("memory.fasti").exists());
}

#[test]
fn a_tampered_bundle_file_is_refused_without_writing() {
    let source = temp_dir("tamper-source");
    let bundle = temp_dir("tamper-bundle");
    let target = temp_dir("tamper-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);
    let before = snapshot(&target);

    // Same length, different content: only the checksum can catch this.
    let path = bundle.join("memory.fasti");
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] = b'x';
    fs::write(&path, &bytes).unwrap();

    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 12, "{refused:?}");
    assert_eq!(refused.reason(), "file-checksum-mismatch");
    assert_eq!(snapshot(&target), before, "validation must write nothing");
}

#[test]
fn a_tampered_manifest_is_refused_without_writing() {
    let source = temp_dir("mtamper-source");
    let bundle = temp_dir("mtamper-bundle");
    let target = temp_dir("mtamper-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);
    let before = snapshot(&target);

    // Change the declared newline count: the manifest still parses, so only the
    // self-checksum can catch it.
    let manifest =
        manifest_of(&bundle).replacen("file memory.fasti 16 2 ", "file memory.fasti 16 3 ", 1);
    fs::write(bundle.join(MANIFEST_NAME), &manifest).unwrap();

    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 6, "{refused:?}");
    assert_eq!(refused.reason(), "manifest-checksum-mismatch");
    assert_eq!(snapshot(&target), before);
}

#[test]
fn a_missing_declaration_is_refused() {
    let source = temp_dir("decl-source");
    let bundle = temp_dir("decl-bundle");
    let target = temp_dir("decl-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);
    let before = snapshot(&target);

    // Rebuild a manifest whose declarations are gone but whose self-checksum is
    // still valid, so the refusal must come from the declaration check itself.
    let manifest = manifest_of(&bundle);
    let mut lines: Vec<String> = manifest.lines().map(str::to_owned).collect();
    lines[5] = "declare nothing".to_owned();
    let mut rebuilt = lines[..7].join("\n");
    rebuilt.push('\n');
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in rebuilt.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    rebuilt.push_str(&format!("manifest-checksum {hash:016x}\n"));
    fs::write(bundle.join(MANIFEST_NAME), &rebuilt).unwrap();

    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 7, "{refused:?}");
    assert_eq!(refused.reason(), "declaration-missing");
    assert_eq!(snapshot(&target), before);
}

#[test]
fn an_unknown_manifest_version_is_refused() {
    let source = temp_dir("ver-source");
    let bundle = temp_dir("ver-bundle");
    let target = temp_dir("ver-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);
    let before = snapshot(&target);

    let manifest = manifest_of(&bundle).replacen(
        "fasti-migration-manifest 1",
        "fasti-migration-manifest 2",
        1,
    );
    fs::write(bundle.join(MANIFEST_NAME), &manifest).unwrap();

    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 5, "{refused:?}");
    assert_eq!(refused.reason(), "manifest-version-unsupported");
    assert_eq!(snapshot(&target), before);
}

#[test]
fn anything_outside_the_allowlist_is_refused() {
    let source = temp_dir("allow-source");
    let bundle = temp_dir("allow-bundle");
    let target = temp_dir("allow-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);
    let before = snapshot(&target);

    // A smuggled extra file in the bundle.
    fs::write(bundle.join("identity.fasti"), b"smuggled\n").unwrap();
    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 13, "{refused:?}");
    assert_eq!(refused.reason(), "unexpected-bundle-file");
    fs::remove_file(bundle.join("identity.fasti")).unwrap();

    // A name outside the allowlist inside the manifest itself.
    let manifest = manifest_of(&bundle).replacen("file memory.fasti ", "file identity.fasti ", 1);
    fs::write(bundle.join(MANIFEST_NAME), &manifest).unwrap();
    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 8, "{refused:?}");
    assert_eq!(refused.reason(), "file-name-not-allowed");
    assert_eq!(snapshot(&target), before);
}

#[test]
fn a_non_empty_target_is_refused_and_left_alone() {
    let source = temp_dir("ne-source");
    let bundle = temp_dir("ne-bundle");
    let target = temp_dir("ne-target");
    seed_state(&source, true);
    assert_eq!(export(&source, &bundle).code, 0);

    fs::write(target.join("memory.fasti"), b"already here\n").unwrap();
    let before = snapshot(&target);

    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 15, "{refused:?}");
    assert_eq!(refused.reason(), "target-not-empty");
    assert_eq!(
        snapshot(&target),
        before,
        "a refused import must not touch the target"
    );

    // A zero-length target file is empty, so it is accepted.
    fs::write(target.join("memory.fasti"), b"").unwrap();
    assert_eq!(import(&bundle, &target).code, 0);
}

#[test]
fn a_missing_directory_is_refused() {
    let source = temp_dir("dir-source");
    seed_state(&source, true);
    let bundle = temp_dir("dir-bundle");
    let target = temp_dir("dir-target");

    let refused = export(&source, &bundle.join("nope"));
    assert_eq!(refused.refused_code(), 1, "{refused:?}");
    assert_eq!(refused.reason(), "bundle-dir-missing");

    let refused = export(&source.join("nope"), &bundle);
    assert_eq!(refused.refused_code(), 0, "{refused:?}");
    assert_eq!(refused.reason(), "source-dir-missing");

    // The bundle exists but has no manifest yet, so the manifest check fires
    // before the target is ever looked at.
    let refused = import(&bundle, &target);
    assert_eq!(refused.refused_code(), 3, "{refused:?}");
    assert_eq!(refused.reason(), "manifest-missing");

    let refused = import(&bundle, &target.join("nope"));
    assert_eq!(refused.refused_code(), 3, "{refused:?}");

    let refused = import(&bundle.join("nope"), &target);
    assert_eq!(refused.refused_code(), 1, "{refused:?}");
    assert_eq!(refused.reason(), "bundle-dir-missing");

    assert_eq!(export(&source, &bundle).code, 0);
    let refused = import(&bundle, &target.join("nope"));
    assert_eq!(refused.refused_code(), 14, "{refused:?}");
    assert_eq!(refused.reason(), "target-dir-missing");

    // Exporting twice into the same bundle is refused rather than overwriting.
    let refused = export(&source, &bundle);
    assert_eq!(refused.refused_code(), 2, "{refused:?}");
    assert_eq!(refused.reason(), "bundle-not-empty");
}

#[test]
fn migration_stays_outside_the_frozen_crate_boundary() {
    // Capability boundary: the script may only reach the standard library
    // modules it needs to copy bytes. No clock, no network, no subprocess, no
    // store port, no runtime object.
    let script = fs::read_to_string(script_path()).unwrap();
    let mut imported: Vec<&str> = Vec::new();
    for line in script.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("import ") {
            imported.push(rest.split_whitespace().next().unwrap());
        } else if let Some(rest) = trimmed.strip_prefix("from ") {
            imported.push(rest.split_whitespace().next().unwrap());
        }
    }
    imported.sort();
    imported.dedup();
    assert_eq!(
        imported,
        ["__future__", "argparse", "os", "sys"],
        "migration may only import these modules"
    );

    // No store port, no runtime object and no key material.
    let code = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<&str>>()
        .join("\n");
    for forbidden in [
        "FileMemoryStore",
        "FileGoalStore",
        "FileLearningStore",
        "Runtime",
        "api_key",
        "password",
        "authorization",
        "subprocess",
        "socket",
        "urllib",
        "requests",
    ] {
        assert!(
            !contains_identifier(&code, forbidden),
            "migration must not reference {forbidden}"
        );
    }

    // No crate source may have learned about migration.
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for entry in fs::read_dir(&crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if !src.is_dir() {
            continue;
        }
        for file in fs::read_dir(&src).unwrap() {
            let path = file.unwrap().path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            assert!(
                !contains_identifier(&text, "export_state")
                    && !contains_identifier(&text, "import_state")
                    && !contains_identifier(&text, "MIGRATION_STATE_FILES"),
                "{} must not know about migration",
                path.display()
            );
        }
    }

    // The allowlist is the closed set of four files, and the real goal file is
    // the plural spelling used by the composition root.
    assert_eq!(
        STATE_FILES,
        [
            "memory.fasti",
            "memory.fasti.tasks",
            "goals.fasti",
            "learning.fasti"
        ]
    );
    let autonomy = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fasti-autonomy")
            .join("src")
            .join("lib.rs"),
    )
    .unwrap();
    assert!(autonomy.contains("config.state_dir.join(\"goals.fasti\")"));

    // The maintenance journal really is the memory path plus `.tasks`.
    let ports = core_source("ports.rs");
    assert!(ports.contains("journal_name.push(\".tasks\")"));

    // Ports, placeholders, dependencies and event kinds are unchanged.
    let contracts = fasti_core::port_contracts::all_port_contracts();
    assert_eq!(contracts.len(), 10);
    let placeholder: Vec<&str> = contracts
        .iter()
        .filter(|contract| contract.status == fasti_core::port_contracts::PortStatus::Placeholder)
        .map(|contract| contract.name)
        .collect();
    assert_eq!(placeholder, ["SelfSocialPort", "ModelPort"]);

    let manifest_toml = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fasti-core")
            .join("Cargo.toml"),
    )
    .unwrap();
    let dependencies = manifest_toml
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split('[').next())
        .unwrap_or_default();
    assert!(dependencies.trim().is_empty());

    let event_source = core_source("event.rs");
    let mut kinds: Vec<u16> = Vec::new();
    for line in event_source.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pub const KIND_") {
            let value = rest
                .split_once(": u16 = ")
                .expect("kind constant")
                .1
                .trim_end_matches(';')
                .parse::<u16>()
                .expect("kind value");
            kinds.push(value);
        }
    }
    assert_eq!(kinds.iter().copied().max().unwrap(), 55);
}
