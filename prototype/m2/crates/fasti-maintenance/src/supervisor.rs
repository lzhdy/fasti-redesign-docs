use std::cell::{Ref, RefCell};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MIN_RESTART_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub worker: PathBuf,
    pub memory_file: PathBuf,
    pub health_interval: Duration,
    pub health_timeout: Duration,
    pub startup_grace: Duration,
    pub restart_initial: Duration,
    pub restart_max: Duration,
    pub max_restarts: usize,
    pub restart_window: Duration,
    pub stable_reset: Duration,
    pub max_queued_inputs: usize,
    pub pid_file: Option<PathBuf>,
    pub detached: bool,
}

impl Default for SupervisorConfig {
    fn default() -> Self {
        Self {
            worker: PathBuf::new(),
            memory_file: PathBuf::new(),
            health_interval: Duration::from_secs(1),
            health_timeout: Duration::from_secs(5),
            startup_grace: Duration::from_secs(10),
            restart_initial: MIN_RESTART_DELAY,
            restart_max: Duration::from_secs(5),
            max_restarts: 5,
            restart_window: Duration::from_secs(60),
            stable_reset: Duration::from_secs(60),
            max_queued_inputs: 1024,
            pid_file: None,
            detached: false,
        }
    }
}

#[derive(Debug)]
enum RuntimeEvent {
    Input(String),
    InputClosed,
    Output(String),
    OutputClosed,
}

#[derive(Debug)]
struct RestartState {
    failures: VecDeque<Instant>,
    backoff_step: usize,
}

impl RestartState {
    fn new() -> Self {
        Self {
            failures: VecDeque::new(),
            backoff_step: 0,
        }
    }

    fn prune(&mut self, now: Instant, window: Duration) {
        while let Some(front) = self.failures.front() {
            if now.duration_since(*front) > window {
                self.failures.pop_front();
            } else {
                break;
            }
        }
    }

    fn reset(&mut self) {
        self.failures.clear();
        self.backoff_step = 0;
    }

    fn next_delay(&mut self, now: Instant, config: &SupervisorConfig) -> Duration {
        self.prune(now, config.restart_window);
        let shift = self.backoff_step.min(16) as u32;
        let initial = config.restart_initial.max(MIN_RESTART_DELAY);
        let maximum = config.restart_max.max(initial);
        let exponential = initial.saturating_mul(1u32 << shift).min(maximum);
        self.backoff_step = self.backoff_step.saturating_add(1);
        let jitter_nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let jitter = exponential.mul_f64(f64::from(jitter_nanos % 250_000) / 1_000_000.0);
        (exponential + jitter).min(maximum)
    }
}

fn install_shutdown_flag() -> io::Result<Arc<AtomicBool>> {
    let shutdown = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGINT, SIGTERM};
        signal_hook::flag::register(SIGTERM, shutdown.clone())?;
        signal_hook::flag::register(SIGINT, shutdown.clone())?;
    }
    Ok(shutdown)
}

struct PidFileGuard {
    path: Option<PathBuf>,
    pid: u32,
}

impl PidFileGuard {
    fn new(path: Option<PathBuf>) -> io::Result<Self> {
        let pid = std::process::id();
        if let Some(path) = &path {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, pid.to_string())?;
        }
        Ok(Self { path, pid })
    }
}

impl Drop for PidFileGuard {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            if let Ok(text) = fs::read_to_string(path) {
                if text.trim().parse::<u32>().ok() == Some(self.pid) {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorEvent {
    pub timestamp_ms: u64,
    pub event: String,
    pub generation: u64,
    pub fields: Vec<(String, String)>,
}

impl SupervisorEvent {
    fn new(event: &str, generation: u64, fields: &[(&str, &str)]) -> Self {
        Self {
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            event: event.to_string(),
            generation,
            fields: fields
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect(),
        }
    }

    pub fn line(&self) -> String {
        let mut line = format!(
            "fasti-supervisor\tts_ms={}\tevent={}\tgeneration={}",
            self.timestamp_ms, self.event, self.generation
        );
        for (key, value) in &self.fields {
            line.push('\t');
            line.push_str(key);
            line.push('=');
            line.push_str(value);
        }
        line
    }
}

#[derive(Debug, Clone)]
pub struct AuditLog {
    capacity: usize,
    events: VecDeque<SupervisorEvent>,
    dropped: u64,
}

impl AuditLog {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity,
            events: VecDeque::with_capacity(capacity),
            dropped: 0,
        }
    }

