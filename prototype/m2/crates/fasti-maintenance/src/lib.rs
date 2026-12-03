use std::path::{Path, PathBuf};

use fasti_core::{FileMemoryStore, PortError};

pub mod supervisor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResumeSummary {
    pub applied: usize,
    pub duplicates: usize,
    pub journal_error: Option<PortError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerStatus {
    pub last_task_id: u64,
    pub pending: usize,
    pub journal_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestOutcome {
    Continue(String),
    Quit(String),
}

#[derive(Debug)]
pub struct MaintenanceWorker {
    store: FileMemoryStore,
}

impl MaintenanceWorker {
    /// Opens the store and resumes any pending maintenance before serving requests.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PortError> {
        let mut store = FileMemoryStore::new(path)?;
        let resumed = store.resume_maintenance_batch()?;
        if let Some(error) = resumed.journal_error {
            return Err(error);
        }
        Ok(Self { store })
    }

    pub fn accept(&mut self, task_ids: &[u64]) -> Result<usize, PortError> {
        let before = self.store.pending_maintenance_tasks().len();
        self.store.accept_maintenance_batch(task_ids)?;
        Ok(self.store.pending_maintenance_tasks().len() - before)
    }

    pub fn resume(&mut self) -> Result<ResumeSummary, PortError> {
        let resumed = self.store.resume_maintenance_batch()?;
        let applied = resumed
            .outcomes
            .iter()
            .filter(|outcome| !outcome.duplicate)
            .count();
        Ok(ResumeSummary {
            applied,
            duplicates: resumed.outcomes.len() - applied,
            journal_error: resumed.journal_error,
        })
    }

    pub fn compact(&mut self) -> Result<bool, PortError> {
        self.store.compact_maintenance_journal()
    }

    pub fn status(&self) -> WorkerStatus {
        let journal_path = maintenance_journal_path(self.store.path());
        let journal_bytes = std::fs::metadata(journal_path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        WorkerStatus {
            last_task_id: self.store.last_task_id(),
            pending: self.store.pending_maintenance_tasks().len(),
            journal_bytes,
        }
    }

    pub fn handle_line(&mut self, line: &str) -> RequestOutcome {
        let mut parts = line.splitn(2, '\t');
        let command = parts.next().unwrap_or("").trim();
        let argument = parts.next().unwrap_or("").trim();
        match command {
            "accept" => match parse_task_ids(argument) {
                Ok(task_ids) => match self.accept(&task_ids) {
                    Ok(accepted) => RequestOutcome::Continue(format!(
                        "ok\taccepted={accepted}\tpending={}",
                        self.status().pending
                    )),
                    Err(error) => protocol_error(error),
                },
                Err(()) => RequestOutcome::Continue("err\tinvalid_task".to_string()),
            },
            "resume" => match self.resume() {
                Ok(summary) => RequestOutcome::Continue(format!(
                    "ok\tapplied={}\tduplicates={}\tjournal_error={}",
                    summary.applied,
                    summary.duplicates,
                    summary.journal_error.map(|error| error.code()).unwrap_or(0)
                )),
                Err(error) => protocol_error(error),
            },
            "compact" => match self.compact() {
                Ok(compacted) => {
                    RequestOutcome::Continue(format!("ok\tcompacted={}", u8::from(compacted)))
                }
                Err(error) => protocol_error(error),
            },
            "status" => {
                let status = self.status();
                RequestOutcome::Continue(format!(
                    "ok\tlast_task_id={}\tpending={}\tjournal_bytes={}",
                    status.last_task_id, status.pending, status.journal_bytes
                ))
            }
            "health" => RequestOutcome::Continue("ok\thealth".to_string()),
            "quit" => RequestOutcome::Quit("ok\tbye".to_string()),
            "" => RequestOutcome::Continue("err\tinvalid_command".to_string()),
            _ => RequestOutcome::Continue("err\tinvalid_command".to_string()),
        }
    }
}

fn parse_task_ids(argument: &str) -> Result<Vec<u64>, ()> {
    if argument.is_empty() {
        return Ok(Vec::new());
    }
    argument
        .split(',')
        .map(|value| value.parse::<u64>().map_err(|_| ()))
        .collect()
}

fn protocol_error(error: PortError) -> RequestOutcome {
    RequestOutcome::Continue(format!("err\t{}", error.code()))
}

fn maintenance_journal_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tasks");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fasti_core::{MemoryKind, MemoryRecord, MemoryStorePort};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path() -> PathBuf {
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fasti-maintenance-worker-{}-{counter}.mem",
            std::process::id()
        ))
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
    fn protocol_handles_accept_resume_compact_status_and_quit() {
        let path = temp_path();
        let mut worker = MaintenanceWorker::open(&path).unwrap();
        worker.store.write(record()).unwrap();
        assert_eq!(
            worker.handle_line("accept\t1,2"),
            RequestOutcome::Continue("ok\taccepted=2\tpending=2".to_string())
        );
        assert_eq!(
            worker.handle_line("resume"),
            RequestOutcome::Continue("ok\tapplied=2\tduplicates=0\tjournal_error=0".to_string())
        );
        assert_eq!(
            worker.handle_line("compact"),
            RequestOutcome::Continue("ok\tcompacted=1".to_string())
        );
        assert_eq!(
            worker.handle_line("status"),
            RequestOutcome::Continue("ok\tlast_task_id=2\tpending=0\tjournal_bytes=23".to_string())
        );
        assert_eq!(
            worker.handle_line("health"),
            RequestOutcome::Continue("ok\thealth".to_string())
        );
        assert_eq!(
            worker.handle_line("quit"),
            RequestOutcome::Quit("ok\tbye".to_string())
        );
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(maintenance_journal_path(&path));
    }

    #[test]
    fn open_resumes_pending_tasks_before_serving() {
        let path = temp_path();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store.write(record()).unwrap();
            store.accept_maintenance_batch(&[1, 2]).unwrap();
        }
        let worker = MaintenanceWorker::open(&path).unwrap();
        assert_eq!(worker.status().last_task_id, 2);
        assert_eq!(worker.status().pending, 0);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(maintenance_journal_path(&path));
    }

    #[test]
    fn protocol_rejects_invalid_commands_and_task_lists() {
        let path = temp_path();
        let mut worker = MaintenanceWorker::open(&path).unwrap();
        assert_eq!(
            worker.handle_line("unknown"),
            RequestOutcome::Continue("err\tinvalid_command".to_string())
        );
        assert_eq!(
            worker.handle_line("accept\t1,nope"),
            RequestOutcome::Continue("err\tinvalid_task".to_string())
        );
        assert_eq!(
            worker.handle_line("accept\t0"),
            RequestOutcome::Continue("err\t7".to_string())
        );
        let _ = std::fs::remove_file(&path);
    }
}
