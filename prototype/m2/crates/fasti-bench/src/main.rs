use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

use fasti_core::{
    bounded_channel, Event, MultiRateScheduler, Payload, Runtime, RuntimeStats, KIND_WORLD_EVENT,
    MODULE_NEURAL, MODULE_WORLD,
};

#[derive(Debug)]
struct Stats {
    count: usize,
    p50_ns: u128,
    p95_ns: u128,
    p99_ns: u128,
    p999_ns: u128,
    max_ns: u128,
    ops_per_sec: f64,
}

#[derive(Debug)]
struct BenchArgs {
    mode: Mode,
    iterations: Option<usize>,
    burst_size: usize,
    bus_capacity: usize,
    soak_seconds: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Micro,
    Burst,
    Soak,
    IpcEcho,
}

impl Default for BenchArgs {
    fn default() -> Self {
        Self {
            mode: Mode::Micro,
            iterations: None,
            burst_size: 256,
            bus_capacity: 64,
            soak_seconds: 60,
        }
    }
}

fn summarize(mut samples: Vec<u128>, elapsed_ns: u128) -> Stats {
    samples.sort_unstable();
    let count = samples.len();
    let percentile = |numerator: usize, denominator: usize| -> u128 {
        if count == 0 {
            return 0;
        }
        let index = ((count.saturating_sub(1)) * numerator / denominator).min(count - 1);
        samples[index]
    };
    Stats {
        count,
        p50_ns: percentile(50, 100),
        p95_ns: percentile(95, 100),
        p99_ns: percentile(99, 100),
        p999_ns: percentile(999, 1000),
        max_ns: samples.last().copied().unwrap_or(0),
        ops_per_sec: if elapsed_ns == 0 {
            0.0
        } else {
            count as f64 * 1_000_000_000.0 / elapsed_ns as f64
        },
    }
}

fn print_stats(name: &str, stats: &Stats) {
    println!(
        "{name}: count={} p50={:.3}us p95={:.3}us p99={:.3}us p99.9={:.3}us max={:.3}us throughput={:.0}/s",
        stats.count,
        stats.p50_ns as f64 / 1_000.0,
        stats.p95_ns as f64 / 1_000.0,
        stats.p99_ns as f64 / 1_000.0,
        stats.p999_ns as f64 / 1_000.0,
        stats.max_ns as f64 / 1_000.0,
        stats.ops_per_sec,
    );
}

fn world_event(id: u32) -> Event {
    Event::new(
        id,
        0,
        MODULE_WORLD,
        MODULE_NEURAL,
        KIND_WORLD_EVENT,
        Payload::default(),
    )
}