    pub fn record(&mut self, event: SupervisorEvent) -> Result<(), &'static str> {
        if self.capacity == 0 {
            self.dropped = self.dropped.saturating_add(1);
            return Err("audit capacity is zero");
        }
        if self.events.len() == self.capacity {
            self.events.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        self.events.push_back(event);
        Ok(())
    }

    pub fn snapshot(&self) -> Vec<SupervisorEvent> {
        self.events.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn last_failure(&self) -> Option<String> {
        self.events
            .iter()
            .rev()
            .find(|event| {
                matches!(
                    event.event.as_str(),
                    "worker_spawn_error"
                        | "worker_exited"
                        | "worker_unhealthy"
                        | "supervisor_failed"
                )
            })
            .map(SupervisorEvent::line)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RecoveryStats {
    pub restarts: u64,
    pub health_failures: u64,
    pub spawn_failures: u64,
    pub last_recovery_ms: u64,
    pub total_recovery_ms: u64,
    pub max_recovery_ms: u64,
}

impl RecoveryStats {
    fn record_recovery(&mut self, started: Instant) {
        let elapsed = started.elapsed().as_millis() as u64;
        self.last_recovery_ms = elapsed;
        self.total_recovery_ms = self.total_recovery_ms.saturating_add(elapsed);
        self.max_recovery_ms = self.max_recovery_ms.max(elapsed);
    }
}

pub struct Supervisor {
    config: SupervisorConfig,
    audit: RefCell<AuditLog>,
}

impl Supervisor {
    pub fn new(config: SupervisorConfig) -> Self {
        Self::with_audit_capacity(config, 256)
    }

    pub fn with_audit_capacity(config: SupervisorConfig, audit_capacity: usize) -> Self {
        Self {
            config,
            audit: RefCell::new(AuditLog::with_capacity(audit_capacity)),
        }
    }

    pub fn audit(&self) -> Ref<'_, AuditLog> {
        self.audit.borrow()
    }

    pub fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        let _pid_guard = PidFileGuard::new(self.config.pid_file.clone())?;
        let shutdown = install_shutdown_flag()?;
        let (tx, rx) = mpsc::channel();
        spawn_input_reader(tx.clone());

        let stdout = io::stdout();
        let mut stdout = stdout.lock();
        let mut restart = RestartState::new();
        let mut stats = RecoveryStats::default();
        let mut generation = 0u64;
        let mut child: Option<Child> = None;
        let mut input: Option<ChildStdin> = None;
        let mut output_handle: Option<thread::JoinHandle<()>> = None;
        let mut pending_inputs: VecDeque<String> = VecDeque::new();
        let mut next_start = Instant::now();
        let mut started_at = Instant::now();
        let mut last_health_ok = Instant::now();
        let mut last_health_sent = Instant::now();
        let mut health_in_flight = false;
        let mut input_closed = false;
        let mut recovery_started: Option<Instant> = None;

        loop {
            if shutdown.load(Ordering::Relaxed) {
                self.emit("supervisor_stopped", generation, &[("reason", "signal")]);
                if let Some(mut current) = child.take() {
                    let _ = current.kill();
                    let _ = current.wait();
                }
                self.write_status(generation, false, last_health_ok, &stats, "stopped");
                return Ok(());
            }
            let now = Instant::now();
            let wait = if child.is_none() {
                let until_start = next_start.saturating_duration_since(now);
                until_start.min(Duration::from_millis(20))
            } else {
                Duration::from_millis(20)
            };
            match rx.recv_timeout(wait) {
                Ok(RuntimeEvent::Input(line)) => {
                    if let Some(input) = input.as_mut() {
                        if let Err(error) = write_line(input, &line) {
                            self.emit(
                                "worker_input_error",
                                generation,
                                &[("error", &error.to_string())],
                            );
                        }
                    } else if pending_inputs.len() < self.config.max_queued_inputs {
                        pending_inputs.push_back(line);
                    } else {
                        writeln!(stdout, "err\tsupervisor_backpressure")?;
                        stdout.flush()?;
                    }
                }
                Ok(RuntimeEvent::InputClosed) => {
                    input_closed = true;
                    if self.config.detached {
                        self.emit("stdin_closed_ignored", generation, &[]);
                    }
                }
                Ok(RuntimeEvent::Output(line)) => {
                    if line == "ok\thealth" {
                        health_in_flight = false;
                        last_health_ok = Instant::now();
                        self.write_status(
                            generation,
                            child.is_some(),
                            last_health_ok,
                            &stats,
                            "running",
                        );
                    } else {
                        writeln!(stdout, "{line}")?;
                        stdout.flush()?;
                    }
                }
                Ok(RuntimeEvent::OutputClosed) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("supervisor event channel closed".into());
                }
            }

            let now = Instant::now();
            if child.is_none() && now >= next_start {
                match self.spawn_worker() {
                    Ok((started, started_input, started_output)) => {
                        generation += 1;
                        child = Some(started);
                        input = Some(started_input);
                        output_handle = Some(spawn_output_reader(
                            BufReader::new(started_output),
                            tx.clone(),
                        ));
                        started_at = Instant::now();
                        last_health_ok = started_at;
                        last_health_sent = started_at;
                        health_in_flight = true;
                        if generation > 1 {
                            stats.restarts = stats.restarts.saturating_add(1);
                            if let Some(recovery) = recovery_started.take() {
                                stats.record_recovery(recovery);
                            }
                        }
                        let pid = child.as_ref().unwrap().id().to_string();
                        let recovery_ms = stats.last_recovery_ms.to_string();
                        self.emit(
                            "worker_started",
                            generation,
                            &[("pid", &pid), ("recovery_ms", &recovery_ms)],
                        );
                        self.write_status(generation, true, last_health_ok, &stats, "running");
                        if let Err(error) = write_line(input.as_mut().unwrap(), "health") {
                            self.emit(
                                "worker_health_write_error",
                                generation,
                                &[("error", &error.to_string())],
                            );
                        }
                        while let Some(line) = pending_inputs.pop_front() {
                            if let Err(error) = write_line(input.as_mut().unwrap(), &line) {
                                self.emit(
                                    "worker_input_error",
                                    generation,
                                    &[("error", &error.to_string())],
                                );
                                break;
                            }
                        }
                    }
                    Err(error) => {
                        stats.spawn_failures = stats.spawn_failures.saturating_add(1);
                        recovery_started.get_or_insert(now);
                        self.emit(
                            "worker_spawn_error",
                            generation,
                            &[("error", &error.to_string())],
                        );
                        if self.register_failure(
                            &mut restart,
                            now,
                            generation,
                            "spawn_error",
                            &stats,
                            last_health_ok,
                        )? {
                            return Err(
                                "crash loop: worker spawn failures exhausted restart budget".into(),
                            );
                        }
                        let delay = restart.next_delay(now, &self.config);
                        next_start = now + delay;
                        self.emit(
                            "restart_scheduled",
                            generation,
                            &[("delay_ms", &delay.as_millis().to_string())],
                        );
                        self.write_status(generation, false, last_health_ok, &stats, "backoff");
                    }
                }
            }

            if let Some(current) = child.as_mut() {
                match current.try_wait()? {
                    Some(status) => {
                        let exited_generation = generation;
                        let description = describe_status(status);
                        let runtime_ms = started_at.elapsed().as_millis().to_string();
                        self.emit(
                            "worker_exited",
                            exited_generation,
                            &[("status", &description), ("runtime_ms", &runtime_ms)],
                        );
                        child = None;
                        input = None;
                        health_in_flight = false;
                        if status.success() {
                            if let Some(handle) = output_handle.take() {
                                let _ = handle.join();
                                drain_worker_output(&rx, &mut stdout)?;
                            }
                            self.emit(
                                "supervisor_stopped",
                                exited_generation,
                                &[("reason", "clean_exit")],
                            );
                            self.write_status(
                                exited_generation,
                                false,
                                last_health_ok,
                                &stats,
                                "stopped",
                            );
                            return Ok(());
                        }
                        recovery_started.get_or_insert(now);
                        if self.register_failure(
                            &mut restart,
                            now,
                            exited_generation,
                            "worker_exit",
                            &stats,
                            last_health_ok,
                        )? {
                            return Err("crash loop: worker exits exhausted restart budget".into());
                        }
                        let delay = restart.next_delay(now, &self.config);
                        next_start = now + delay;
                        self.emit(
                            "restart_scheduled",
                            exited_generation,
                            &[("delay_ms", &delay.as_millis().to_string())],
                        );
                        self.write_status(
                            exited_generation,
                            false,
                            last_health_ok,
                            &stats,
                            "backoff",
                        );
                    }
                    None => {
                        if input_closed && !self.config.detached {
                            let _ = current.kill();
                            let _ = current.wait();
                            self.emit(
                                "supervisor_stopped",
                                generation,
                                &[("reason", "stdin_closed")],
                            );
                            self.write_status(generation, false, last_health_ok, &stats, "stopped");
                            return Ok(());
                        }
                        if started_at.elapsed() >= self.config.stable_reset {
                            restart.reset();
                        }
                        if !health_in_flight
                            && last_health_sent.elapsed() >= self.config.health_interval
                        {
                            last_health_sent = Instant::now();
                            health_in_flight = true;
                            if let Err(error) = write_line(input.as_mut().unwrap(), "health") {
                                self.emit(
                                    "worker_health_write_error",
                                    generation,
                                    &[("error", &error.to_string())],
                                );
                            }
                        }
                        let health_deadline = if started_at.elapsed() < self.config.startup_grace {
                            started_at + self.config.startup_grace
                        } else {
                            last_health_ok.max(last_health_sent) + self.config.health_timeout
                        };
                        if Instant::now() >= health_deadline {
                            let _ = current.kill();
                            let status = current.wait()?;
                            stats.health_failures = stats.health_failures.saturating_add(1);
                            recovery_started.get_or_insert(now);
                            self.emit(
                                "worker_unhealthy",
                                generation,
                                &[("status", &describe_status(status))],
                            );
                            child = None;
                            input = None;
                            health_in_flight = false;
                            if self.register_failure(
                                &mut restart,
                                now,
                                generation,
                                "health_timeout",
                                &stats,
                                last_health_ok,
                            )? {
                                return Err(
                                    "crash loop: worker health failures exhausted restart budget"
                                        .into(),
                                );
                            }
                            let delay = restart.next_delay(now, &self.config);
                            next_start = now + delay;
                            self.emit(
                                "restart_scheduled",
                                generation,
                                &[("delay_ms", &delay.as_millis().to_string())],
                            );
                            self.write_status(generation, false, last_health_ok, &stats, "backoff");
                        }
                    }
                }
            }
        }
    }

