use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use fasti_core::{
    DriveKind, FileGoalStore, GoalDraft, GoalKind, GoalOrigin, GoalStatus, GoalStorePort,
    GoalTransition, InMemoryGoalStore, InMemoryStore, PortError, Runtime, RuntimeGoalError,
    KIND_AUDIT_FAULT, KIND_DRIVE_CHANGED, KIND_GOAL_PROPOSED, KIND_GOAL_RESTORED,
    KIND_GOAL_TRANSITION,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn goal_path() -> PathBuf {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fasti-m21-goals-{}-{counter}.jsonl",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn draft() -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 7_000,
        target_bp: 10_000,
        review_at_ns: 1_000,
        abandon_after_ns: 10_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 11,
        evidence: 42,
    }
}

#[derive(Debug, Default)]
struct FailingGoalStore;

impl GoalStorePort for FailingGoalStore {
    fn load_goals(&mut self) -> Result<Option<fasti_core::GoalLedgerSnapshot>, PortError> {
        Ok(None)
    }

    fn append_goal_transition(
        &mut self,
        _transition: &GoalTransition,
        _goal: &fasti_core::Goal,
        _drives: fasti_core::DriveState,
    ) -> Result<bool, PortError> {
        Err(PortError::Unavailable)
    }

    fn save_drives(&mut self, _drives: fasti_core::DriveState) -> Result<(), PortError> {
        Err(PortError::Unavailable)
    }

    fn replace_goal_snapshot(
        &mut self,
        _snapshot: &fasti_core::GoalLedgerSnapshot,
    ) -> Result<(), PortError> {
        Err(PortError::Unavailable)
    }
}

#[test]
fn world_event_does_not_create_or_activate_goals() {
    let mut runtime = Runtime::new(16, 128, 16);
    runtime.inject_world_event(0.8, 7);
    assert_eq!(runtime.pump(), 2);
    assert_eq!(runtime.snapshot().goal_len, 0);
    assert_eq!(runtime.snapshot().active_goal_len, 0);
    assert_eq!(runtime.stats().goal_proposals, 0);
    assert_eq!(runtime.stats().goal_transitions, 0);
}

#[test]
fn goal_lifecycle_is_audited_and_bounded() {
    let mut runtime = Runtime::new(16, 256, 16);
    let proposed = runtime.propose_goal(draft()).unwrap();
    assert_eq!(proposed.goal_id, 1);
    assert_eq!(runtime.snapshot().goal_len, 1);
    assert_eq!(runtime.stats().goal_proposals, 1);

    runtime.activate_goal(1, 12, 43).unwrap();
    runtime.record_goal_progress(1, 5_000, 13, 44).unwrap();
    let completed = runtime.complete_goal(1, 14, 45).unwrap();
    assert_eq!(completed.to_status, GoalStatus::Completed);
    assert_eq!(runtime.goals().goal(1).unwrap().version, 4);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 5_000);
    assert_eq!(runtime.stats().goal_transitions, 3);
    assert_eq!(runtime.snapshot().active_goal_len, 0);
    assert_eq!(runtime.snapshot().goal_transition_len, 4);

    let audit = runtime.audit();
    assert_eq!(
        audit
            .iter()
            .filter(|event| event.kind == KIND_GOAL_PROPOSED)
            .count(),
        1
    );
    assert_eq!(
        audit
            .iter()
            .filter(|event| event.kind == KIND_GOAL_TRANSITION)
            .count(),
        3
    );
}

#[test]
fn file_goal_store_restore_continues_ids_and_drives() {
    let path = goal_path();
    {
        let mut runtime = Runtime::<InMemoryStore, FileGoalStore>::with_stores(
            16,
            128,
            16,
            InMemoryStore::new(16),
            FileGoalStore::new(&path).unwrap(),
        );
        runtime.add_drive(DriveKind::Threat, 600).unwrap();
        runtime.propose_goal(draft()).unwrap();
        runtime.activate_goal(1, 12, 43).unwrap();
        runtime.compact_goals().unwrap();
    }

    let mut restored = Runtime::<InMemoryStore, FileGoalStore>::with_stores(
        16,
        128,
        16,
        InMemoryStore::new(16),
        FileGoalStore::new(&path).unwrap(),
    );
    assert_eq!(restored.restore_goals().unwrap(), 1);
    assert_eq!(restored.goals().goal(1).unwrap().status, GoalStatus::Active);
    assert_eq!(restored.drives().get(DriveKind::Threat), 600);
    assert_eq!(restored.propose_goal(draft()).unwrap().goal_id, 2);
    assert!(restored
        .audit()
        .iter()
        .any(|event| event.kind == KIND_GOAL_RESTORED));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn goal_store_failure_rolls_back_hot_state_and_audits() {
    let mut runtime = Runtime::<InMemoryStore, FailingGoalStore>::with_stores(
        16,
        128,
        16,
        InMemoryStore::new(16),
        FailingGoalStore,
    );
    assert_eq!(
        runtime.propose_goal(draft()),
        Err(RuntimeGoalError::Store(PortError::Unavailable))
    );
    assert_eq!(runtime.snapshot().goal_len, 0);
    assert_eq!(runtime.stats().goal_store_failures, 1);
    assert_eq!(
        runtime
            .audit()
            .iter()
            .filter(|event| event.kind == KIND_AUDIT_FAULT)
            .count(),
        1
    );
}

#[test]
fn drive_update_failure_rolls_back_and_audits() {
    let mut runtime = Runtime::<InMemoryStore, FailingGoalStore>::with_stores(
        16,
        128,
        16,
        InMemoryStore::new(16),
        FailingGoalStore,
    );
    assert_eq!(
        runtime.add_drive(DriveKind::Energy, 500),
        Err(RuntimeGoalError::Store(PortError::Unavailable))
    );
    assert_eq!(runtime.drives().get(DriveKind::Energy), 0);
    assert_eq!(runtime.stats().drive_update_failures, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_AUDIT_FAULT));
}

#[test]
fn drive_updates_are_bounded_and_audited() {
    let mut runtime = Runtime::new(16, 128, 16);
    assert_eq!(runtime.add_drive(DriveKind::Threat, 8_000).unwrap(), 8_000);
    assert_eq!(runtime.add_drive(DriveKind::Threat, 8_000).unwrap(), 10_000);
    runtime.decay_drives(2_500).unwrap();
    assert_eq!(runtime.drives().get(DriveKind::Threat), 7_500);
    assert_eq!(runtime.stats().drive_updates, 3);
    assert_eq!(
        runtime
            .audit()
            .iter()
            .filter(|event| event.kind == KIND_DRIVE_CHANGED)
            .count(),
        3
    );
}

#[test]
fn in_memory_goal_store_supports_explicit_restore() {
    let mut runtime = Runtime::<InMemoryStore, InMemoryGoalStore>::with_stores(
        16,
        128,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(16),
    );
    runtime.propose_goal(draft()).unwrap();
    runtime.activate_goal(1, 12, 43).unwrap();
    assert_eq!(runtime.restore_goals().unwrap(), 1);
    assert_eq!(runtime.goals().goal(1).unwrap().status, GoalStatus::Active);
    assert_eq!(runtime.stats().goal_restores, 1);
}
