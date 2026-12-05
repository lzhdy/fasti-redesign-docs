use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use fasti_autonomy::{run, run_benchmarks, run_ticks, status, AutonomyConfig, STATUS_STATE_FILES};

fn usage() {
    println!(
        "fasti-autonomy\n\n\
         Usage:\n  fasti-autonomy [soak|bench|status] [options]\n\n\
         Soak options:\n\
         --state-dir PATH          durable store directory (required)\n         --duration-sec N         wall-clock/logical duration (default 1800)\n         --tick-ms N              logical tick interval (default 100)\n         --restart-sec N          restart interval; 0 disables (default 300)\n         --decision-ms N          decision cadence (default 1000)\n         --goal-cooldown-sec N    minimum goal spacing (default 45)\n         --progress-sec N         progress print interval (default 60)\n         --ticks N                exact deterministic tick count, no sleeping\n\n\
         Bench options:\n\
         --iterations N            samples per benchmark (default 20000)\n\n\
         Status options:\n\
         --state-dir PATH          read-only inspection of an existing state directory (required)\n\
         --report PATH             optional last autonomy report JSON to summarize\n\n\
         Exit codes: 0 ok, 1 attention required, 2 corrupted or unreadable (status);\n\
         soak/bench use 0 on success and 1 on failure.\n"
    );
}

fn value<T: std::str::FromStr>(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    args.next()
        .ok_or_else(|| format!("missing value for {flag}"))
        .and_then(|value| {
            value
                .parse()
                .map_err(|error| format!("invalid {flag}: {error}"))
        })
}

fn main() -> ExitCode {
    match real_main() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("fasti-autonomy: {error}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> Result<u8, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut command = "soak".to_string();
    let mut config = AutonomyConfig::default();
    let mut state_dir_set = false;
    let mut exact_ticks = None;
    let mut iterations = 20_000usize;
    let mut report_path: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "soak" | "bench" | "status" => command = arg,
            "--state-dir" => {
                config.state_dir = PathBuf::from(value::<String>(&mut args, &arg)?);
                state_dir_set = true;
            }
            "--duration-sec" => config.duration = Duration::from_secs(value(&mut args, &arg)?),
            "--tick-ms" => config.tick_interval = Duration::from_millis(value(&mut args, &arg)?),
            "--restart-sec" => {
                config.restart_interval = Duration::from_secs(value(&mut args, &arg)?)
            }
            "--restart-ms" => {
                config.restart_interval = Duration::from_millis(value(&mut args, &arg)?)
            }
            "--decision-ms" => {
                config.decision_interval = Duration::from_millis(value(&mut args, &arg)?)
            }
            "--goal-cooldown-sec" => {
                config.goal_cooldown = Duration::from_secs(value(&mut args, &arg)?)
            }
            "--goal-cooldown-ms" => {
                config.goal_cooldown = Duration::from_millis(value(&mut args, &arg)?)
            }
            "--progress-sec" => {
                config.progress_interval = Duration::from_secs(value(&mut args, &arg)?)
            }
            "--ticks" => exact_ticks = Some(value::<u64>(&mut args, &arg)?),
            "--iterations" => iterations = value(&mut args, &arg)?,
            "--report" => report_path = Some(PathBuf::from(value::<String>(&mut args, &arg)?)),
            "--help" | "-h" => {
                usage();
                return Ok(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }

    if config.tick_interval.is_zero() {
        return Err("--tick-ms must be greater than zero".into());
    }
    if !state_dir_set {
        return Err(
            "--state-dir is required: the default relative path would write durable state into              the current working directory and break the single-writer deployment rule"
                .into(),
        );
    }
    match command.as_str() {
        "soak" => {
            let report = if let Some(ticks) = exact_ticks {
                run_ticks(&config, ticks)?
            } else {
                run(&config)?
            };
            println!("{}", report.to_json());
            if !report.passed {
                return Err("autonomy acceptance assertions failed".into());
            }
        }
        "status" => {
            let status_report = status::inspect(
                &config.state_dir,
                &STATUS_STATE_FILES,
                report_path.as_deref(),
            );
            println!("{}", status_report.to_json());
            return Ok(status_report.exit_code);
        }
        "bench" => {
            let report = run_benchmarks(iterations, &config.state_dir)?;
            println!(
                "{{\"cognitive_tick\":{{\"count\":{},\"p50_ns\":{},\"p95_ns\":{},\"p99_ns\":{},\"p999_ns\":{},\"max_ns\":{},\"ops_per_sec\":{:.3}}},\"regulation_tick\":{{\"count\":{},\"p50_ns\":{},\"p95_ns\":{},\"p99_ns\":{},\"p999_ns\":{},\"max_ns\":{},\"ops_per_sec\":{:.3}}}}}",
                report.cognitive_tick.count,
                report.cognitive_tick.p50_ns,
                report.cognitive_tick.p95_ns,
                report.cognitive_tick.p99_ns,
                report.cognitive_tick.p999_ns,
                report.cognitive_tick.max_ns,
                report.cognitive_tick.ops_per_sec,
                report.regulation_tick.count,
                report.regulation_tick.p50_ns,
                report.regulation_tick.p95_ns,
                report.regulation_tick.p99_ns,
                report.regulation_tick.p999_ns,
                report.regulation_tick.max_ns,
                report.regulation_tick.ops_per_sec,
            );
        }
        _ => unreachable!(),
    }
    Ok(0)
}