    fn spawn_worker(&self) -> io::Result<(Child, ChildStdin, std::process::ChildStdout)> {
        let mut child = Command::new(&self.config.worker)
            .arg(&self.config.memory_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let input = child.stdin.take().expect("worker stdin");
        let output = child.stdout.take().expect("worker stdout");
        Ok((child, input, output))
    }

    /// Returns true when the restart budget is exhausted and the supervisor should stop.
    fn register_failure(
        &self,
        restart: &mut RestartState,
        now: Instant,
        generation: u64,
        reason: &str,
        stats: &RecoveryStats,
        last_health_ok: Instant,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        restart.prune(now, self.config.restart_window);
        if restart.failures.len() >= self.config.max_restarts {
            self.emit(
                "supervisor_failed",
                generation,
                &[
                    ("reason", reason),
                    ("max_restarts", &self.config.max_restarts.to_string()),
                    (
                        "window_ms",
                        &self.config.restart_window.as_millis().to_string(),
                    ),
                ],
            );
            self.write_status(generation, false, last_health_ok, stats, "failed");
            return Ok(true);
        }
        restart.failures.push_back(now);
        Ok(false)
    }

    fn emit(&self, event: &str, generation: u64, fields: &[(&str, &str)]) {
        let event = SupervisorEvent::new(event, generation, fields);
        if self.audit.borrow_mut().record(event.clone()).is_err() {
            eprintln!("fasti-supervisor-audit-dropped\tcapacity=0");
        }
        let _ = writeln!(io::stderr().lock(), "{}", event.line());
    }

    fn write_status(
        &self,
        generation: u64,
        worker_alive: bool,
        last_health_ok: Instant,
        stats: &RecoveryStats,
        state: &str,
    ) {
        let audit = self.audit.borrow();
        let dropped = audit.dropped().to_string();
        let restarts = stats.restarts.to_string();
        let health_failures = stats.health_failures.to_string();
        let spawn_failures = stats.spawn_failures.to_string();
        let last_recovery_ms = stats.last_recovery_ms.to_string();
        let total_recovery_ms = stats.total_recovery_ms.to_string();
        let max_recovery_ms = stats.max_recovery_ms.to_string();
        let last_health_age_ms = last_health_ok.elapsed().as_millis().to_string();
        let last_failure = audit.last_failure().unwrap_or_default();
        let mut recent = audit.snapshot();
        let keep_from = recent.len().saturating_sub(16);
        let recent_events = recent
            .drain(keep_from..)
            .map(|event| format!("\"{}\"", escape_json(&event.line())))
            .collect::<Vec<_>>()
            .join(",");
        let status = format!(
            "{{\"state\":\"{state}\",\"generation\":{generation},\"worker_alive\":{worker_alive},\"restarts\":{restarts},\"health_failures\":{health_failures},\"spawn_failures\":{spawn_failures},\"last_recovery_ms\":{last_recovery_ms},\"total_recovery_ms\":{total_recovery_ms},\"max_recovery_ms\":{max_recovery_ms},\"last_health_age_ms\":{last_health_age_ms},\"audit_dropped\":{dropped},\"last_failure\":\"{}\",\"recent_events\":[{recent_events}]}}",
            escape_json(&last_failure)
        );
        if let Err(error) = write_status_file(&self.config.memory_file, &status) {
            eprintln!("fasti-supervisor-status-write-error\t{error}");
        }
    }
}

fn spawn_input_reader(tx: Sender<RuntimeEvent>) {
    thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(line) => {
                    if tx.send(RuntimeEvent::Input(line)).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(RuntimeEvent::InputClosed);
    });
}

fn spawn_output_reader<R: BufRead + Send + 'static>(
    reader: R,
    tx: Sender<RuntimeEvent>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(RuntimeEvent::Output(line)).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(RuntimeEvent::OutputClosed);
    })
}

