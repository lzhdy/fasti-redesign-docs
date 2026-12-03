use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use fasti_maintenance::supervisor::{Supervisor, SupervisorConfig};

fn usage() -> &'static str {
    "usage: fasti-maintenance-supervisor --memory-file <path> [--worker <path>] \\\n       [--health-interval-ms <n>] [--health-timeout-ms <n>] \\\n       [--startup-grace-ms <n>] [--restart-initial-ms <n>] \\\n       [--restart-max-ms <n>] [--max-restarts <n>] \\\n       [--restart-window-ms <n>] [--stable-reset-ms <n>] \
       [--pid-file <path>] [--detached]"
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

fn parse_args() -> Result<SupervisorConfig, String> {
    let mut config = SupervisorConfig::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let flag = arg
            .to_str()
            .ok_or_else(|| "flags must be valid UTF-8".to_string())?;
        match flag {
            "--worker" => config.worker = PathBuf::from(value(&mut args, flag)?),
            "--memory-file" => config.memory_file = PathBuf::from(value(&mut args, flag)?),
            "--health-interval-ms" => {
                config.health_interval = Duration::from_millis(number(&mut args, flag)?)
            }
            "--health-timeout-ms" => {
                config.health_timeout = Duration::from_millis(number(&mut args, flag)?)
            }
            "--startup-grace-ms" => {
                config.startup_grace = Duration::from_millis(number(&mut args, flag)?)
            }
            "--restart-initial-ms" => {
                config.restart_initial = Duration::from_millis(number(&mut args, flag)?)
            }
            "--restart-max-ms" => {
                config.restart_max = Duration::from_millis(number(&mut args, flag)?)
            }
            "--max-restarts" => {
                config.max_restarts = number(&mut args, flag)? as usize;
            }
            "--restart-window-ms" => {
                config.restart_window = Duration::from_millis(number(&mut args, flag)?)
            }
            "--stable-reset-ms" => {
                config.stable_reset = Duration::from_millis(number(&mut args, flag)?)
            }
            "--pid-file" => config.pid_file = Some(PathBuf::from(value(&mut args, flag)?)),
            "--detached" => config.detached = true,
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument: {flag}")),
        }
    }
    if config.worker.as_os_str().is_empty() {
        let sibling = std::env::current_exe()
            .map_err(|error| error.to_string())?
            .parent()
            .ok_or_else(|| "cannot locate supervisor directory".to_string())?
            .join(if cfg!(windows) {
                "fasti-maintenance.exe"
            } else {
                "fasti-maintenance"
            });
        config.worker = sibling;
    }
    if config.memory_file.as_os_str().is_empty() {
        return Err("--memory-file is required".to_string());
    }
    Ok(config)
}

fn main() {
    let config = match parse_args() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}\n{}", usage());
            std::process::exit(2);
        }
    };
    if let Err(error) = Supervisor::new(config).run() {
        eprintln!("fasti-supervisor: {error}");
        std::process::exit(2);
    }
}
