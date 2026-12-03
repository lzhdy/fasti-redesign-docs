use std::io::{self, BufRead, Write};

use fasti_maintenance::{MaintenanceWorker, RequestOutcome};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("usage: fasti-maintenance <memory-file>");
            std::process::exit(2);
        }
    };
    if args.next().is_some() {
        eprintln!("usage: fasti-maintenance <memory-file>");
        std::process::exit(2);
    }

    let mut worker = match MaintenanceWorker::open(path) {
        Ok(worker) => worker,
        Err(error) => {
            eprintln!("fasti-maintenance: failed to open store: {error:?}");
            std::process::exit(1);
        }
    };
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line?;
        match worker.handle_line(line.trim()) {
            RequestOutcome::Continue(response) => {
                writeln!(stdout, "{response}")?;
                stdout.flush()?;
            }
            RequestOutcome::Quit(response) => {
                writeln!(stdout, "{response}")?;
                stdout.flush()?;
                break;
            }
        }
    }
    Ok(())
}
