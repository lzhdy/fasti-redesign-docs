//! M49.1 static alignment contracts: the backup drill must cover exactly the
//! same closed set of files as the migration tool, and the maintenance journal
//! must stay out of crate sources.
//!
//! These are static scans only: no state file is written, no store port is
//! opened, no runtime object is constructed and no process is spawned. The
//! behavioural drill itself stays outside `cargo test` because it builds the
//! release binary; it is run by hand and its readings are recorded in
//! `docs/M49.1-WORK-ORDERS.md` §8.
//!
//! Why static: the gap this milestone closes is a *list* drifting away from
//! another list. A scan is the cheapest check that cannot rot silently.

use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn script(name: &str) -> String {
    fs::read_to_string(workspace_root().join("scripts").join(name)).unwrap()
}

fn crate_source(relative: &str) -> String {
    fs::read_to_string(workspace_root().join("crates").join(relative)).unwrap()
}

/// `NAME=(a b c)` in bash → `["a", "b", "c"]`.
fn bash_array(source: &str, name: &str) -> Vec<String> {
    let marker = format!("{name}=(");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("{name} is not declared"))
        + marker.len();
    let end = start
        + source[start..]
            .find(')')
            .unwrap_or_else(|| panic!("{name} is not closed"));
    source[start..end]
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// `STATE_FILES = [ "a", "b" ]` in python → `["a", "b"]`.
fn python_list(source: &str, name: &str) -> Vec<String> {
    let marker = format!("{name} = [");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("{name} is not declared"))
        + marker.len();
    let end = start
        + source[start..]
            .find(']')
            .unwrap_or_else(|| panic!("{name} is not closed"));
    source[start..end]
        .split('"')
        .filter(|segment| !segment.trim().is_empty() && segment.trim() != ",")
        .map(|segment| segment.trim().trim_end_matches(',').trim().to_owned())
        .filter(|segment| !segment.is_empty())
        .collect()
}

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|err| panic!("read dir {}: {err}", dir.display()));
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_backup_drill_covers_the_same_closed_set_as_migration() {
    let drill = script("backup-drill.sh");
    let required = bash_array(&drill, "STATE_FILES");
    let optional = bash_array(&drill, "OPTIONAL_STATE_FILES");
    let migration = python_list(&script("migrate.py"), "STATE_FILES");

    assert_eq!(
        required,
        ["memory.fasti", "goals.fasti", "learning.fasti"],
        "the three main state files stay mandatory for the drill"
    );
    assert_eq!(
        optional,
        ["memory.fasti.tasks"],
        "the maintenance journal is the only optional file"
    );

    let mut backup_set: Vec<String> = required.iter().chain(optional.iter()).cloned().collect();
    backup_set.sort();
    let mut migration_set = migration.clone();
    migration_set.sort();
    assert_eq!(
        backup_set, migration_set,
        "backup and migration must agree on the closed set of files"
    );
    assert_eq!(migration.len(), 4);
}

#[test]
fn the_backup_drill_treats_the_journal_as_optional() {
    let drill = script("backup-drill.sh");

    // The journal is only created on the first accepted maintenance batch, so
    // its absence is normal and must not fail the drill.
    let guard = "[[ -f \"${SOURCE_REAL}/${name}\" ]] || fail \"source is missing ${name}; run status first\"";
    let guard_at = drill
        .find(guard)
        .expect("the required-presence guard must still exist");
    let before = &drill[..guard_at];
    let loop_at = before
        .rfind("for name in \"")
        .expect("the guard must sit inside a loop");
    let loop_header = &before[loop_at..];
    let loop_header = &loop_header[..loop_header.find('\n').unwrap()];
    assert_eq!(
        loop_header.trim(),
        "for name in \"${STATE_FILES[@]}\"; do",
        "the presence guard must iterate the required list only"
    );

    // The optional files are detected, never required.
    assert!(drill.contains("JOURNAL_STATE=\"absent\""));
    assert!(drill.contains("BACKUP_FILES+=(\"${name}\")"));
    assert!(drill.contains("journal=${JOURNAL_STATE}"));
}

#[test]
fn the_backup_drill_copies_restores_and_verifies_the_journal() {
    let drill = script("backup-drill.sh");
    let loops = drill
        .matches("for name in \"${BACKUP_FILES[@]}\"; do")
        .count();
    assert_eq!(
        loops, 3,
        "backup, staging and restore must all walk the required + optional set"
    );
    // sha256 verification is manifest driven, so it covers the journal too.
    assert!(drill.contains("while read -r name digest _bytes _header"));
    assert!(drill.contains("done < \"${MANIFEST}\""));
    // The torn-tail drill stays on a main file: a torn journal tail is silently
    // truncated on the next store open and is not a corruption.
    assert!(drill.contains("truncate -s \"$((size - 1))\" \"${DRILL_DIR}/learning.fasti\""));
}

#[test]
fn the_journal_is_never_named_inside_crate_sources() {
    // Naming the journal inside `crates/*/src` would break the M39 assertion
    // that concrete `.fasti` literals stay exactly the frozen set, and the
    // read-only status entry must not learn a fourth name. Tests and scripts
    // are outside that scan range and may name it.
    let mut files = Vec::new();
    collect_rust_files(&workspace_root().join("crates"), &mut files);
    let mut offenders = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(workspace_root())
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if !relative.contains("/src/") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        if text.contains("memory.fasti.tasks") {
            offenders.push(relative);
        }
    }
    assert!(
        offenders.is_empty(),
        "crate sources must not name the maintenance journal: {offenders:?}"
    );
}

#[test]
fn the_journal_is_a_sidecar_of_the_memory_path() {
    // Both derivations append `.tasks` to the memory path: there is no fourth
    // state file, and the maintenance worker reads the same sidecar.
    let ports = crate_source("fasti-core/src/ports.rs");
    assert!(ports.contains("journal_name.push(\".tasks\")"));
    let worker = crate_source("fasti-maintenance/src/lib.rs");
    assert!(worker.contains("name.push(\".tasks\")"));
    assert!(worker.contains("maintenance_journal_path(self.store.path())"));

    // The journal is created lazily: absence means "no accepted batch yet".
    assert!(ports.contains("if !path.exists() {"));
    assert!(ports.contains("MAINTENANCE_JOURNAL_HEADER"));
}

#[test]
fn the_status_entry_still_inspects_only_the_three_main_files() {
    // This pins the honest boundary rather than fixing it: `status` cannot see
    // the journal, so a corrupted journal only surfaces on a real run. Changing
    // this assertion means the status entry changed and the boundary must be
    // re-documented.
    let autonomy = crate_source("fasti-autonomy/src/lib.rs");
    assert!(autonomy.contains("STATUS_STATE_FILES: [status::StateFileSpec; 3]"));
}
