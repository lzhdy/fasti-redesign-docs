use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use fasti_core::{FileMemoryStore, MemoryKind, MemoryRecord, MemoryStorePort};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct WorkerProcess {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl WorkerProcess {
    fn spawn(path: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_fasti-maintenance"))
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn maintenance worker");
        let input = child.stdin.take().expect("worker stdin");
        let output = BufReader::new(child.stdout.take().expect("worker stdout"));
        Self {
            child,
            input,
            output,
        }
    }

    fn request(&mut self, line: &str) -> String {
        writeln!(self.input, "{line}").expect("write worker request");
        self.input.flush().expect("flush worker request");
        let mut response = String::new();
        self.output
            .read_line(&mut response)
            .expect("read worker response");
        response.trim_end().to_string()
    }

    fn quit(mut self) {
        assert_eq!(self.request("quit"), "ok\tbye");
        let status = self.child.wait().expect("wait for worker");
        assert!(status.success(), "worker exited with {status}");
    }

    fn kill(&mut self) {
        self.child.kill().expect("kill maintenance worker");
        let status = self.child.wait().expect("wait for killed worker");
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(status.signal(), Some(9), "expected SIGKILL on Linux");
        }
        #[cfg(not(unix))]
        assert!(!status.success(), "expected forced worker termination");
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn temp_path() -> PathBuf {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-maintenance-process-{}-{counter}.mem",
        std::process::id()
    ))
}

fn sidecar(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tasks");
    PathBuf::from(name)
}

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

#[test]
fn worker_process_accepts_resumes_compacts_and_reports_status() {
    let path = temp_path();
    {
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record()).unwrap();
    }
    let mut worker = WorkerProcess::spawn(&path);
    assert_eq!(
        worker.request("status"),
        "ok\tlast_task_id=0\tpending=0\tjournal_bytes=0"
    );
    assert_eq!(worker.request("accept\t1,2"), "ok\taccepted=2\tpending=2");
    assert_eq!(
        worker.request("resume"),
        "ok\tapplied=2\tduplicates=0\tjournal_error=0"
    );
    let status = worker.request("status");
    assert!(status.starts_with("ok\tlast_task_id=2\tpending=0\tjournal_bytes="));
    assert_eq!(worker.request("compact"), "ok\tcompacted=1");
    worker.quit();

    let store = FileMemoryStore::new(&path).unwrap();
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
}

#[test]
fn worker_restart_after_sigkill_auto_resumes_pending_tasks() {
    let path = temp_path();
    {
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record()).unwrap();
    }
    let mut worker = WorkerProcess::spawn(&path);
    assert_eq!(worker.request("accept\t1,2"), "ok\taccepted=2\tpending=2");
    worker.kill();
    drop(worker);

    let mut restarted = WorkerProcess::spawn(&path);
    let status = restarted.request("status");
    assert!(status.starts_with("ok\tlast_task_id=2\tpending=0\tjournal_bytes="));
    restarted.quit();

    let store = FileMemoryStore::new(&path).unwrap();
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
}

#[test]
fn detached_worker_stays_alive_after_stdin_closes() {
    let path = temp_path();
    let mut child = Command::new(env!("CARGO_BIN_EXE_fasti-maintenance"))
        .arg(&path)
        .arg("--detached")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn detached maintenance worker");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        child.try_wait().expect("poll detached worker").is_none(),
        "detached worker exited after stdin closed"
    );
    child.kill().expect("kill detached worker");
    let _ = child.wait();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
}
