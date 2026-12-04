use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use fasti_autonomy::{
    learning_effectiveness, run_benchmarks, run_ticks, AutonomyConfig, AutonomyError,
};
use fasti_core::{
    FaultMode, FaultingStore, GoalDraft, GoalKind, GoalOrigin, Runtime, KIND_AUDIT_FAULT,
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "fasti-m25-{label}-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> PathBuf {
        self.0.clone()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn config(dir: &TempDir) -> AutonomyConfig {
    AutonomyConfig {
        tick_interval: Duration::from_millis(20),
        restart_interval: Duration::from_millis(140),
        decision_interval: Duration::from_millis(40),
        goal_cooldown: Duration::from_millis(500),
        progress_interval: Duration::from_secs(60),
        state_dir: dir.path(),
        require_completion: true,
        ..AutonomyConfig::default()
    }
}

#[test]
fn same_script_and_restarts_produce_identical_trace() {
    let first_dir = TempDir::new("replay-a");
    let second_dir = TempDir::new("replay-b");
    let first = run_ticks(&config(&first_dir), 300).expect("first replay");
    let second = run_ticks(&config(&second_dir), 300).expect("second replay");

    assert!(first.passed);
    assert!(second.passed);
    assert_eq!(first.trace_hash, second.trace_hash);
    assert_eq!(first.ticks, second.ticks);
    assert_eq!(first.restarts, second.restarts);
    assert_eq!(first.world_events, second.world_events);
    assert_eq!(first.decisions, second.decisions);
    assert_eq!(first.sandbox_actions, second.sandbox_actions);
    assert_eq!(first.learning_updates, second.learning_updates);
    assert_eq!(first.goal_proposals, second.goal_proposals);
    assert_eq!(first.goal_transitions, second.goal_transitions);
    assert!(first.idle_exploration_goals > 0);
    assert_eq!(first.internal_drive_goals, 0);
    assert_eq!(first.completed_goals, second.completed_goals);
    assert_eq!(first.final_zones, second.final_zones);
}

#[test]
fn liveness_report_tracks_progress_windows_and_model_fault_baseline() {
    let dir = TempDir::new("liveness");
    let report = run_ticks(&config(&dir), 300).expect("liveness report");

    assert!(report.passed);
    assert_eq!(report.liveness_window_ticks, 50);
    assert_eq!(report.max_allowed_progress_gap_ticks, 500);
    assert_eq!(report.progress_windows, 6);
    assert_eq!(report.stalled_windows, 0);
    assert!(report.last_progress_tick > 0);
    assert!(report.max_progress_gap_ticks <= report.max_allowed_progress_gap_ticks);
    assert!(report.max_progress_gap_ticks <= report.ticks);
    assert_eq!(report.self_model_faults, 0);
    assert_eq!(report.other_model_faults, 0);
    assert_eq!(report.social_mirror_faults, 0);
    let json = report.to_json();
    assert!(json.contains("\"last_progress_tick\":"));
    assert!(json.contains("\"social_mirror_faults\":0"));
}

#[test]
fn liveness_config_rejects_zero_windows_and_gap_limits() {
    let dir = TempDir::new("invalid-liveness");
    let mut invalid_window = config(&dir);
    invalid_window.liveness_window_ticks = 0;
    assert!(matches!(
        run_ticks(&invalid_window, 1),
        Err(AutonomyError::InvalidConfig(message))
            if message == "liveness window ticks must be > 0"
    ));

    let mut invalid_gap = config(&dir);
    invalid_gap.max_allowed_progress_gap_ticks = 0;
    assert!(matches!(
        run_ticks(&invalid_gap, 1),
        Err(AutonomyError::InvalidConfig(message))
            if message == "max allowed progress gap ticks must be > 0"
    ));
}

#[test]
fn restart_recovers_goals_without_loss_or_duplicate_completion() {
    let dir = TempDir::new("restart");
    let report = run_ticks(&config(&dir), 500).expect("restart soak");

    assert!(report.passed);
    assert!(report.restarts > 0);
    assert_eq!(report.lost_goals, 0);
    assert_eq!(report.duplicate_completions, 0);
    assert_eq!(report.completed_transitions, report.completed_goals as u64);
    assert!(report.sandbox_actions > 0);
    assert!(report.learning_updates > 0);
    assert_eq!(report.audit_faults, 0);
    assert!(report.max_goal_len <= fasti_core::DEFAULT_GOAL_CAPACITY);
    assert!(report.max_learning_entries <= fasti_core::DEFAULT_LEARNING_CAPACITY);
    assert!(report.last_progress_tick > 0);
    assert!(report.progress_windows > 0);
    assert_eq!(report.self_model_faults, 0);
    assert_eq!(report.other_model_faults, 0);
    assert_eq!(report.social_mirror_faults, 0);
}

#[test]
fn learning_prediction_error_improves_for_fixed_context() {
    let (early, late) = learning_effectiveness(200);
    assert!(early > 0);
    assert!(late < early, "early={early}, late={late}");
}

#[test]
fn memory_fault_is_audited_without_stopping_the_loop() {
    let mut runtime = Runtime::with_store(16, 128, 16, FaultingStore::new(FaultMode::Unavailable))
        .with_sandbox(fasti_core::DeterministicSandbox::with_levels(
            8_000, 0, 1_500, 500,
        ));
    let proposed = runtime
        .propose_goal(GoalDraft {
            kind: GoalKind::Exploration,
            origin: GoalOrigin::InternalDrive,
            priority_bp: 7_000,
            target_bp: 2_500,
            review_at_ns: 1_000_000_000,
            abandon_after_ns: 10_000_000_000,
            cost_budget_bp: 10_000,
            parent_goal_id: None,
            reason_code: 1,
            evidence: 1,
        })
        .expect("propose");
    runtime
        .activate_goal(proposed.goal_id, 2, 1)
        .expect("activate");
    runtime.inject_world_event(0.5, 1);
    runtime.pump();
    runtime.decide_now();
    runtime.pump();

    assert!(runtime.stats().sandbox_actions > 0);
    assert!(runtime.stats().memory_write_failures > 0);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_AUDIT_FAULT));
    assert_eq!(runtime.clock().now_ns(), 0);
}

#[test]
fn internal_sleep_recovery_keeps_loop_active_without_fuel_injection() {
    let dir = TempDir::new("energy");
    let config = AutonomyConfig {
        tick_interval: Duration::from_millis(100),
        restart_interval: Duration::from_secs(300),
        decision_interval: Duration::from_secs(1),
        goal_cooldown: Duration::from_secs(45),
        progress_interval: Duration::from_secs(60),
        state_dir: dir.path(),
        require_completion: true,
        ..AutonomyConfig::default()
    };
    let report = run_ticks(&config, 600).expect("60s autonomy run");
    assert!(report.passed);
    assert!(report.sandbox_actions > 25, "{}", report.to_json());
    assert!(report.learning_updates > 25, "{}", report.to_json());
    assert!(
        report.attention_sleeps > 0,
        "internal Sleep recovery must be exercised without external fuel injection: {}",
        report.to_json()
    );
}

#[test]
fn tick_benchmarks_remain_within_l2_l3_budgets() {
    let dir = TempDir::new("bench");
    let report = run_benchmarks(1_000, &dir.path()).expect("benchmarks");
    assert!(report.cognitive_tick.p99_ns < 50_000_000);
    assert!(report.regulation_tick.p99_ns < 100_000_000);
}