fn bench_bus(iterations: usize) -> Stats {
    let (publisher, subscriber) = bounded_channel(1024);
    for id in 0..1_000_u32 {
        publisher.publish(world_event(id)).unwrap();
        black_box(subscriber.receive().unwrap());
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u32 {
        let tick = Instant::now();
        publisher.publish(world_event(id)).unwrap();
        black_box(subscriber.receive().unwrap());
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    summarize(samples, elapsed)
}

fn bench_runtime(iterations: usize) -> Stats {
    let mut runtime = Runtime::new(1024, 8_192, 4_096);
    for id in 0..1_000_u64 {
        runtime.inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
        runtime.pump();
        black_box(runtime.drain_outputs().count());
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u64 {
        let tick = Instant::now();
        runtime.inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
        runtime.pump();
        black_box(runtime.drain_outputs().count());
        black_box(runtime.snapshot());
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    summarize(samples, elapsed)
}

fn bench_scheduler(iterations: usize) -> Stats {
    let mut scheduler = MultiRateScheduler::default();
    for index in 0..1_000_u64 {
        black_box(scheduler.poll(index * 1_000_000));
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for index in 0..iterations as u64 {
        let tick = Instant::now();
        black_box(scheduler.poll(index * 1_000_000));
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    summarize(samples, elapsed)
}

fn bench_burst(bursts: usize, burst_size: usize, bus_capacity: usize) {
    let mut runtime = Runtime::new(bus_capacity, 8_192, 4_096);
    let mut inject_samples = Vec::with_capacity(bursts.saturating_mul(burst_size));
    let mut pump_samples = Vec::with_capacity(bursts);
    let mut accepted = 0_u64;
    let mut dropped = 0_u64;
    let mut drained = 0_u64;
    let inject_start = Instant::now();

    for burst in 0..bursts {
        for offset in 0..burst_size {
            let id = (burst * burst_size + offset) as u64;
            let tick = Instant::now();
            let result = runtime.try_inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
            inject_samples.push(tick.elapsed().as_nanos());
            if result.is_ok() {
                accepted += 1;
            } else {
                dropped += 1;
            }
        }

        let tick = Instant::now();
        black_box(runtime.pump());
        drained += runtime.drain_outputs().count() as u64;
        pump_samples.push(tick.elapsed().as_nanos());
    }

    let inject_elapsed = inject_start.elapsed().as_nanos();
    let inject_stats = summarize(inject_samples, inject_elapsed);
    let pump_stats = summarize(pump_samples, inject_elapsed);
    let total = accepted + dropped;
    let drop_ratio = if total == 0 {
        0.0
    } else {
        dropped as f64 / total as f64
    };

    println!(
        "burst_config: bursts={bursts} burst_size={burst_size} bus_capacity={bus_capacity} accepted={accepted} dropped={dropped} drop_ratio={:.4} drained={drained}",
        drop_ratio
    );
    print_stats("burst_inject", &inject_stats);
    print_stats("burst_pump", &pump_stats);
    print_runtime_stats("burst_runtime", &runtime.stats());
}

fn run_soak(seconds: u64, bus_capacity: usize) {
    let mut runtime = Runtime::new(bus_capacity, 8_192, 4_096);
    let start = Instant::now();
    let mut cycles = 0_u64;
    let mut next_report = 10_u64;

    while start.elapsed().as_secs() < seconds {
        let id = cycles;
        let _ = runtime.try_inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
        black_box(runtime.pump());
        black_box(runtime.drain_outputs().count());
        if cycles % 1_000 == 0 {
            runtime.advance_ns(1_000_000);
        }
        cycles += 1;

        let elapsed = start.elapsed().as_secs();
        if elapsed >= next_report {
            println!(
                "soak_progress: elapsed_s={elapsed} cycles={cycles} memory_len={} output_len={} audit_len={}",
                runtime.snapshot().memory_len,
                runtime.snapshot().output_len,
                runtime.snapshot().audit_len,
            );
            next_report += 10;
        }
    }

    let elapsed = start.elapsed().as_nanos();
    println!(
        "soak_done: elapsed_s={:.3} cycles={cycles} cycles_per_sec={:.0}",
        elapsed as f64 / 1_000_000_000.0,
        cycles as f64 * 1_000_000_000.0 / elapsed as f64,
    );
    print_runtime_stats("soak_runtime", &runtime.stats());
    let snapshot = runtime.snapshot();
    println!(
        "soak_state: memory_len={} output_len={} audit_len={} time_ns={}",
        snapshot.memory_len, snapshot.output_len, snapshot.audit_len, snapshot.time_ns,
    );
}

fn run_ipc_echo() {
    let mut runtime = Runtime::new(1_024, 8_192, 4_096);
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.expect("failed to read IPC request");
        let id = line.parse::<u64>().expect("IPC request must be a u64");
        let _ = runtime.try_inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
        black_box(runtime.pump());
        black_box(runtime.drain_outputs().count());
        writeln!(stdout, "{id}").expect("failed to write IPC response");
        stdout.flush().expect("failed to flush IPC response");
    }
}

fn print_runtime_stats(name: &str, stats: &RuntimeStats) {
    println!(
        "{name}: injected={} enqueued={} dropped={} handled={} actions_enqueued={} actions_dropped={} outputs_dropped={}",
        stats.world_events_injected,
        stats.world_events_enqueued,
        stats.world_events_dropped,
        stats.events_handled,
        stats.actions_enqueued,
        stats.actions_dropped,
        stats.outputs_dropped,
    );
}

fn parse_args() -> BenchArgs {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut parsed = BenchArgs::default();
    let mut index = 0;
    while index < args.len() {
        let key = &args[index];
        let value = args.get(index + 1).map(String::as_str).unwrap_or("");
        match key.as_str() {
            "--mode" => {
                parsed.mode = match value {
                    "micro" => Mode::Micro,
                    "burst" => Mode::Burst,
                    "soak" => Mode::Soak,
                    "ipc-echo" => Mode::IpcEcho,
                    other => panic!("unknown mode: {other}"),
                };
                index += 2;
            }
            "--iterations" => {
                parsed.iterations = Some(value.parse().expect("invalid --iterations"));
                index += 2;
            }
            "--burst-size" => {
                parsed.burst_size = value.parse().expect("invalid --burst-size");
                index += 2;
            }
            "--bus-capacity" => {
                parsed.bus_capacity = value.parse().expect("invalid --bus-capacity");
                index += 2;
            }
            "--soak-seconds" => {
                parsed.soak_seconds = value.parse().expect("invalid --soak-seconds");
                index += 2;
            }
            other => panic!("unknown argument: {other}"),
        }
    }
    parsed
}

fn main() {
    let args = parse_args();
    match args.mode {
        Mode::Micro => {
            let iterations = args.iterations.unwrap_or(200_000);
            println!("FasTI M2/M3 microbenchmark");
            println!("iterations={iterations}");
            print_stats("bus_roundtrip", &bench_bus(iterations));
            print_stats("runtime_closed_loop", &bench_runtime(iterations));
            print_stats("scheduler_poll", &bench_scheduler(iterations));
        }
        Mode::Burst => {
            let bursts = args.iterations.unwrap_or(5_000);
            println!("FasTI M3 burst benchmark");
            bench_burst(bursts, args.burst_size, args.bus_capacity);
        }
        Mode::Soak => {
            println!(
                "FasTI M3 soak benchmark: seconds={} bus_capacity={}",
                args.soak_seconds, args.bus_capacity
            );
            run_soak(args.soak_seconds, args.bus_capacity);
        }
        Mode::IpcEcho => run_ipc_echo(),
    }
}
