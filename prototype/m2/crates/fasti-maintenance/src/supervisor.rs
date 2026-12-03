use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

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
}

impl Default for SupervisorConfig {
    fn default() -> Self {
        Self {
            worker: PathBuf::new(),
            memory_file: PathBuf::new(),
            health_interval: Duration::from_secs(1),
            health_timeout: Duration::from_secs(5),
            startup_grace: Duration::from_secs(10),
            restart_initial: Duration::from_millis(100),
            restart_max: Duration::from_secs(5),
            max_restarts: 5,
            restart_window: Duration::from_secs(60),
            stable_reset: Duration::from_secs(60),
            max_queued_inputs: 1024,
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
        let exponential = config
            .restart_initial
            .saturating_mul(1u32 << shift)
            .min(config.restart_max);
        self.backoff_step = self.backoff_step.saturating_add(1);
        let jitter_nanos = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let jitter = exponential.mul_f64(f64::from(jitter_nanos % 250_000) / 1_000_000.0);
        (exponential + jitter).min(config.restart_max)
    }
}

use std::time::SystemTime;

pub struct Supervisor {
    config: SupervisorConfig,
}

impl Supervisor {
    pub fn new(config: SupervisorConfig) -> Self {
        Self { config }
    }

    pub fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        let (tx, rx) = mpsc::channel();
        spawn_input_reader(tx.clone());

        let stdout = io::stdout();
        let mut stdout = stdout.lock();
        let mut restart = RestartState::new();
        let mut generation = 0u64;
        let mut child: Option<Child> = None;
        let mut input: Option<ChildStdin> = None;
        let mut pending_inputs: VecDeque<String> = VecDeque::new();
        let mut next_start = Instant::now();
        let mut started_at = Instant::now();
        let mut last_health_ok = Instant::now();
        let mut last_health_sent = Instant::now();
        let mut health_in_flight = false;
        let mut input_closed = false;

        loop {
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
                            log_event(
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
                Ok(RuntimeEvent::InputClosed) => input_closed = true,
                Ok(RuntimeEvent::Output(line)) => {
                    if line == "ok\thealth" {
                        health_in_flight = false;
                        last_health_ok = Instant::now();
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
                        spawn_output_reader(BufReader::new(started_output), tx.clone());
                        started_at = Instant::now();
                        last_health_ok = started_at;
                        last_health_sent = started_at;
                        health_in_flight = true;
                        log_event(
                            "worker_started",
                            generation,
                            &[("pid", &child.as_ref().unwrap().id().to_string())],
                        );
                        if let Err(error) = write_line(input.as_mut().unwrap(), "health") {
                            log_event(
                                "worker_health_write_error",
                                generation,
                                &[("error", &error.to_string())],
                            );
                        }
                        while let Some(line) = pending_inputs.pop_front() {
                            if let Err(error) = write_line(input.as_mut().unwrap(), &line) {
                                log_event(
                                    "worker_input_error",
                                    generation,
                                    &[("error", &error.to_string())],
                                );
                                break;
                            }
                        }
                    }
                    Err(error) => {
                        log_event(
                            "worker_spawn_error",
                            generation,
                            &[("error", &error.to_string())],
                        );
                        if self.register_failure(&mut restart, now, "spawn_error")? {
                            return Err(
                                "crash loop: worker spawn failures exhausted restart budget".into(),
                            );
                        }
                        next_start = now + restart.next_delay(now, &self.config);
                        log_event(
                            "restart_scheduled",
                            generation,
                            &[(
                                "delay_ms",
                                &next_start
                                    .saturating_duration_since(now)
                                    .as_millis()
                                    .to_string(),
                            )],
                        );
                    }
                }
            }

            if let Some(current) = child.as_mut() {
                match current.try_wait()? {
                    Some(status) => {
                        let exited_generation = generation;
                        let description = describe_status(status);
                        log_event(
                            "worker_exited",
                            exited_generation,
                            &[("status", &description)],
                        );
                        child = None;
                        input = None;
                        health_in_flight = false;
                        if status.success() {
                            log_event(
                                "supervisor_stopped",
                                exited_generation,
                                &[("reason", "clean_exit")],
                            );
                            return Ok(());
                        }
                        if self.register_failure(&mut restart, now, "worker_exit")? {
                            return Err("crash loop: worker exits exhausted restart budget".into());
                        }
                        next_start = now + restart.next_delay(now, &self.config);
                        log_event(
                            "restart_scheduled",
                            exited_generation,
                            &[(
                                "delay_ms",
                                &next_start
                                    .saturating_duration_since(now)
                                    .as_millis()
                                    .to_string(),
                            )],
                        );
                    }
                    None => {
                        if input_closed {
                            let _ = current.kill();
                            let _ = current.wait();
                            log_event(
                                "supervisor_stopped",
                                generation,
                                &[("reason", "stdin_closed")],
                            );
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
                                log_event(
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
                            log_event(
                                "worker_unhealthy",
                                generation,
                                &[("status", &describe_status(status))],
                            );
                            child = None;
                            input = None;
                            health_in_flight = false;
                            if self.register_failure(&mut restart, now, "health_timeout")? {
                                return Err(
                                    "crash loop: worker health failures exhausted restart budget"
                                        .into(),
                                );
                            }
                            next_start = now + restart.next_delay(now, &self.config);
                            log_event(
                                "restart_scheduled",
                                generation,
                                &[(
                                    "delay_ms",
                                    &next_start
                                        .saturating_duration_since(now)
                                        .as_millis()
                                        .to_string(),
                                )],
                            );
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
        reason: &str,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        restart.prune(now, self.config.restart_window);
        if restart.failures.len() >= self.config.max_restarts {
            log_event(
                "supervisor_failed",
                0,
                &[
                    ("reason", reason),
                    ("max_restarts", &self.config.max_restarts.to_string()),
                    (
                        "window_ms",
                        &self.config.restart_window.as_millis().to_string(),
                    ),
                ],
            );
            return Ok(true);
        }
        restart.failures.push_back(now);
        Ok(false)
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

fn spawn_output_reader<R: BufRead + Send + 'static>(reader: R, tx: Sender<RuntimeEvent>) {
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
    });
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

fn log_event(event: &str, generation: u64, fields: &[(&str, &str)]) {
    let mut line = format!("fasti-supervisor\tevent={event}\tgeneration={generation}");
    for (key, value) in fields {
        line.push('\t');
        line.push_str(key);
        line.push('=');
        line.push_str(value);
    }
    eprintln!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SupervisorConfig {
        SupervisorConfig {
            restart_initial: Duration::from_millis(10),
            restart_max: Duration::from_millis(40),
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
        assert!(first >= config.restart_initial);
        assert!(first <= config.restart_initial * 2);
        assert!(second >= first);
        assert!(second <= config.restart_max);
        assert!(third <= config.restart_max);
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
}
