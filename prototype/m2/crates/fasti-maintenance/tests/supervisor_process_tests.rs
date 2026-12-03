use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fasti_core::{FileMemoryStore, MemoryKind, MemoryRecord, MemoryStorePort};
use fasti_maintenance::supervisor::{read_status_file, status_path};

static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct SupervisorProcess {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    logs: Arc<Mutex<Vec<String>>>,
}

impl SupervisorProcess {
    fn spawn(memory_file: &Path, worker: &Path) -> Self {
        Self::spawn_with_config(memory_file, worker, &[], &[])
    }

    fn spawn_with_config(
        memory_file: &Path,
        worker: &Path,
        extra_args: &[&str],
        envs: &[(&str, &str)],
    ) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fasti-maintenance-supervisor"));
        command
            .arg("--worker")
            .arg(worker)
            .arg("--memory-file")
            .arg(memory_file)
            .args([
                "--health-interval-ms",
                "50",
                "--health-timeout-ms",
                "300",
                "--startup-grace-ms",
                "600",
                "--restart-initial-ms",
                "500",
                "--restart-max-ms",
                "500",
                "--max-restarts",
                "3",
                "--restart-window-ms",
                "5000",
                "--stable-reset-ms",
                "1000",
            ])
            .args(extra_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("spawn maintenance supervisor");
        let input = child.stdin.take().expect("supervisor stdin");
        let output = BufReader::new(child.stdout.take().expect("supervisor stdout"));
        let stderr = child.stderr.take().expect("supervisor stderr");
        let logs = Arc::new(Mutex::new(Vec::new()));
        let log_sink = logs.clone();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(line) => log_sink.lock().unwrap().push(line),
                    Err(_) => break,
                }
            }
        });
        Self {
            child,
            input,
            output,
            logs,
        }
    }

    fn request(&mut self, line: &str) -> String {
        writeln!(self.input, "{line}").expect("write supervisor request");
        self.input.flush().expect("flush supervisor request");
        let mut response = String::new();
        self.output
            .read_line(&mut response)
            .expect("read supervisor response");
        response.trim_end().to_string()
    }

    fn wait_timeout(&mut self, timeout: Duration) -> std::process::ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait().expect("poll supervisor") {
                return status;
            }
            if Instant::now() >= deadline {
                panic!("supervisor did not exit within {timeout:?}");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn wait_for_log(&self, needle: &str, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            if self
                .logs
                .lock()
                .unwrap()
                .iter()
                .any(|line| line.contains(needle))
            {
                return;
            }
            if Instant::now() >= deadline {
                panic!(
                    "log {needle:?} not found; logs={:?}",
                    self.logs.lock().unwrap()
                );
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn worker_pid(&self, generation: u64) -> u32 {
        let marker = format!("event=worker_started\tgeneration={generation}\t");
        self.logs
            .lock()
            .unwrap()
            .iter()
            .find_map(|line| {
                if !line.contains(&marker) {
                    return None;
                }
                line.split('\t')
                    .find_map(|field| field.strip_prefix("pid="))
                    .and_then(|value| value.parse::<u32>().ok())
            })
            .unwrap_or_else(|| panic!("worker pid for generation {generation} not found"))
    }

    fn log_count(&self, needle: &str) -> usize {
        self.logs
            .lock()
            .unwrap()
            .iter()
            .filter(|line| line.contains(needle))
            .count()
    }

    fn quit(&mut self) {
        assert_eq!(self.request("quit"), "ok\tbye");
        let status = self.wait_timeout(Duration::from_secs(5));
        assert!(status.success(), "supervisor exited with {status}");
    }
}

impl Drop for SupervisorProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn temp_path(label: &str) -> PathBuf {
    let counter = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-supervisor-{label}-{}-{counter}",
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

fn initialize_memory(path: &Path) {
    let mut store = FileMemoryStore::new(path).unwrap();
    store.write(record()).unwrap();
}

#[cfg(unix)]
fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn supervisor_does_not_restart_after_clean_quit() {
    let path = temp_path("clean");
    initialize_memory(&path);
    let mut supervisor =
        SupervisorProcess::spawn(&path, Path::new(env!("CARGO_BIN_EXE_fasti-maintenance")));
    assert_eq!(
        supervisor.request("status"),
        "ok\tlast_task_id=0\tpending=0\tjournal_bytes=0"
    );
    supervisor.quit();
    assert_eq!(supervisor.log_count("event=worker_started"), 1);
    assert!(supervisor
        .logs
        .lock()
        .unwrap()
        .iter()
        .any(|line| line.contains("event=worker_exited") && line.contains("code=0")));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
}

#[cfg(unix)]
#[test]
fn supervisor_restarts_after_sigkill_and_resumes_pending_tasks() {
    let path = temp_path("sigkill");
    initialize_memory(&path);
    let mut supervisor =
        SupervisorProcess::spawn(&path, Path::new(env!("CARGO_BIN_EXE_fasti-maintenance")));
    assert_eq!(
        supervisor.request("accept\t1,2"),
        "ok\taccepted=2\tpending=2"
    );
    let pid = supervisor.worker_pid(1);
    let status = Command::new("kill")
        .arg("-KILL")
        .arg(pid.to_string())
        .status()
        .expect("send SIGKILL to worker");
    assert!(status.success());

    supervisor.wait_for_log("event=worker_started\tgeneration=2", Duration::from_secs(5));
    let response = supervisor.request("status");
    assert!(response.starts_with("ok\tlast_task_id=2\tpending=0\tjournal_bytes="));
    let status_json = read_status_file(&path).unwrap();
    assert!(status_json.contains("\"state\":\"running\""));
    assert!(status_json.contains("\"generation\":2"));
    assert!(status_json.contains("\"worker_alive\":true"));
    assert!(status_json.contains("\"restarts\":1"));
    assert!(status_json.contains("restart_scheduled"));
    assert!(status_json.contains("\"last_recovery_ms\":"));
    let status_output = Command::new(env!("CARGO_BIN_EXE_fasti-maintenance-status"))
        .arg("--memory-file")
        .arg(&path)
        .output()
        .expect("query supervisor status");
    assert!(status_output.status.success());
    assert!(String::from_utf8_lossy(&status_output.stdout).contains("\"generation\":2"));
    supervisor.quit();

    assert!(supervisor
        .logs
        .lock()
        .unwrap()
        .iter()
        .any(|line| line.contains("event=worker_exited") && line.contains("signal=9")));
    let store = FileMemoryStore::new(&path).unwrap();
    assert_eq!(store.last_task_id(), 2);
    assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
    let _ = std::fs::remove_file(status_path(&path));
}

#[cfg(unix)]
#[test]
fn supervisor_retries_startup_failure_then_recovers() {
    let path = temp_path("startup");
    initialize_memory(&path);
    let wrapper = temp_path("startup-worker.sh");
    let ready = temp_path("startup-ready");
    write_script(
        &wrapper,
        "#!/bin/sh\nif [ ! -f \"$FASTI_TEST_READY\" ]; then exit 1; fi\nexec \"$FASTI_TEST_WORKER\" \"$1\"\n",
    );
    let worker = env!("CARGO_BIN_EXE_fasti-maintenance");
    let ready_value = ready.to_string_lossy().into_owned();
    let mut supervisor = SupervisorProcess::spawn_with_config(
        &path,
        &wrapper,
        &[],
        &[
            ("FASTI_TEST_READY", &ready_value),
            ("FASTI_TEST_WORKER", worker),
        ],
    );
    supervisor.wait_for_log("event=restart_scheduled", Duration::from_secs(3));
    std::fs::write(&ready, b"ready").unwrap();
    supervisor.wait_for_log("event=worker_started\tgeneration=2", Duration::from_secs(3));
    assert_eq!(
        supervisor.request("status"),
        "ok\tlast_task_id=0\tpending=0\tjournal_bytes=0"
    );
    supervisor.quit();
    let _ = std::fs::remove_file(&wrapper);
    let _ = std::fs::remove_file(&ready);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(sidecar(&path));
}

#[cfg(unix)]
#[test]
fn supervisor_restarts_a_worker_that_stops_answering_health_checks() {
    let path = temp_path("health");
    let fake_worker = temp_path("health-worker.sh");
    write_script(
        &fake_worker,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  if [ \"$line\" = \"status\" ]; then printf 'ok\\tlast_task_id=0\\tpending=0\\tjournal_bytes=0\\n'; fi\ndone\n",
    );
    let mut supervisor = SupervisorProcess::spawn_with_config(
        &path,
        &fake_worker,
        &[
            "--health-interval-ms",
            "20",
            "--health-timeout-ms",
            "100",
            "--startup-grace-ms",
            "100",
            "--restart-initial-ms",
            "500",
            "--restart-max-ms",
            "500",
            "--max-restarts",
            "1",
        ],
        &[],
    );
    let status = supervisor.wait_timeout(Duration::from_secs(5));
    assert!(!status.success());
    assert!(supervisor.log_count("event=worker_unhealthy") >= 2);
    assert!(supervisor.log_count("event=supervisor_failed") >= 1);
    let _ = std::fs::remove_file(&fake_worker);
}

#[cfg(unix)]
#[test]
fn supervisor_escalates_repeated_startup_crashes_without_tight_loop() {
    let path = temp_path("crash-loop");
    let fake_worker = temp_path("crash-worker.sh");
    write_script(&fake_worker, "#!/bin/sh\nexit 1\n");
    let mut supervisor = SupervisorProcess::spawn_with_config(
        &path,
        &fake_worker,
        &[
            "--restart-initial-ms",
            "500",
            "--restart-max-ms",
            "500",
            "--max-restarts",
            "2",
            "--restart-window-ms",
            "5000",
        ],
        &[],
    );
    let started = Instant::now();
    let status = supervisor.wait_timeout(Duration::from_secs(5));
    let elapsed = started.elapsed();
    assert!(!status.success());
    assert!(
        elapsed >= Duration::from_millis(900),
        "restart backoff was too fast: {elapsed:?}"
    );
    assert_eq!(supervisor.log_count("event=worker_started"), 3);
    assert_eq!(supervisor.log_count("event=supervisor_failed"), 1);
    let status_json = read_status_file(&path).unwrap();
    assert!(status_json.contains("\"state\":\"failed\""));
    assert!(status_json.contains("\"restarts\":2"));
    assert!(status_json.contains("\"last_failure\":\"fasti-supervisor"));
    let _ = std::fs::remove_file(&fake_worker);
    let _ = std::fs::remove_file(status_path(&path));
}
