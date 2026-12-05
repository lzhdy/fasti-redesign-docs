use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Instant;

use fasti_core::{
    bounded_channel, ActionKind, Appraisal, AttentionCandidate, AttentionConfig,
    AttentionDecisionKind, AttentionManager, AttentionSource, DecisionContext, DecisionEngine,
    DecisionPolicy, DeterministicSandbox, Event, FileMemoryStore, GoalDraft, GoalKind, GoalLedger,
    GoalOrigin, InMemoryStore, LearningFeedback, LearningHint, LearningLedger, MemoryHistory,
    MemoryKind, MemoryRecord, MemoryStorePort, MemoryWriteRequest, MultiRateScheduler, Payload,
    PlanState, ProgressWitness, Runtime, RuntimeStats, SandboxEventKind, SandboxZoneKind,
    KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD,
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
    producers: usize,
    max_batch: usize,
    batch_size: usize,
    preload_percent: usize,
    journal_tasks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Micro,
    Burst,
    Soak,
    IpcEcho,
    Concurrent,
    ConcurrentSoak,
    Scheduled,
    Ports,
    Memory,
    Maintenance,
    MaintenanceBatch,
    MaintenanceJournal,
    MaintenanceJournalCompact,
    Goals,
    Attention,
    Decision,
    Sandbox,
}

