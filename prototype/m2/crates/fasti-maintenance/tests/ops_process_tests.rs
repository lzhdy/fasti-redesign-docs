#[cfg(unix)]
mod unix {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::Duration;

    use fasti_core::FileMemoryStore;
    use fasti_maintenance::supervisor::read_status_file;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct Cleanup {
        pid_file: PathBuf,
        paths: Vec<PathBuf>,
    }

    impl Drop for Cleanup {
        fn drop(&mut self) {
            if let Ok(text) = std::fs::read_to_string(&self.pid_file) {
                if let Ok(pid) = text.trim().parse::<u32>() {
                    unsafe {
                        libc::kill(pid as i32, libc::SIGKILL);
                    }
                }
            }
            for path in &self.paths {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    fn temp_path(label: &str) -> PathBuf {
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fasti-maintenancectl-{label}-{}-{counter}",
            std::process::id()
        ))
    }

    fn run_ctl(action: &str, memory_file: &Path, pid_file: &Path, log_file: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fasti-maintenancectl"))
            .arg(action)
            .arg("--memory-file")
            .arg(memory_file)
            .arg("--pid-file")
            .arg(pid_file)
            .arg("--log-file")
            .arg(log_file)
            .output()
            .expect("run fasti-maintenancectl")
    }

    #[test]
    fn maintenancectl_starts_queries_and_stops_detached_supervisor() {
        let memory_file = temp_path("memory.mem");
        let pid_file = temp_path("supervisor.pid");
        let log_file = temp_path("supervisor.log");
        FileMemoryStore::new(&memory_file).unwrap();
        let status_file = fasti_maintenance::supervisor::status_path(&memory_file);
        let _cleanup = Cleanup {
            pid_file: pid_file.clone(),
            paths: vec![
                memory_file.clone(),
                pid_file.clone(),
                log_file.clone(),
                status_file.clone(),
            ],
        };

        let started = run_ctl("start", &memory_file, &pid_file, &log_file);
        assert!(
            started.status.success(),
            "start failed: {}",
            String::from_utf8_lossy(&started.stderr)
        );
        assert!(String::from_utf8_lossy(&started.stdout).contains("started\tpid="));
        assert!(pid_file.is_file());

        let status = run_ctl("status", &memory_file, &pid_file, &log_file);
        assert!(status.status.success());
        let status_json = String::from_utf8_lossy(&status.stdout);
        assert!(status_json.contains("\"state\":\"running\""));
        assert!(status_json.contains("\"worker_alive\":true"));
        assert!(read_status_file(&memory_file)
            .unwrap()
            .contains("\"generation\":1"));

        let duplicate = run_ctl("start", &memory_file, &pid_file, &log_file);
        assert!(!duplicate.status.success());
        assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already running"));

        let stopped = run_ctl("stop", &memory_file, &pid_file, &log_file);
        assert!(
            stopped.status.success(),
            "stop failed: {}",
            String::from_utf8_lossy(&stopped.stderr)
        );
        assert!(String::from_utf8_lossy(&stopped.stdout).contains("stopped\tpid="));
        assert!(!pid_file.exists());
        let stopped_status = read_status_file(&memory_file).unwrap();
        assert!(stopped_status.contains("\"state\":\"stopped\""));
        assert!(stopped_status.contains("\"worker_alive\":false"));

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let status = run_ctl("status", &memory_file, &pid_file, &log_file);
            if status.status.success()
                && String::from_utf8_lossy(&status.stdout).contains("\"state\":\"stopped\"")
            {
                break;
            }
            if std::time::Instant::now() >= deadline {
                panic!("status did not settle to stopped");
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
