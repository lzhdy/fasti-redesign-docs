use std::path::PathBuf;

use fasti_maintenance::supervisor::read_status_file;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut memory_file = PathBuf::new();
    while let Some(arg) = args.next() {
        match arg.to_string_lossy().as_ref() {
            "--memory-file" => {
                let Some(value) = args.next() else {
                    eprintln!("missing value for --memory-file");
                    std::process::exit(2);
                };
                memory_file = PathBuf::from(value);
            }
            "--help" | "-h" => {
                println!("usage: fasti-maintenance-status --memory-file <path>");
                return;
            }
            _ => {
                eprintln!("unknown argument: {}", arg.to_string_lossy());
                std::process::exit(2);
            }
        }
    }
    if memory_file.as_os_str().is_empty() {
        eprintln!("usage: fasti-maintenance-status --memory-file <path>");
        std::process::exit(2);
    }
    match read_status_file(&memory_file) {
        Ok(status) => println!("{status}"),
        Err(error) => {
            eprintln!("fasti-maintenance-status: {error}");
            std::process::exit(1);
        }
    }
}
