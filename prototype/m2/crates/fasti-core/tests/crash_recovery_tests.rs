use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use fasti_core::{FileMemoryStore, MemoryKind, MemoryRecord, MemoryStorePort};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn record() -> MemoryRecord {
    MemoryRecord {
        id: 1,
        time_ns: 0,
        kind: MemoryKind::Semantic,
        content: 10,
        strength_bp: 5_000,
        evidence_id: 101,
        parent_event_id: 11,
        relation_key: 0,
    }
}

fn paths(stage: &str) -> (PathBuf, PathBuf) {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fasti-m13-{stage}-{}-{counter}.mem",
        std::process::id()
    ));
    let ready = std::env::temp_dir().join(format!(
        "fasti-m13-{stage}-{}-{counter}.ready",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
    let _ = std::fs::remove_file(&ready);
    (path, ready)
}

fn sidecar(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tasks");
    PathBuf::from(name)
}

fn cleanup(path: &Path, ready: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(sidecar(path));
    let _ = std::fs::remove_file(ready);
}

fn wait_until_ready(child: &mut Child, ready: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.exists() {
        if let Some(status) = child.try_wait().expect("failed to poll child") {
            panic!("crash-drill child exited before ready: {status}");
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("timed out waiting for crash-drill child ready file");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn kill_child(stage: &str, path: &Path, ready: &Path) {
    let mut child = Command::new(std::env::current_exe().expect("current test executable"))
        .args(["--exact", "crash_drill_child", "--nocapture"])
        .env("FASTI_CRASH_DRILL_STAGE", stage)
        .env("FASTI_CRASH_DRILL_PATH", path)
        .env("FASTI_CRASH_DRILL_READY", ready)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn crash-drill child");
    wait_until_ready(&mut child, ready);
    child.kill().expect("kill crash-drill child");
    let status = child.wait().expect("wait for crash-drill child");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(9), "expected SIGKILL on Linux");
    }
    #[cfg(not(unix))]
    assert!(!status.success(), "expected forced child termination");
}

#[test]
fn crash_drill_child() {
    let stage = match std::env::var("FASTI_CRASH_DRILL_STAGE") {
        Ok(stage) => stage,
        Err(_) => return,
    };
    let path = PathBuf::from(std::env::var_os("FASTI_CRASH_DRILL_PATH").unwrap());
    let ready = PathBuf::from(std::env::var_os("FASTI_CRASH_DRILL_READY").unwrap());
    let mut store = FileMemoryStore::new(&path).unwrap();
    store.write(record()).unwrap();
    store.accept_maintenance_batch(&[1, 2]).unwrap();
    match stage.as_str() {
        "accept" => {}
        "commit" => {
            store.consolidate_batch(&[1, 2]).unwrap();
        }
        "complete" => {
            store.resume_maintenance_batch().unwrap();
        }
        "compact-before" => {
            store.resume_maintenance_batch().unwrap();
        }
        "compact-after" => {
            store.resume_maintenance_batch().unwrap();
            assert!(store.compact_maintenance_journal().unwrap());
        }
        other => panic!("unknown crash-drill stage: {other}"),
    }
    std::fs::write(&ready, stage).unwrap();
    thread::sleep(Duration::from_secs(60));
}

#[test]
fn crash_after_accept_resumes_once() {
    let (path, ready) = paths("accept");
    kill_child("accept", &path, &ready);
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V1\nA,1\nA,2\n"
    );

    let mut store = FileMemoryStore::new(&path).unwrap();
    assert_eq!(store.pending_maintenance_tasks(), vec![1, 2]);
    assert_eq!(store.last_task_id(), 0);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 5_000);
    let resumed = store.resume_maintenance_batch().unwrap();
    assert_eq!(resumed.journal_error, None);
    assert!(resumed.outcomes.iter().all(|outcome| !outcome.duplicate));
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    assert!(store.pending_maintenance_tasks().is_empty());
    println!("crash_stage=accept killed=true pending_before=2 checkpoint_before=0 applied=2 duplicates=0 strength_after=7000");
    cleanup(&path, &ready);
}

#[test]
fn crash_after_commit_before_completion_is_idempotent() {
    let (path, ready) = paths("commit");
    kill_child("commit", &path, &ready);
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V1\nA,1\nA,2\n"
    );

    let mut store = FileMemoryStore::new(&path).unwrap();
    assert_eq!(store.pending_maintenance_tasks(), vec![1, 2]);
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    let resumed = store.resume_maintenance_batch().unwrap();
    assert_eq!(resumed.journal_error, None);
    assert!(resumed.outcomes.iter().all(|outcome| outcome.duplicate));
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    assert!(store.pending_maintenance_tasks().is_empty());
    println!("crash_stage=commit killed=true pending_before=2 checkpoint_before=2 applied=0 duplicates=2 strength_after=7000");
    cleanup(&path, &ready);
}

#[test]
fn crash_after_completion_has_no_pending_work() {
    let (path, ready) = paths("complete");
    kill_child("complete", &path, &ready);
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V1\nA,1\nA,2\nC,1\nC,2\n"
    );

    let mut store = FileMemoryStore::new(&path).unwrap();
    assert!(store.pending_maintenance_tasks().is_empty());
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    let resumed = store.resume_maintenance_batch().unwrap();
    assert_eq!(resumed.journal_error, None);
    assert!(resumed.outcomes.is_empty());
    println!("crash_stage=complete killed=true pending_before=0 checkpoint_before=2 applied=0 duplicates=0 strength_after=7000");
    cleanup(&path, &ready);
}

#[test]
fn crash_before_journal_compaction_recovers_and_compacts() {
    let (path, ready) = paths("compact-before");
    kill_child("compact-before", &path, &ready);
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V1\nA,1\nA,2\nC,1\nC,2\n"
    );

    let mut store = FileMemoryStore::new(&path).unwrap();
    assert!(store.pending_maintenance_tasks().is_empty());
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    assert!(store.compact_maintenance_journal().unwrap());
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V2,2\n"
    );
    println!("crash_stage=compact-before killed=true pending_before=0 checkpoint_before=2 compacted=true strength_after=7000");
    cleanup(&path, &ready);
}

#[test]
fn crash_after_journal_compaction_keeps_compact_state() {
    let (path, ready) = paths("compact-after");
    kill_child("compact-after", &path, &ready);
    assert_eq!(
        std::fs::read_to_string(sidecar(&path)).unwrap(),
        "FASTI-MAINTENANCE-V2,2\n"
    );

    let mut store = FileMemoryStore::new(&path).unwrap();
    assert!(store.pending_maintenance_tasks().is_empty());
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    assert!(!store.compact_maintenance_journal().unwrap());
    let resumed = store.resume_maintenance_batch().unwrap();
    assert_eq!(resumed.journal_error, None);
    assert!(resumed.outcomes.is_empty());
    println!("crash_stage=compact-after killed=true pending_before=0 checkpoint_before=2 compacted=false strength_after=7000");
    cleanup(&path, &ready);
}
