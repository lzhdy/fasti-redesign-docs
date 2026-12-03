use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use fasti_core::{
    ActionKind, DeterministicSandbox, Event, FileGoalStore, GoalDraft, GoalKind, GoalOrigin,
    GoalStatus, GoalStorePort, GoalTransitionKind, InMemoryGoalStore, InMemoryLearningStore,
    InMemoryStore, MotivationEvidenceSnapshot, MotivationGoalRequest, MotivationTrigger, Payload,
    Runtime, KIND_AUDIT_FAULT, KIND_WORLD_ACTION, MODULE_ACTION, MODULE_WORLD,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn goal_path() -> PathBuf {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fasti-m28-goals-{}-{counter}.jsonl",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn request(
    resource_bp: u16,
    threat_bp: u16,
    uncertainty_bp: u16,
    maintenance_bp: u16,
    idle_sequence: usize,
) -> MotivationGoalRequest {
    MotivationGoalRequest {
        now_ns: 0,
        resource_bp,
        threat_bp,
        uncertainty_bp,
        maintenance_bp,
        idle_sequence,
    }
}

fn capability_goal_draft() -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Capability,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_500,
        target_bp: 10_000,
        review_at_ns: 5_000_000_000,
        abandon_after_ns: 120_000_000_000,
        cost_budget_bp: 20_000,
        parent_goal_id: None,
        reason_code: 1,
        evidence: 100,
    }
}

fn proposed_evidence(runtime: &Runtime, goal_id: u64) -> u64 {
    runtime
        .goals()
        .transitions()
        .find(|transition| {
            transition.goal_id == goal_id && transition.kind == GoalTransitionKind::Proposed
        })
        .unwrap()
        .evidence
}

fn publish_advance_goal(runtime: &mut Runtime, action_id: u32, goal_id: u64) {
    let event = Event::new(
        action_id,
        runtime.clock().now_ns(),
        MODULE_ACTION,
        MODULE_WORLD,
        KIND_WORLD_ACTION,
        Payload::new(
            u64::from(action_id),
            0x0000_0001_3dcc_cccd,
            ActionKind::AdvanceGoal.code() as u64,
            goal_id,
        ),
    );
    runtime.publisher().publish(event).unwrap();
    runtime.pump();
}

#[test]
fn motivation_goal_carries_internal_drive_evidence_snapshot() {
    let mut runtime = Runtime::new(16, 256, 16);
    let (_, activated) = runtime
        .propose_motivation_goal(request(2_000, 0, 0, 0, 0))
        .unwrap()
        .unwrap();

    assert_eq!(activated.goal_id, 1);
    let goal = runtime.goals().goal(1).unwrap();
    assert_eq!(goal.status, GoalStatus::Active);
    assert_eq!(goal.kind, GoalKind::Resource);
    assert_eq!(goal.origin, GoalOrigin::InternalDrive);

    let evidence = MotivationEvidenceSnapshot::decode_zone_evidence(
        MotivationTrigger::DrivePressure,
        proposed_evidence(&runtime, 1),
    )
    .unwrap();
    assert_eq!(evidence.resource_bp, 2_000);
    assert_eq!(evidence.threat_bp, 0);
}

#[test]
fn idle_fallback_uses_non_endogenous_origin() {
    let mut runtime = Runtime::new(16, 256, 16);
    runtime
        .propose_motivation_goal(request(10_000, 0, 0, 0, 0))
        .unwrap()
        .unwrap();

    let goal = runtime.goals().goal(1).unwrap();
    assert_eq!(goal.kind, GoalKind::Exploration);
    assert_eq!(goal.origin, GoalOrigin::IdleExploration);
    assert_ne!(proposed_evidence(&runtime, 1), 0);
}

#[test]
fn real_failed_advance_goal_creates_one_action_outcome_resource_follow_up() {
    let mut runtime =
        Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::with_levels(0, 0, 0, 0));
    runtime.propose_goal(capability_goal_draft()).unwrap();
    runtime.activate_goal(1, 1, 100).unwrap();

    publish_advance_goal(&mut runtime, 1, 1);

    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().sandbox_action_failures, 1);
    let parent = runtime.goals().goal(1).unwrap();
    assert_eq!(parent.progress_bp, 0);
    let follow_up = runtime.goals().goal(2).unwrap();
    assert_eq!(follow_up.kind, GoalKind::Resource);
    assert_eq!(follow_up.origin, GoalOrigin::ActionOutcome);
    assert_eq!(follow_up.parent_goal_id, Some(1));
    assert_eq!(follow_up.status, GoalStatus::Active);
    assert_ne!(proposed_evidence(&runtime, 2), 0);

    publish_advance_goal(&mut runtime, 2, 1);
    assert_eq!(runtime.stats().sandbox_action_failures, 2);
    assert!(runtime.goals().goal(3).is_none());
}

#[test]
fn full_goal_ledger_audits_capacity_without_committing_follow_up() {
    let mut runtime =
        Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::with_levels(0, 0, 0, 0));
    runtime.propose_goal(capability_goal_draft()).unwrap();
    runtime.activate_goal(1, 1, 100).unwrap();
    for _ in 2..=64 {
        runtime.propose_goal(capability_goal_draft()).unwrap();
    }
    assert_eq!(runtime.snapshot().goal_len, 64);

    publish_advance_goal(&mut runtime, 1, 1);

    assert!(runtime.goals().goal(65).is_none());
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.stats().drive_update_failures, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_AUDIT_FAULT));
}

#[test]
fn idle_exploration_origin_round_trips_through_file_goal_store() {
    let path = goal_path();
    {
        let mut runtime =
            Runtime::<InMemoryStore, FileGoalStore, InMemoryLearningStore>::with_stores(
                16,
                256,
                16,
                InMemoryStore::new(16),
                FileGoalStore::new(&path).unwrap(),
            );
        runtime
            .propose_motivation_goal(request(10_000, 0, 0, 0, 0))
            .unwrap()
            .unwrap();
    }

    let mut restored = Runtime::<InMemoryStore, FileGoalStore, InMemoryLearningStore>::with_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        FileGoalStore::new(&path).unwrap(),
    );
    assert_eq!(restored.restore_goals().unwrap(), 1);
    assert_eq!(
        restored.goals().goal(1).unwrap().origin,
        GoalOrigin::IdleExploration
    );

    let mut next = InMemoryGoalStore::new(256);
    let snapshot = restored.goals().snapshot();
    next.replace_goal_snapshot(&snapshot).unwrap();
    assert_eq!(
        next.snapshot().unwrap().goals[0].origin,
        GoalOrigin::IdleExploration
    );
    let _ = std::fs::remove_file(&path);
}
