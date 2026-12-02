use std::hint::black_box;
use std::time::Instant;

use fasti_core::{
    bounded_channel, Event, MultiRateScheduler, Payload, Runtime, KIND_WORLD_EVENT, MODULE_NEURAL,
    MODULE_WORLD,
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

fn bench_bus(iterations: usize) -> Stats {
    let (publisher, subscriber) = bounded_channel(1024);
    for id in 0..1_000_u32 {
        let event = Event::new(
            id,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        publisher.publish(event).unwrap();
        black_box(subscriber.receive().unwrap());
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u32 {
        let event = Event::new(
            id,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        let tick = Instant::now();
        publisher.publish(event).unwrap();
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
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u64 {
        let tick = Instant::now();
        runtime.inject_world_event(0.1 + (id % 10) as f64 * 0.05, id);
        runtime.pump();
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

fn parse_iterations() -> usize {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() >= 3 && args[1] == "--iterations" {
        args[2].parse().unwrap_or(200_000)
    } else {
        200_000
    }
}

fn main() {
    let iterations = parse_iterations();
    println!("FasTI M2 microbenchmark");
    println!("iterations={iterations}");
    print_stats("bus_roundtrip", &bench_bus(iterations));
    print_stats("runtime_closed_loop", &bench_runtime(iterations));
    print_stats("scheduler_poll", &bench_scheduler(iterations));
}