impl Default for BenchArgs {
    fn default() -> Self {
        Self {
            mode: Mode::Micro,
            iterations: None,
            burst_size: 256,
            bus_capacity: 64,
            soak_seconds: 60,
            producers: 4,
            max_batch: 64,
            batch_size: 32,
            preload_percent: 0,
            journal_tasks: 50_000,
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
    println!("{name}: {}", format_stats_line(stats));
}

fn format_stats_line(stats: &Stats) -> String {
    format!(
        "count={} p50={:.3}us p95={:.3}us p99={:.3}us p99.9={:.3}us max={:.3}us throughput={:.0}/s",
        stats.count,
        stats.p50_ns as f64 / 1_000.0,
        stats.p95_ns as f64 / 1_000.0,
        stats.p99_ns as f64 / 1_000.0,
        stats.p999_ns as f64 / 1_000.0,
        stats.max_ns as f64 / 1_000.0,
        stats.ops_per_sec,
    )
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

fn bench_goals(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    let mut ledger = GoalLedger::new(iterations + 1, iterations * 4 + 4);
    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for index in 0..iterations {
        let time_ns = index as u64 + 1;
        let tick = Instant::now();
        let proposed = ledger
            .propose(
                GoalDraft {
                    kind: GoalKind::Resource,
                    origin: GoalOrigin::InternalDrive,
                    priority_bp: 7_000,
                    target_bp: 10_000,
                    review_at_ns: time_ns + 100,
                    abandon_after_ns: time_ns + 1_000,
                    cost_budget_bp: 100,
                    parent_goal_id: None,
                    reason_code: 1,
                    evidence: index as u64 + 1,
                },
                time_ns,
            )
            .unwrap();
        ledger.activate(proposed.goal_id, time_ns, 2, 0).unwrap();
        ledger
            .record_progress(proposed.goal_id, 10_000, time_ns, 3, 0)
            .unwrap();
        ledger.complete(proposed.goal_id, time_ns, 4, 0).unwrap();
        black_box(ledger.goal(proposed.goal_id));
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    let stats = summarize(samples, elapsed);
    println!("FasTI M21 goal ledger benchmark");
    println!("iterations={iterations}");
    print_stats("goal_lifecycle", &stats);
    println!(
        "goal_state: goals={} transitions={} active={}",
        ledger.len(),
        ledger.transitions().count(),
        ledger.active_len()
    );
}

fn bench_decision(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    let engine = DecisionEngine::new(DecisionPolicy::default());
    let mut samples = Vec::with_capacity(iterations);
    let mut nodes = 0u64;
    let mut truncated = 0u64;
    let mut explorations = 0u64;
    let mut last = None;
    let start = Instant::now();
    for index in 0..iterations {
        let context = DecisionContext {
            now_ns: index as u64 * 1_000_000,
            state: PlanState {
                goal_progress_bp: (index % 100) as u16 * 100,
                threat_bp: ((index % 101) as u16) * 100,
                uncertainty_bp: ((index % 11) as u16) * 1_000,
                energy_bp: 10_000 - ((index % 21) as u16) * 250,
                maintenance_bp: ((index % 13) as u16) * 500,
                fatigue_bp: 0,
                sleep_pressure_bp: 0,
                integrity_bp: 10_000,
                hpa_bp: 1_000,
                social_bp: 5_000,
                evidence: index as u64,
            },
            active_goal: Some(fasti_core::GoalContext {
                id: 1,
                kind: fasti_core::GoalKind::Resource,
                priority_bp: 8_000,
                progress_bp: (index % 100) as u16 * 100,
                review_at_ns: index as u64 * 1_000_000 + 1_000_000,
            }),
            committed_goal_id: Some(1),
            next_review_ns: index as u64 * 1_000_000 + 1_000_000,
            memory_evidence: index as u64,
            abandon_recommended: index % 257 == 0,
            learning: LearningHint::default(),
            other_relationship: None,
            self_mirror: None,
            identity: fasti_core::IdentityValueHint::default(),
        };
        let tick = Instant::now();
        let outcome = engine.decide(context);
        black_box(&outcome);
        nodes = nodes.saturating_add(outcome.plan.nodes_expanded as u64);
        truncated += outcome.plan.truncated as u64;
        explorations += outcome.exploration.used as u64;
        last = Some(outcome.disposition);
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    let stats = summarize(samples, elapsed);
    println!("FasTI M23 decision benchmark");
    println!("iterations={iterations}");
    print_stats("decision_cycle", &stats);
    println!(
        "decision_state: nodes={nodes} truncated={truncated} explorations={explorations} last={last:?}"
    );
}

fn bench_sandbox(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    // 直连确定性沙箱 + 学习账本微基准：四类动作轮换，按需回补区域水位，保证每次迭代都
    // 有真实 execute 与学习反馈；Runtime 闭环烟测放在 verify，避免目标完成后空转。
    let mut sandbox = DeterministicSandbox::with_levels(10_000, 2_000, 2_000, 2_000);
    let mut ledger = LearningLedger::new();
    let rotation = [
        ActionKind::AdvanceGoal,
        ActionKind::MitigateThreat,
        ActionKind::Observe,
        ActionKind::Maintain,
    ];

    let mut samples = Vec::with_capacity(iterations);
    let mut actions_executed = 0usize;
    let mut learning_updates = 0usize;
    let mut now_ns = 1u64;
    let start = Instant::now();

    for i in 0..iterations {
        let kind = rotation[i % rotation.len()];
        // 回补将要被消耗的区域，避免动作因水位不足失败。
        match kind {
            ActionKind::AdvanceGoal => {
                if sandbox.zone(SandboxZoneKind::Resource).level_bp < 1_000 {
                    sandbox.inject_event(SandboxEventKind::Resource, 5_000, now_ns);
                }
            }
            ActionKind::MitigateThreat => {
                if sandbox.zone(SandboxZoneKind::Threat).level_bp < 1_000 {
                    sandbox.inject_event(SandboxEventKind::Threat, 3_000, now_ns);
                }
            }
            ActionKind::Maintain => {
                if sandbox.zone(SandboxZoneKind::Maintenance).level_bp < 1_000 {
                    sandbox.inject_event(SandboxEventKind::Maintenance, 3_000, now_ns);
                }
            }
            ActionKind::Observe => {
                if sandbox.zone(SandboxZoneKind::Uncertainty).level_bp < 1_000 {
                    sandbox.inject_event(SandboxEventKind::Uncertainty, 3_000, now_ns);
                }
            }
            _ => {}
        }

        let goal_id = if kind == ActionKind::AdvanceGoal {
            Some(1)
        } else {
            None
        };
        let goal_kind = if kind == ActionKind::AdvanceGoal {
            Some(GoalKind::Resource)
        } else {
            None
        };

        let tick = Instant::now();
        let outcome = match sandbox.execute(i as u32 + 1, kind, goal_id, goal_kind, now_ns) {
            Ok(outcome) => outcome,
            Err(_) => {
                samples.push(tick.elapsed().as_nanos());
                now_ns += 1;
                continue;
            }
        };
        actions_executed += 1;

        let feedback = LearningFeedback {
            outcome_id: ledger.next_outcome_id(),
            time_ns: now_ns,
            action_kind: outcome.action_kind,
            goal_kind,
            threat_bp: sandbox.zone(SandboxZoneKind::Threat).level_bp,
            uncertainty_bp: sandbox.zone(SandboxZoneKind::Uncertainty).level_bp,
            energy_bp: sandbox.zone(SandboxZoneKind::Resource).level_bp,
            maintenance_bp: sandbox.zone(SandboxZoneKind::Maintenance).level_bp,
            reward_bp: outcome.reward_bp as i32,
            success: outcome.success,
        };
        let applied = ledger.apply(&feedback).expect("valid benchmark feedback");
        if applied.update.is_some() {
            learning_updates += 1;
        }
        black_box(&applied.hint);
        samples.push(tick.elapsed().as_nanos());
        now_ns += 1;
    }

    let elapsed = start.elapsed().as_nanos();
    let stats = summarize(samples, elapsed);
    println!("FasTI M24 sandbox+learning benchmark");
    println!("iterations={iterations}");
    println!("sandbox_actions={actions_executed}");
    println!("learning_updates={learning_updates}");
    print_stats("sandbox_cycle", &stats);
}

fn bench_attention(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    let mut manager = AttentionManager::new(AttentionConfig::default());
    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for index in 0..iterations {
        let now_ns = index as u64 * 1_000_000;
        let threat_bp = ((index % 101) as u16) * 100;
        let candidate = AttentionCandidate {
            id: index as u64 + 1,
            source: AttentionSource::WorldEvent,
            goal_id: None,
            appraisal: Appraisal::new(threat_bp, 5_000, 2_500, 1_000, 10_000, 500),
            created_at_ns: now_ns,
            expires_at_ns: now_ns + 5_000_000_000,
            reason_code: 0,
            evidence: index as u64,
        };
        let tick = Instant::now();
        let decision = manager.submit(candidate, now_ns);
        if index % 16 == 0 {
            black_box(manager.maintain(now_ns));
        }
        let witness = if matches!(
            decision.kind,
            AttentionDecisionKind::Admit | AttentionDecisionKind::Preempt
        ) {
            ProgressWitness::EFFECTIVE_DECISION
        } else {
            ProgressWitness::NEW_EVIDENCE
        };
        black_box(manager.record_witness(witness, now_ns));
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    let stats = summarize(samples, elapsed);
    println!("FasTI M22 attention benchmark");
    println!("iterations={iterations}");
    print_stats("attention_cycle", &stats);
    let manager_stats = manager.stats();
    println!(
        "attention_state: focus={} queue={} submitted={} admitted={} preempted={} queued={} degraded={} dropped={}",
        manager.focus_len(),
        manager.queue_len(),
        manager_stats.submitted,
        manager_stats.admitted,
        manager_stats.preempted,
        manager_stats.queued,
        manager_stats.degraded,
        manager_stats.dropped,
    );
}

fn bench_scheduler(iterations: usize) -> Stats {
    let mut scheduler = MultiRateScheduler::default();
    for index in 0..1_000_u64 {
        black_box(scheduler.poll(index * 1_000_000));
        black_box(scheduler.pop_due());
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for index in 0..iterations as u64 {
        let tick = Instant::now();
        black_box(scheduler.poll(index * 1_000_000));
        black_box(scheduler.pop_due());
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    summarize(samples, elapsed)
}

fn port_record(id: u32) -> MemoryRecord {
    MemoryRecord {
        id: id + 1,
        time_ns: id as u64 * 1_000_000,
        kind: MemoryKind::Semantic,
        content: id as u64,
        strength_bp: 5_000,
        evidence_id: u64::from(id) + 100,
        parent_event_id: id.max(1),
        relation_key: 0,
    }
}

fn bench_memory_port(iterations: usize) -> Stats {
    let mut warmup = InMemoryStore::new(256);
    for id in 0..256_u32 {
        warmup.write(port_record(id)).unwrap();
    }
    drop(warmup);

    let mut store = InMemoryStore::new(iterations);
    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u32 {
        let tick = Instant::now();
        store.write(port_record(id)).unwrap();
        black_box(store.len());
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(store.len(), iterations);
    summarize(samples, elapsed)
}

fn bench_file_port(iterations: usize, path: &Path) -> Stats {
    let _ = std::fs::remove_file(path);
    {
        let mut warmup = FileMemoryStore::new(path).unwrap();
        for id in 0..256_u32 {
            warmup.write(port_record(id)).unwrap();
        }
    }
    let _ = std::fs::remove_file(path);

    let mut store = FileMemoryStore::new(path).unwrap();
    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for id in 0..iterations as u32 {
        let tick = Instant::now();
        store.write(port_record(id)).unwrap();
        black_box(store.len());
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(store.len(), iterations);
    drop(store);
    let _ = std::fs::remove_file(path);
    summarize(samples, elapsed)
}

fn bench_ports(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    let path = std::env::temp_dir().join(format!("fasti-port-bench-{}.txt", std::process::id()));
    let memory = bench_memory_port(iterations);
    let file = bench_file_port(iterations, &path);
    let p99_ratio = if memory.p99_ns == 0 {
        0.0
    } else {
        file.p99_ns as f64 / memory.p99_ns as f64
    };

    println!("FasTI M7 port write benchmark");
    println!("iterations={iterations}");
    println!("port_memory_write: {}", format_stats_line(&memory));
    println!("port_file_write: {}", format_stats_line(&file));
    println!(
        "port_summary: file_p99_ratio={p99_ratio:.1}x memory_p99_ns={} file_p99_ns={} file_max_ns={}",
        memory.p99_ns, file.p99_ns, file.max_ns
    );
}

fn bench_maintenance(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    const RECORDS: usize = 256;
    let path = std::env::temp_dir().join(format!(
        "fasti-maintenance-bench-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);

    let mut memory = InMemoryStore::new(RECORDS);
    let mut file = FileMemoryStore::new(&path).unwrap();
    for id in 0..RECORDS as u32 {
        let record = port_record(id);
        memory.write(record).unwrap();
        file.write(record).unwrap();
    }

    let mut memory_samples = Vec::with_capacity(iterations);
    let memory_start = Instant::now();
    for task_id in 1..=iterations as u64 {
        let tick = Instant::now();
        let outcome = memory.consolidate(task_id).unwrap();
        assert!(!outcome.duplicate);
        black_box(outcome);
        memory_samples.push(tick.elapsed().as_nanos());
    }
    let memory_elapsed = memory_start.elapsed().as_nanos();

    let mut file_samples = Vec::with_capacity(iterations);
    let file_start = Instant::now();
    for task_id in 1..=iterations as u64 {
        let tick = Instant::now();
        let outcome = file.consolidate(task_id).unwrap();
        assert!(!outcome.duplicate);
        black_box(outcome);
        file_samples.push(tick.elapsed().as_nanos());
    }
    let file_elapsed = file_start.elapsed().as_nanos();

    let mut duplicate_samples = Vec::with_capacity(iterations);
    let duplicate_start = Instant::now();
    for _ in 0..iterations {
        let tick = Instant::now();
        let outcome = file.consolidate(iterations as u64).unwrap();
        assert!(outcome.duplicate);
        black_box(outcome);
        duplicate_samples.push(tick.elapsed().as_nanos());
    }
    let duplicate_elapsed = duplicate_start.elapsed().as_nanos();
    drop(file);

    let reopened = FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.len(), RECORDS);
    assert!(reopened.replay(0).unwrap()[0].strength_bp >= 6_000);
    drop(reopened);
    let _ = std::fs::remove_file(&path);

    let memory_stats = summarize(memory_samples, memory_elapsed);
    let file_stats = summarize(file_samples, file_elapsed);
    let duplicate_stats = summarize(duplicate_samples, duplicate_elapsed);
    let p99_ratio = if memory_stats.p99_ns == 0 {
        0.0
    } else {
        file_stats.p99_ns as f64 / memory_stats.p99_ns as f64
    };
    println!("FasTI M9 maintenance benchmark");
    println!("iterations={iterations} records={RECORDS}");
    println!(
        "maintenance_memory_consolidate: {}",
        format_stats_line(&memory_stats)
    );
    println!(
        "maintenance_file_consolidate: {}",
        format_stats_line(&file_stats)
    );
    println!(
        "maintenance_file_duplicate: {}",
        format_stats_line(&duplicate_stats)
    );
    println!(
        "maintenance_summary: file_p99_ratio={p99_ratio:.1}x duplicate_p99_ratio={:.2}x",
        if duplicate_stats.p99_ns == 0 {
            0.0
        } else {
            file_stats.p99_ns as f64 / duplicate_stats.p99_ns as f64
        }
    );
}

fn bench_maintenance_batch(batches: usize, batch_size: usize) {
    assert!(batches > 0, "iterations must be > 0");
    assert!(batch_size > 0, "batch-size must be > 0");
    const RECORDS: usize = 256;
    let total_tasks = batches
        .checked_mul(batch_size)
        .expect("batch task count overflow");
    assert!(
        total_tasks <= u64::MAX as usize,
        "batch task count too large"
    );
    let path = std::env::temp_dir().join(format!(
        "fasti-maintenance-batch-bench-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);

    let mut memory = InMemoryStore::new(RECORDS);
    let mut file = FileMemoryStore::new(&path).unwrap();
    for id in 0..RECORDS as u32 {
        let record = port_record(id);
        memory.write(record).unwrap();
        file.write(record).unwrap();
    }

    let mut memory_samples = Vec::with_capacity(batches);
    let mut file_samples = Vec::with_capacity(batches);
    let mut next_task_id = 1_u64;
    let memory_start = Instant::now();
    for _ in 0..batches {
        let task_ids = (0..batch_size)
            .map(|_| {
                let task_id = next_task_id;
                next_task_id += 1;
                task_id
            })
            .collect::<Vec<_>>();
        let tick = Instant::now();
        let outcomes = memory.consolidate_batch(&task_ids).unwrap();
        assert!(outcomes.iter().all(|outcome| !outcome.duplicate));
        black_box(outcomes);
        memory_samples.push(tick.elapsed().as_nanos());
    }
    let memory_elapsed = memory_start.elapsed().as_nanos();

    next_task_id = 1;
    let file_start = Instant::now();
    for _ in 0..batches {
        let task_ids = (0..batch_size)
            .map(|_| {
                let task_id = next_task_id;
                next_task_id += 1;
                task_id
            })
            .collect::<Vec<_>>();
        let tick = Instant::now();
        let outcomes = file.consolidate_batch(&task_ids).unwrap();
        assert!(outcomes.iter().all(|outcome| !outcome.duplicate));
        black_box(outcomes);
        file_samples.push(tick.elapsed().as_nanos());
    }
    let file_elapsed = file_start.elapsed().as_nanos();
    let last_task_id = next_task_id - 1;

    let duplicate_ids = vec![last_task_id; batch_size];
    let mut duplicate_samples = Vec::with_capacity(batches);
    let duplicate_start = Instant::now();
    for _ in 0..batches {
        let tick = Instant::now();
        let outcomes = file.consolidate_batch(&duplicate_ids).unwrap();
        assert!(outcomes.iter().all(|outcome| outcome.duplicate));
        black_box(outcomes);
        duplicate_samples.push(tick.elapsed().as_nanos());
    }
    let duplicate_elapsed = duplicate_start.elapsed().as_nanos();
    drop(file);

    let reopened = FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.len(), RECORDS);
    assert_eq!(reopened.last_task_id(), last_task_id);
    assert!(reopened.replay(0).unwrap()[0].strength_bp >= 6_000);
    drop(reopened);
    let _ = std::fs::remove_file(&path);

    let memory_stats = summarize(memory_samples, memory_elapsed);
    let file_stats = summarize(file_samples, file_elapsed);
    let duplicate_stats = summarize(duplicate_samples, duplicate_elapsed);
    let p99_ratio = if memory_stats.p99_ns == 0 {
        0.0
    } else {
        file_stats.p99_ns as f64 / memory_stats.p99_ns as f64
    };
    let file_per_task_p99_us = file_stats.p99_ns as f64 / batch_size as f64 / 1_000.0;
    let duplicate_per_task_p99_us = duplicate_stats.p99_ns as f64 / batch_size as f64 / 1_000.0;
    let file_tasks_per_sec = if file_elapsed == 0 {
        0.0
    } else {
        total_tasks as f64 * 1_000_000_000.0 / file_elapsed as f64
    };
    println!("FasTI M10 maintenance batch benchmark");
    println!("batches={batches} batch_size={batch_size} tasks={total_tasks} records={RECORDS}");
    println!(
        "maintenance_batch_memory: {}",
        format_stats_line(&memory_stats)
    );
    println!("maintenance_batch_file: {}", format_stats_line(&file_stats));
    println!(
        "maintenance_batch_file_duplicate: {}",
        format_stats_line(&duplicate_stats)
    );
    println!(
        "maintenance_batch_summary: file_p99_ratio={p99_ratio:.1}x file_per_task_p99_us={file_per_task_p99_us:.3} duplicate_per_task_p99_us={duplicate_per_task_p99_us:.3} file_tasks_per_sec={file_tasks_per_sec:.0}"
    );
}

fn bench_maintenance_journal(batches: usize, batch_size: usize) {
    assert!(batches > 0, "iterations must be > 0");
    assert!(batch_size > 0, "batch-size must be > 0");
    const RECORDS: usize = 256;
    let total_tasks = batches
        .checked_mul(batch_size)
        .expect("batch task count overflow");
    let direct_path = std::env::temp_dir().join(format!(
        "fasti-maintenance-journal-direct-{}.txt",
        std::process::id()
    ));
    let journal_path = std::env::temp_dir().join(format!(
        "fasti-maintenance-journal-{}.txt",
        std::process::id()
    ));
    let journal_sidecar = std::env::temp_dir().join(format!(
        "fasti-maintenance-journal-{}.txt.tasks",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&direct_path);
    let _ = std::fs::remove_file(&journal_path);
    let _ = std::fs::remove_file(&journal_sidecar);

    let mut direct = FileMemoryStore::new(&direct_path).unwrap();
    let mut journaled = FileMemoryStore::new(&journal_path).unwrap();
    for id in 0..RECORDS as u32 {
        let record = port_record(id);
        direct.write(record).unwrap();
        journaled.write(record).unwrap();
    }

    let mut direct_samples = Vec::with_capacity(batches);
    let mut journaled_samples = Vec::with_capacity(batches);
    let mut next_task_id = 1_u64;
    let direct_start = Instant::now();
    for _ in 0..batches {
        let task_ids = (0..batch_size)
            .map(|_| {
                let task_id = next_task_id;
                next_task_id += 1;
                task_id
            })
            .collect::<Vec<_>>();
        let tick = Instant::now();
        let outcomes = direct.consolidate_batch(&task_ids).unwrap();
        assert!(outcomes.iter().all(|outcome| !outcome.duplicate));
        black_box(outcomes);
        direct_samples.push(tick.elapsed().as_nanos());
    }
    let direct_elapsed = direct_start.elapsed().as_nanos();

    next_task_id = 1;
    let journaled_start = Instant::now();
    for _ in 0..batches {
        let task_ids = (0..batch_size)
            .map(|_| {
                let task_id = next_task_id;
                next_task_id += 1;
                task_id
            })
            .collect::<Vec<_>>();
        let tick = Instant::now();
        journaled.accept_maintenance_batch(&task_ids).unwrap();
        let resumed = journaled.resume_maintenance_batch().unwrap();
        assert_eq!(resumed.journal_error, None);
        assert!(resumed.outcomes.iter().all(|outcome| !outcome.duplicate));
        black_box(resumed);
        journaled_samples.push(tick.elapsed().as_nanos());
    }
    let journaled_elapsed = journaled_start.elapsed().as_nanos();
    let last_task_id = next_task_id - 1;
    assert!(journaled.pending_maintenance_tasks().is_empty());
    drop(direct);
    drop(journaled);

    let direct_reopened = FileMemoryStore::new(&direct_path).unwrap();
    let journaled_reopened = FileMemoryStore::new(&journal_path).unwrap();
    assert_eq!(direct_reopened.last_task_id(), last_task_id);
    assert_eq!(journaled_reopened.last_task_id(), last_task_id);
    assert!(journaled_reopened.pending_maintenance_tasks().is_empty());
    assert_eq!(
        direct_reopened.replay(0).unwrap()[0].strength_bp,
        journaled_reopened.replay(0).unwrap()[0].strength_bp
    );
    drop(direct_reopened);
    drop(journaled_reopened);
    let _ = std::fs::remove_file(&direct_path);
    let _ = std::fs::remove_file(&journal_path);
    let _ = std::fs::remove_file(&journal_sidecar);

    let direct_stats = summarize(direct_samples, direct_elapsed);
    let journaled_stats = summarize(journaled_samples, journaled_elapsed);
    let p99_ratio = if direct_stats.p99_ns == 0 {
        0.0
    } else {
        journaled_stats.p99_ns as f64 / direct_stats.p99_ns as f64
    };
    let journaled_per_task_p99_us = journaled_stats.p99_ns as f64 / batch_size as f64 / 1_000.0;
    let journaled_tasks_per_sec = if journaled_elapsed == 0 {
        0.0
    } else {
        total_tasks as f64 * 1_000_000_000.0 / journaled_elapsed as f64
    };
    println!("FasTI M12 maintenance journal benchmark");
    println!("batches={batches} batch_size={batch_size} tasks={total_tasks} records={RECORDS}");
    println!(
        "maintenance_journal_direct: {}",
        format_stats_line(&direct_stats)
    );
    println!(
        "maintenance_journal_accept_resume: {}",
        format_stats_line(&journaled_stats)
    );
    println!(
        "maintenance_journal_summary: p99_ratio={p99_ratio:.2}x per_task_p99_us={journaled_per_task_p99_us:.3} tasks_per_sec={journaled_tasks_per_sec:.0}"
    );
}

fn bench_maintenance_journal_compact(iterations: usize, tasks: u64) {
    assert!(iterations > 0, "iterations must be > 0");
    assert!(tasks > 0, "journal-tasks must be > 0");
    const RECORDS: u32 = 256;
    let path = std::env::temp_dir().join(format!(
        "fasti-maintenance-journal-compact-{}.txt",
        std::process::id()
    ));
    let sidecar = std::env::temp_dir().join(format!(
        "fasti-maintenance-journal-compact-{}.txt.tasks",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&sidecar);

    let mut memory_text = format!("FASTI-MEMORY-V2,{tasks}\n");
    for id in 0..RECORDS {
        let record = port_record(id);
        memory_text.push_str(&format!(
            "{},{},{},{},{}\n",
            record.id,
            record.time_ns,
            record.kind.code(),
            record.content,
            record.strength_bp
        ));
    }
    std::fs::write(&path, memory_text).unwrap();
    let mut journal_text = String::from("FASTI-MAINTENANCE-V1\n");
    for task_id in 1..=tasks {
        journal_text.push_str(&format!("A,{task_id}\nC,{task_id}\n"));
    }
    std::fs::write(&sidecar, journal_text).unwrap();
    let before_bytes = std::fs::metadata(&sidecar).unwrap().len();

    let mut before_samples = Vec::with_capacity(iterations);
    let before_start = Instant::now();
    for _ in 0..iterations {
        let tick = Instant::now();
        let store = FileMemoryStore::new(&path).unwrap();
        black_box(store.pending_maintenance_tasks());
        before_samples.push(tick.elapsed().as_nanos());
    }
    let before_elapsed = before_start.elapsed().as_nanos();

    let mut store = FileMemoryStore::new(&path).unwrap();
    let compact_start = Instant::now();
    assert!(store.compact_maintenance_journal().unwrap());
    let compact_ns = compact_start.elapsed().as_nanos();
    let after_bytes = std::fs::metadata(&sidecar).unwrap().len();
    assert!(store.pending_maintenance_tasks().is_empty());
    assert_eq!(store.last_task_id(), tasks);
    drop(store);

    let mut after_samples = Vec::with_capacity(iterations);
    let after_start = Instant::now();
    for _ in 0..iterations {
        let tick = Instant::now();
        let store = FileMemoryStore::new(&path).unwrap();
        black_box(store.pending_maintenance_tasks());
        after_samples.push(tick.elapsed().as_nanos());
    }
    let after_elapsed = after_start.elapsed().as_nanos();

    let mut store = FileMemoryStore::new(&path).unwrap();
    let old_task_ids = (1..=tasks.min(128)).collect::<Vec<_>>();
    let mut accept_samples = Vec::with_capacity(iterations);
    let accept_start = Instant::now();
    for _ in 0..iterations {
        let tick = Instant::now();
        store.accept_maintenance_batch(&old_task_ids).unwrap();
        accept_samples.push(tick.elapsed().as_nanos());
    }
    let accept_elapsed = accept_start.elapsed().as_nanos();
    drop(store);

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&sidecar);

    let before_stats = summarize(before_samples, before_elapsed);
    let after_stats = summarize(after_samples, after_elapsed);
    let accept_stats = summarize(accept_samples, accept_elapsed);
    println!("FasTI M14 maintenance journal compaction benchmark");
    println!("iterations={iterations} tasks={tasks} records={RECORDS}");
    println!(
        "maintenance_journal_compact_open_before: {}",
        format_stats_line(&before_stats)
    );
    println!(
        "maintenance_journal_compact_open_after: {}",
        format_stats_line(&after_stats)
    );
    println!(
        "maintenance_journal_compact_old_id_accept: {}",
        format_stats_line(&accept_stats)
    );
    println!(
        "maintenance_journal_compact_summary: before_bytes={before_bytes} after_bytes={after_bytes} compaction_us={:.3} open_p99_ratio={:.2}x",
        compact_ns as f64 / 1_000.0,
        if before_stats.p99_ns == 0 {
            0.0
        } else {
            after_stats.p99_ns as f64 / before_stats.p99_ns as f64
        }
    );
}

fn bench_memory(iterations: usize) {
    assert!(iterations > 0, "iterations must be > 0");
    const CAPACITY: usize = 4_096;
    let mut memory = MemoryHistory::new(CAPACITY);
    for id in 0..CAPACITY as u32 {
        let kind = MemoryKind::try_from_code((id % 4) as u16).unwrap();
        memory
            .write(MemoryWriteRequest {
                time_ns: id as u64,
                kind,
                content: u64::from(id),
                strength_bp: 5_000,
                evidence_id: u64::from(id) + 100,
                parent_event_id: id + 1,
                relation_key: if kind == MemoryKind::Relational {
                    77
                } else {
                    0
                },
            })
            .unwrap();
    }
    for index in 0..256_usize {
        let kind = MemoryKind::try_from_code((index % 4) as u16).unwrap();
        black_box(memory.recall(kind, 0, 8));
    }

    let mut samples = Vec::with_capacity(iterations);
    let start = Instant::now();
    for index in 0..iterations {
        let tick = Instant::now();
        let kind = MemoryKind::try_from_code((index % 4) as u16).unwrap();
        let since_ns = (index as u64 % CAPACITY as u64) / 2;
        let records = memory.recall(kind, since_ns, 8);
        black_box(records);
        samples.push(tick.elapsed().as_nanos());
    }
    let elapsed = start.elapsed().as_nanos();
    let stats = summarize(samples, elapsed);

    println!("FasTI M8 memory recall benchmark");
    println!("memory_config: capacity={CAPACITY} iterations={iterations} limit=8");
    println!("memory_recall: {}", format_stats_line(&stats));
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

fn bench_concurrent(
    producers: usize,
    events_per_producer: usize,
    bus_capacity: usize,
    max_batch: usize,
) {
    assert!(producers > 0, "producers must be > 0");
    assert!(max_batch > 0, "max_batch must be > 0");

    let mut runtime = Runtime::new(bus_capacity, 8_192, 4_096);
    let publisher = runtime.publisher();
    let done = Arc::new(AtomicUsize::new(0));
    let barrier = Arc::new(Barrier::new(producers + 1));
    let mut pump_samples = Vec::new();
    let mut handled = 0_u64;
    let mut drained = 0_u64;
    let start = Instant::now();

    let (accepted, dropped) = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(producers);
        for producer in 0..producers {
            let publisher = publisher.clone();
            let done = Arc::clone(&done);
            let barrier = Arc::clone(&barrier);
            handles.push(scope.spawn(move || {
                let mut accepted = 0_u64;
                let mut dropped = 0_u64;
                barrier.wait();
                for sequence in 0..events_per_producer {
                    let id = (producer * events_per_producer + sequence) as u32;
                    let event = Event::new(
                        id,
                        0,
                        MODULE_WORLD,
                        MODULE_NEURAL,
                        KIND_WORLD_ACTION,
                        Payload::new(0.1_f64.to_bits(), id as u64, 0, 0),
                    );
                    match publisher.publish(event) {
                        Ok(()) => accepted += 1,
                        Err(_) => dropped += 1,
                    }
                }
                done.fetch_add(1, Ordering::Release);
                (accepted, dropped)
            }));
        }

        barrier.wait();
        while done.load(Ordering::Acquire) < producers {
            let tick = Instant::now();
            let count = runtime.pump_batch(max_batch);
            let elapsed = tick.elapsed().as_nanos();
            handled += count as u64;
            drained += runtime.drain_outputs().count() as u64;
            if count > 0 {
                pump_samples.push(elapsed);
            } else {
                thread::yield_now();
            }
        }

        loop {
            let tick = Instant::now();
            let count = runtime.pump_batch(max_batch);
            let elapsed = tick.elapsed().as_nanos();
            handled += count as u64;
            drained += runtime.drain_outputs().count() as u64;
            if count == 0 {
                break;
            }
            pump_samples.push(elapsed);
        }

        let mut accepted = 0_u64;
        let mut dropped = 0_u64;
        for handle in handles {
            let (thread_accepted, thread_dropped) = handle.join().unwrap();
            accepted += thread_accepted;
            dropped += thread_dropped;
        }
        (accepted, dropped)
    });

    let elapsed = start.elapsed().as_nanos();
    let total = accepted + dropped;
    let drop_ratio = if total == 0 {
        0.0
    } else {
        dropped as f64 / total as f64
    };
    println!(
        "concurrent_config: producers={producers} events_per_producer={events_per_producer} bus_capacity={bus_capacity} max_batch={max_batch} accepted={accepted} dropped={dropped} drop_ratio={drop_ratio:.4} handled={handled} drained={drained}"
    );
    print_stats("concurrent_pump", &summarize(pump_samples, elapsed));
    print_runtime_stats("concurrent_runtime", &runtime.stats());
}

fn run_concurrent_soak(seconds: u64, producers: usize, bus_capacity: usize, max_batch: usize) {
    assert!(producers > 0, "producers must be > 0");
    assert!(max_batch > 0, "max_batch must be > 0");

    let mut runtime = Runtime::new(bus_capacity, 8_192, 4_096);
    let publisher = runtime.publisher();
    let stop = Arc::new(AtomicBool::new(false));
    let accepted_total = Arc::new(AtomicU64::new(0));
    let dropped_total = Arc::new(AtomicU64::new(0));
    let barrier = Arc::new(Barrier::new(producers + 1));
    let start = Instant::now();
    let mut handled = 0_u64;
    let mut drained = 0_u64;
    let mut next_report = 60_u64;

    let producer_results = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(producers);
        for producer in 0..producers {
            let publisher = publisher.clone();
            let stop = Arc::clone(&stop);
            let accepted_total = Arc::clone(&accepted_total);
            let dropped_total = Arc::clone(&dropped_total);
            let barrier = Arc::clone(&barrier);
            handles.push(scope.spawn(move || {
                let mut accepted = 0_u64;
                let mut dropped = 0_u64;
                let mut accepted_reported = 0_u64;
                let mut dropped_reported = 0_u64;
                let mut sequence = 0_u32;
                barrier.wait();
                while !stop.load(Ordering::Acquire) {
                    let id = producer as u32 * 1_000_003 + sequence;
                    let event = Event::new(
                        id,
                        0,
                        MODULE_WORLD,
                        MODULE_NEURAL,
                        KIND_WORLD_ACTION,
                        Payload::new(0.1_f64.to_bits(), id as u64, 0, 0),
                    );
                    match publisher.publish(event) {
                        Ok(()) => accepted += 1,
                        Err(_) => dropped += 1,
                    }
                    sequence = sequence.wrapping_add(1);
                    if sequence & 4_095 == 0 {
                        accepted_total.fetch_add(accepted - accepted_reported, Ordering::Release);
                        dropped_total.fetch_add(dropped - dropped_reported, Ordering::Release);
                        accepted_reported = accepted;
                        dropped_reported = dropped;
                    }
                }
                accepted_total.fetch_add(accepted - accepted_reported, Ordering::Release);
                dropped_total.fetch_add(dropped - dropped_reported, Ordering::Release);
                (accepted, dropped)
            }));
        }

        barrier.wait();
        while start.elapsed().as_secs() < seconds {
            let count = runtime.pump_batch(max_batch);
            handled += count as u64;
            drained += runtime.drain_outputs().count() as u64;
            if count == 0 {
                thread::yield_now();
            }
            let elapsed = start.elapsed().as_secs();
            if elapsed >= next_report {
                println!(
                    "concurrent_soak_progress: elapsed_s={elapsed} accepted={} dropped={} handled={handled} drained={drained}",
                    accepted_total.load(Ordering::Acquire),
                    dropped_total.load(Ordering::Acquire),
                );
                next_report += 60;
            }
        }

        stop.store(true, Ordering::Release);
        let mut accepted = 0_u64;
        let mut dropped = 0_u64;
        for handle in handles {
            let (thread_accepted, thread_dropped) = handle.join().unwrap();
            accepted += thread_accepted;
            dropped += thread_dropped;
        }

        loop {
            let count = runtime.pump_batch(max_batch);
            handled += count as u64;
            drained += runtime.drain_outputs().count() as u64;
            if count == 0 {
                break;
            }
        }
        (accepted, dropped)
    });

    let (accepted, dropped) = producer_results;
    let elapsed = start.elapsed().as_nanos();
    let total = accepted + dropped;
    let drop_ratio = if total == 0 {
        0.0
    } else {
        dropped as f64 / total as f64
    };
    println!(
        "concurrent_soak_done: elapsed_s={:.3} producers={producers} bus_capacity={bus_capacity} max_batch={max_batch} accepted={accepted} dropped={dropped} drop_ratio={drop_ratio:.6} handled={handled} drained={drained} accepted_per_sec={:.0}",
        elapsed as f64 / 1_000_000_000.0,
        accepted as f64 * 1_000_000_000.0 / elapsed as f64,
    );
    print_runtime_stats("concurrent_soak_runtime", &runtime.stats());
}

fn bench_scheduled(
    ticks: usize,
    events_per_tick: usize,
    bus_capacity: usize,
    preload_percent: usize,
) {
    assert!(bus_capacity > 0, "bus_capacity must be > 0");
    assert!(preload_percent <= 100, "preload_percent must be <= 100");

    let mut runtime = Runtime::new(bus_capacity, 8_192, 4_096);
    let publisher = runtime.publisher();
    let preload = bus_capacity.saturating_mul(preload_percent) / 100;
    let mut next_id = 0_u32;
    for _ in 0..preload {
        let event = Event::new(
            next_id,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_ACTION,
            Payload::default(),
        );
        publisher.publish(event).unwrap();
        next_id = next_id.wrapping_add(1);
    }

    let mut samples = Vec::with_capacity(ticks);
    let mut handled = 0_u64;
    let mut degraded_ticks = 0_u64;
    let mut queue_peak = preload;
    let start = Instant::now();
    for tick in 0..ticks {
        for _ in 0..events_per_tick {
            let event = Event::new(
                next_id,
                0,
                MODULE_WORLD,
                MODULE_NEURAL,
                KIND_WORLD_ACTION,
                Payload::default(),
            );
            let _ = publisher.publish(event);
            next_id = next_id.wrapping_add(1);
        }
        let tick_start = Instant::now();
        let report = runtime.tick((tick as u64 + 1).saturating_mul(1_000_000));
        samples.push(tick_start.elapsed().as_nanos());
        handled += report.handled as u64;
        degraded_ticks += u64::from(report.degraded);
        queue_peak = queue_peak.max(report.queue_len_before);
        black_box(runtime.drain_outputs().count());
    }
    let elapsed = start.elapsed().as_nanos();
    println!(
        "scheduled_config: ticks={ticks} events_per_tick={events_per_tick} bus_capacity={bus_capacity} preload_percent={preload_percent} preload={preload} handled={handled} degraded_ticks={degraded_ticks} queue_peak={queue_peak} queue_len={}",
        runtime.queue_len()
    );
    print_stats("scheduled_tick", &summarize(samples, elapsed));
    print_runtime_stats("scheduled_runtime", &runtime.stats());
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
        "{name}: injected={} enqueued={} dropped={} handled={} actions_enqueued={} actions_dropped={} outputs_dropped={} scheduler_ticks={} overload_ticks={} memory_writes={} memory_write_failures={} memory_recalls={} memory_replays={} memory_replay_failures={} memory_restores={} memory_restore_failures={} memory_consolidations={} memory_consolidation_failures={} memory_consolidation_duplicates={} memory_consolidation_batches={} memory_consolidation_batch_failures={} memory_maintenance_journal_failures={} drive_updates={} drive_update_failures={} goal_proposals={} goal_transitions={} goal_restores={} goal_restore_failures={} goal_store_failures={} attention_submitted={} attention_admitted={} attention_preempted={} attention_queued={} attention_degraded={} attention_dropped={} attention_expired={} attention_starvation_promotions={} attention_sleeps={} attention_shelved={} decisions={} decisions_executed={} decisions_waited={} decisions_slept={} decisions_confirmation={} decisions_abandoned={} decisions_dropped={} decision_safety_denied={} decision_ambiguity_denied={} decision_explorations={} decision_clarifications={} decision_nodes={} decision_truncated={} commitment_switches={} sandbox_actions={} sandbox_action_failures={} learning_updates={} learning_duplicates={} learning_store_failures={}",
        stats.world_events_injected,
        stats.world_events_enqueued,
        stats.world_events_dropped,
        stats.events_handled,
        stats.actions_enqueued,
        stats.actions_dropped,
        stats.outputs_dropped,
        stats.scheduler_ticks,
        stats.overload_ticks,
        stats.memory_writes,
        stats.memory_write_failures,
        stats.memory_recalls,
        stats.memory_replays,
        stats.memory_replay_failures,
        stats.memory_restores,
        stats.memory_restore_failures,
        stats.memory_consolidations,
        stats.memory_consolidation_failures,
        stats.memory_consolidation_duplicates,
        stats.memory_consolidation_batches,
        stats.memory_consolidation_batch_failures,
        stats.memory_maintenance_journal_failures,
        stats.drive_updates,
        stats.drive_update_failures,
        stats.goal_proposals,
        stats.goal_transitions,
        stats.goal_restores,
        stats.goal_restore_failures,
        stats.goal_store_failures,
        stats.attention_submitted,
        stats.attention_admitted,
        stats.attention_preempted,
        stats.attention_queued,
        stats.attention_degraded,
        stats.attention_dropped,
        stats.attention_expired,
        stats.attention_starvation_promotions,
        stats.attention_sleeps,
        stats.attention_shelved,
        stats.decisions,
        stats.decisions_executed,
        stats.decisions_waited,
        stats.decisions_slept,
        stats.decisions_confirmation,
        stats.decisions_abandoned,
        stats.decisions_dropped,
        stats.decision_safety_denied,
        stats.decision_ambiguity_denied,
        stats.decision_explorations,
        stats.decision_clarifications,
        stats.decision_nodes,
        stats.decision_truncated,
        stats.commitment_switches,
        stats.sandbox_actions,
        stats.sandbox_action_failures,
        stats.learning_updates,
        stats.learning_duplicates,
        stats.learning_store_failures,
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
                    "concurrent" => Mode::Concurrent,
                    "concurrent-soak" => Mode::ConcurrentSoak,
                    "scheduled" => Mode::Scheduled,
                    "ports" => Mode::Ports,
                    "memory" => Mode::Memory,
                    "maintenance" => Mode::Maintenance,
                    "maintenance-batch" => Mode::MaintenanceBatch,
                    "maintenance-journal" => Mode::MaintenanceJournal,
                    "maintenance-journal-compact" => Mode::MaintenanceJournalCompact,
                    "goals" => Mode::Goals,
                    "attention" => Mode::Attention,
                    "decision" => Mode::Decision,
                    "sandbox" => Mode::Sandbox,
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
            "--producers" => {
                parsed.producers = value.parse().expect("invalid --producers");
                index += 2;
            }
            "--max-batch" => {
                parsed.max_batch = value.parse().expect("invalid --max-batch");
                index += 2;
            }
            "--batch-size" => {
                parsed.batch_size = value.parse().expect("invalid --batch-size");
                index += 2;
            }
            "--preload-percent" => {
                parsed.preload_percent = value.parse().expect("invalid --preload-percent");
                index += 2;
            }
            "--journal-tasks" => {
                parsed.journal_tasks = value.parse().expect("invalid --journal-tasks");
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
        Mode::Concurrent => {
            let events_per_producer = args.iterations.unwrap_or(100_000);
            println!("FasTI M5 concurrent benchmark");
            bench_concurrent(
                args.producers,
                events_per_producer,
                args.bus_capacity,
                args.max_batch,
            );
        }
        Mode::ConcurrentSoak => {
            println!(
                "FasTI M5 concurrent soak: seconds={} producers={} bus_capacity={} max_batch={}",
                args.soak_seconds, args.producers, args.bus_capacity, args.max_batch
            );
            run_concurrent_soak(
                args.soak_seconds,
                args.producers,
                args.bus_capacity,
                args.max_batch,
            );
        }
        Mode::Scheduled => {
            let ticks = args.iterations.unwrap_or(100_000);
            println!("FasTI M6 scheduled benchmark");
            bench_scheduled(
                ticks,
                args.burst_size,
                args.bus_capacity,
                args.preload_percent,
            );
        }
        Mode::Ports => {
            let iterations = args.iterations.unwrap_or(50_000);
            bench_ports(iterations);
        }
        Mode::Memory => {
            let iterations = args.iterations.unwrap_or(50_000);
            bench_memory(iterations);
        }
        Mode::Maintenance => {
            let iterations = args.iterations.unwrap_or(10_000);
            bench_maintenance(iterations);
        }
        Mode::MaintenanceBatch => {
            let batches = args.iterations.unwrap_or(1_000);
            bench_maintenance_batch(batches, args.batch_size);
        }
        Mode::MaintenanceJournal => {
            let batches = args.iterations.unwrap_or(256);
            bench_maintenance_journal(batches, args.batch_size);
        }
        Mode::MaintenanceJournalCompact => {
            let iterations = args.iterations.unwrap_or(20);
            bench_maintenance_journal_compact(iterations, args.journal_tasks as u64);
        }
        Mode::Goals => {
            let iterations = args.iterations.unwrap_or(20_000);
            bench_goals(iterations);
        }
        Mode::Attention => {
            let iterations = args.iterations.unwrap_or(200_000);
            bench_attention(iterations);
        }
        Mode::Decision => {
            let iterations = args.iterations.unwrap_or(200_000);
            bench_decision(iterations);
        }
        Mode::Sandbox => {
            let iterations = args.iterations.unwrap_or(20_000);
            bench_sandbox(iterations);
        }
    }
}