fn drain_worker_output(
    rx: &mpsc::Receiver<RuntimeEvent>,
    stdout: &mut impl Write,
) -> io::Result<()> {
    loop {
        match rx.try_recv() {
            Ok(RuntimeEvent::Output(line)) => {
                if line != "ok\thealth" {
                    writeln!(stdout, "{line}")?;
                    stdout.flush()?;
                }
            }
            Ok(RuntimeEvent::OutputClosed) => break,
            Ok(RuntimeEvent::Input(_)) | Ok(RuntimeEvent::InputClosed) => {}
            Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }
    Ok(())
}

fn write_line(writer: &mut impl Write, line: &str) -> io::Result<()> {
    writeln!(writer, "{line}")?;
    writer.flush()
}

fn describe_status(status: std::process::ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("signal={signal}");
        }
    }
    format!("code={}", status.code().unwrap_or(-1))
}

pub fn status_path(memory_file: &Path) -> PathBuf {
    let mut name = memory_file.as_os_str().to_os_string();
    name.push(".supervisor.json");
    PathBuf::from(name)
}

pub fn write_status_file(memory_file: &Path, status: &str) -> io::Result<()> {
    let path = status_path(memory_file);
    let temporary: PathBuf = format!("{}.tmp-{}", path.display(), std::process::id()).into();
    fs::write(&temporary, status)?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

pub fn read_status_file(memory_file: &Path) -> io::Result<String> {
    fs::read_to_string(status_path(memory_file))
}

fn escape_json(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SupervisorConfig {
        SupervisorConfig {
            restart_initial: Duration::from_millis(500),
            restart_max: Duration::from_millis(1_000),
            ..SupervisorConfig::default()
        }
    }

    #[test]
    fn backoff_grows_and_is_capped() {
        let mut restart = RestartState::new();
        let config = config();
        let now = Instant::now();
        let first = restart.next_delay(now, &config);
        let second = restart.next_delay(now, &config);
        let third = restart.next_delay(now, &config);
        assert!(first >= MIN_RESTART_DELAY);
        assert!(first <= config.restart_initial * 2);
        assert!(second >= first);
        assert!(second <= config.restart_max);
        assert!(third <= config.restart_max);
    }

    #[test]
    fn restart_delay_never_drops_below_safety_floor() {
        let mut restart = RestartState::new();
        let config = SupervisorConfig {
            restart_initial: Duration::from_millis(1),
            restart_max: Duration::from_millis(1),
            ..SupervisorConfig::default()
        };
        assert!(restart.next_delay(Instant::now(), &config) >= MIN_RESTART_DELAY);
    }

    #[test]
    fn restart_history_is_pruned_by_window() {
        let mut restart = RestartState::new();
        let config = config();
        let now = Instant::now();
        restart.failures.push_back(now - config.restart_window * 2);
        restart.failures.push_back(now);
        restart.prune(now, config.restart_window);
        assert_eq!(restart.failures.len(), 1);
    }

    #[test]
    fn audit_log_is_bounded_and_counts_dropped_events() {
        let mut audit = AuditLog::with_capacity(2);
        audit.record(SupervisorEvent::new("one", 1, &[])).unwrap();
        audit.record(SupervisorEvent::new("two", 1, &[])).unwrap();
        audit.record(SupervisorEvent::new("three", 1, &[])).unwrap();
        let snapshot = audit.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].event, "two");
        assert_eq!(snapshot[1].event, "three");
        assert_eq!(audit.dropped(), 1);
    }

    #[test]
    fn audit_zero_capacity_drops_without_panicking() {
        let mut audit = AuditLog::with_capacity(0);
        assert!(audit.record(SupervisorEvent::new("one", 1, &[])).is_err());
        assert_eq!(audit.dropped(), 1);
    }

    #[test]
    fn event_line_contains_structured_fields() {
        let event = SupervisorEvent::new("worker_started", 3, &[("pid", "42")]);
        let line = event.line();
        assert!(line.starts_with("fasti-supervisor\tts_ms="));
        assert!(line.contains("\tevent=worker_started\tgeneration=3\tpid=42"));
    }

    #[test]
    fn status_file_round_trips_and_escapes_failure_text() {
        let path = std::env::temp_dir().join(format!(
            "fasti-supervisor-status-{}-{}.mem",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let status = "{\"last_failure\":\"line\\nquote\\\"\"}";
        write_status_file(&path, status).unwrap();
        assert_eq!(read_status_file(&path).unwrap(), status);
        assert_eq!(escape_json("a\\b\"c\n"), "a\\\\b\\\"c\\n");
        let _ = fs::remove_file(status_path(&path));
    }
}
