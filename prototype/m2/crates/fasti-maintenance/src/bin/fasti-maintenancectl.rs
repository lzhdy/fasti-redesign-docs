use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use fasti_maintenance::supervisor::{read_status_file, status_path};

const STOP_TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(unix)]
const SIGTERM: i32 = libc::SIGTERM;
#[cfg(unix)]
const SIGKILL: i32 = libc::SIGKILL;

fn usage() -> &'static str {
    "usage: fasti-maintenancectl <start|stop|status> --memory-file <path> \
       [--pid-file <path>] [--log-file <path>] \
       [--health-timeout-ms <n>] [--restart-initial-ms <n>] \
       [--restart-max-ms <n>] [--max-restarts <n>] \
       [--restart-window-ms <n>]"
}

fn value(args: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<OsString, String> {
    args.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn number(args: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<u64, String> {
    let raw = value(args, flag)?;
    raw.to_string_lossy()
        .parse::<u64>()
        .map_err(|_| format!("invalid number for {flag}: {}", raw.to_string_lossy()))
}

#[derive(Debug)]
struct Options {
    memory_file: PathBuf,
    pid_file: PathBuf,
    log_file: PathBuf,
    health_timeout_ms: u64,
    restart_initial_ms: u64,
    restart_max_ms: u64,
    max_restarts: u64,
    restart_window_ms: u64,
}

impl Options {
    fn parse(args: &mut impl Iterator<Item = OsString>) -> Result<Self, String> {
        let mut memory_file = PathBuf::new();
        let mut pid_file = PathBuf::new();
        let mut log_file = PathBuf::new();
        let mut health_timeout_ms = 5_000;
        let mut restart_initial_ms = 500;
        let mut restart_max_ms = 5_000;
        let mut max_restarts = 5;
        let mut restart_window_ms = 60_000;
        while let Some(arg) = args.next() {
            let flag = arg
                .to_str()
                .ok_or_else(|| "flags must be valid UTF-8".to_string())?;
            match flag {
                "--memory-file" => memory_file = PathBuf::from(value(args, flag)?),
                "--pid-file" => pid_file = PathBuf::from(value(args, flag)?),
                "--log-file" => log_file = PathBuf::from(value(args, flag)?),
                "--health-timeout-ms" => health_timeout_ms = number(args, flag)?,
                "--restart-initial-ms" => restart_initial_ms = number(args, flag)?,
                "--restart-max-ms" => restart_max_ms = number(args, flag)?,
                "--max-restarts" => max_restarts = number(args, flag)?,
                "--restart-window-ms" => restart_window_ms = number(args, flag)?,
                "--help" | "-h" => {
                    println!("{}", usage());
                    std::process::exit(0);
                }
                _ => return Err(format!("unknown argument: {flag}")),
            }
        }
        if memory_file.as_os_str().is_empty() {
            return Err("--memory-file is required".to_string());
        }
        if pid_file.as_os_str().is_empty() {
            pid_file = sidecar_path(&memory_file, "supervisor.pid");
        }
        if log_file.as_os_str().is_empty() {
            log_file = sidecar_path(&memory_file, "supervisor.log");
        }
        Ok(Self {
            memory_file,
            pid_file,
            log_file,
            health_timeout_ms,
            restart_initial_ms,
            restart_max_ms,
            max_restarts,
            restart_window_ms,
        })
    }
}

fn sidecar_path(memory_file: &Path, suffix: &str) -> PathBuf {
    let mut name = memory_file.as_os_str().to_os_string();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

fn supervisor_path() -> Result<PathBuf, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let parent = executable
        .parent()
        .ok_or_else(|| "cannot locate fasti-maintenancectl directory".to_string())?;
    Ok(parent.join(if cfg!(windows) {
        "fasti-maintenance-supervisor.exe"
    } else {
        "fasti-maintenance-supervisor"
    }))
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    unsafe {
        libc::kill(pid as i32, 0) == 0
            || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

#[cfg(not(unix))]
fn process_alive(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn send_signal(pid: u32, signal: i32) -> io::Result<()> {
    if unsafe { libc::kill(pid as i32, signal) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
fn send_signal(_pid: u32, _signal: i32) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "process signals are only supported on Unix",
    ))
}

fn read_pid(path: &Path) -> io::Result<Option<u32>> {
    match fs::read_to_string(path) {
        Ok(text) => text
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn start(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(pid) = read_pid(&options.pid_file)? {
        if process_alive(pid) {
            return Err(format!("maintenance supervisor already running with pid {pid}").into());
        }
    }
    let _ = fs::remove_file(status_path(&options.memory_file));
    if let Some(parent) = options.log_file.parent() {
        fs::create_dir_all(parent)?;
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&options.log_file)?;
    let stderr = log.try_clone()?;
    let mut command = Command::new(supervisor_path()?);
    command
        .arg("--detached")
        .arg("--memory-file")
        .arg(&options.memory_file)
        .arg("--pid-file")
        .arg(&options.pid_file)
        .arg("--health-timeout-ms")
        .arg(options.health_timeout_ms.to_string())
        .arg("--restart-initial-ms")
        .arg(options.restart_initial_ms.to_string())
        .arg("--restart-max-ms")
        .arg(options.restart_max_ms.to_string())
        .arg("--max-restarts")
        .arg(options.max_restarts.to_string())
        .arg("--restart-window-ms")
        .arg(options.restart_window_ms.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(stderr));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
    }
    let mut child = command.spawn()?;
    let pid = child.id();
    let deadline = Instant::now() + STOP_TIMEOUT;
    loop {
        if let Some(status) = child.try_wait()? {
            return Err(format!(
                "maintenance supervisor exited during startup: {status}; see {}",
                options.log_file.display()
            )
            .into());
        }
        if let Ok(status) = read_status_file(&options.memory_file) {
            if status.contains("\"state\":\"running\"") && status.contains("\"worker_alive\":true")
            {
                println!("started\tpid={pid}");
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "maintenance supervisor did not become ready; see {}",
                options.log_file.display()
            )
            .into());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn stop(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let Some(pid) = read_pid(&options.pid_file)? else {
        println!("stopped");
        return Ok(());
    };
    if !process_alive(pid) {
        let _ = fs::remove_file(&options.pid_file);
        println!("stopped");
        return Ok(());
    }
    #[cfg(unix)]
    send_signal(pid, SIGTERM)?;
    #[cfg(not(unix))]
    send_signal(pid, 15)?;
    let deadline = Instant::now() + STOP_TIMEOUT;
    while process_alive(pid) {
        if Instant::now() >= deadline {
            #[cfg(unix)]
            send_signal(pid, SIGKILL)?;
            #[cfg(not(unix))]
            send_signal(pid, 9)?;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let _ = fs::remove_file(&options.pid_file);
    println!("stopped\tpid={pid}");
    Ok(())
}

fn status(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    match read_status_file(&options.memory_file) {
        Ok(status) => println!("{status}"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            println!("{{\"state\":\"unknown\",\"worker_alive\":false}}");
            return Err("supervisor status file not found".into());
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let action = args
        .next()
        .ok_or_else(|| usage().to_string())?
        .to_string_lossy()
        .into_owned();
    if matches!(action.as_str(), "--help" | "-h" | "help") {
        println!("{}", usage());
        return Ok(());
    }
    let options = Options::parse(&mut args)?;
    match action.as_str() {
        "start" => start(&options),
        "stop" => stop(&options),
        "status" => status(&options),
        _ => Err(format!("unknown action: {action}\n{}", usage()).into()),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("fasti-maintenancectl: {error}");
        std::process::exit(1);
    }
}
