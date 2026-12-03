//! M32 集成测试：目标种类、世界动作、沙箱效果与学习反馈的语义对齐。
//!
//! 边界：这里的 Exploration/Capability 都是确定性工程目标和学习分桶，
//! 不宣称主观好奇心、人格成长、技能树或真实能力迁移。

use fasti_core::{
    ActionKind, DeterministicSandbox, DriveKind, GoalDraft, GoalKind, GoalOrigin, GoalStatus,
    Runtime, SandboxEventKind, SandboxZoneKind, KIND_WORLD_ACTION,
};

fn runtime(resource_bp: u16, threat_bp: u16, uncertainty_bp: u16, maintenance_bp: u16) -> Runtime {
    Runtime::new(32, 512, 32).with_sandbox(DeterministicSandbox::with_levels(
        resource_bp,
        threat_bp,
        uncertainty_bp,
        maintenance_bp,
    ))
}

fn draft(kind: GoalKind) -> GoalDraft {
    GoalDraft {
        kind,
        origin: GoalOrigin::WorldEvent,
        priority_bp: 8_000,
        target_bp: 5_000,
        review_at_ns: 1_000_000_000,
        abandon_after_ns: 100_000_000_000,
        cost_budget_bp: 20_000,
        parent_goal_id: None,
        reason_code: 32,
        evidence: 3_200,
    }
}

fn activate(runtime: &mut Runtime, kind: GoalKind) {
    let proposed = runtime.propose_goal(draft(kind)).expect("goal proposed");
    runtime
        .activate_goal(proposed.goal_id, 32, proposed.evidence)
        .expect("goal activated");
}

fn decide_and_execute(runtime: &mut Runtime) {
    runtime.decide_now();
    runtime.pump();
}

fn assert_completed(runtime: &Runtime, goal_id: u64) {
    assert_eq!(
        runtime.goals().goal(goal_id).expect("goal exists").status,
        GoalStatus::Completed
    );
}

#[test]
fn resource_and_capability_goals_use_advance_practice_and_learning_feedback() {
    for goal_kind in [GoalKind::Resource, GoalKind::Capability] {
        let mut runtime = runtime(10_000, 0, 0, 0);
        activate(&mut runtime, goal_kind);

        decide_and_execute(&mut runtime);
        assert_eq!(runtime.stats().sandbox_actions, 1);
        assert_eq!(runtime.stats().learning_updates, 1);
        let goal = runtime.goals().goal(1).expect("goal exists");
        assert_eq!(goal.status, GoalStatus::Active);
        assert_eq!(goal.progress_bp, 2_500);

        decide_and_execute(&mut runtime);
        assert_eq!(runtime.stats().sandbox_actions, 2);
        assert_eq!(runtime.stats().learning_updates, 2);
        assert_completed(&runtime, 1);
        assert_eq!(
            runtime
                .sandbox()
                .unwrap()
                .zone(SandboxZoneKind::Resource)
                .level_bp,
            8_000
        );
    }
}

#[test]
fn safety_maintenance_and_exploration_goals_bind_their_dedicated_actions() {
    let cases = [
        (
            GoalKind::Safety,
            DriveKind::Threat,
            SandboxEventKind::Threat,
            SandboxZoneKind::Threat,
            ActionKind::MitigateThreat,
        ),
        (
            GoalKind::Maintenance,
            DriveKind::Maintenance,
            SandboxEventKind::Maintenance,
            SandboxZoneKind::Maintenance,
            ActionKind::Maintain,
        ),
        (
            GoalKind::Exploration,
            DriveKind::Uncertainty,
            SandboxEventKind::Uncertainty,
            SandboxZoneKind::Uncertainty,
            ActionKind::Observe,
        ),
    ];

    for (goal_kind, drive_kind, event_kind, zone_kind, expected_action) in cases {
        let amount = if goal_kind == GoalKind::Exploration {
            2_500
        } else {
            3_000
        };
        let mut runtime = runtime(10_000, 0, 0, 0);
        runtime.set_drive(drive_kind, amount).expect("drive set");
        runtime.inject_sandbox_event(event_kind, amount);
        activate(&mut runtime, goal_kind);

        decide_and_execute(&mut runtime);

        assert_eq!(runtime.stats().sandbox_actions, 1);
        assert_eq!(runtime.stats().learning_updates, 1);
        assert_eq!(runtime.sandbox().unwrap().zone(zone_kind).level_bp, 0);
        if goal_kind == GoalKind::Exploration {
            let goal = runtime.goals().goal(1).expect("goal exists");
            assert_eq!(goal.status, GoalStatus::Active);
            assert_eq!(goal.progress_bp, 4_500);
            decide_and_execute(&mut runtime);
            assert_eq!(runtime.stats().sandbox_actions, 2);
            assert_eq!(runtime.stats().learning_updates, 2);
        }
        assert_completed(&runtime, 1);
        assert!(runtime.outputs().any(|event| {
            event.kind == KIND_WORLD_ACTION
                && event.payload.word(2) == expected_action.code() as u64
                && event.payload.word(3) == 1
        }));
    }
}

#[test]
fn protective_reflex_binds_an_active_safety_goal() {
    let mut runtime = runtime(10_000, 0, 0, 0);
    activate(&mut runtime, GoalKind::Safety);

    runtime.inject_world_event(0.9, 901);
    runtime.pump();

    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .expect("reflex world action");
    assert_eq!(
        action.payload.word(2),
        ActionKind::MitigateThreat.code() as u64
    );
    assert_eq!(action.payload.word(3), 1);
    let goal = runtime.goals().goal(1).expect("safety goal exists");
    assert_eq!(goal.status, GoalStatus::Active);
    assert_eq!(goal.progress_bp, 3_000);
    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().learning_updates, 1);
}

fn run_full_m32_script(runtime: &mut Runtime) {
    activate(runtime, GoalKind::Resource);
    decide_and_execute(runtime);
    decide_and_execute(runtime);

    activate(runtime, GoalKind::Capability);
    decide_and_execute(runtime);
    decide_and_execute(runtime);

    runtime.set_drive(DriveKind::Threat, 3_000).unwrap();
    runtime.inject_sandbox_event(SandboxEventKind::Threat, 3_000);
    activate(runtime, GoalKind::Safety);
    decide_and_execute(runtime);

    runtime.set_drive(DriveKind::Uncertainty, 2_500).unwrap();
    runtime.inject_sandbox_event(SandboxEventKind::Uncertainty, 2_500);
    activate(runtime, GoalKind::Exploration);
    decide_and_execute(runtime);
    decide_and_execute(runtime);

    runtime.set_drive(DriveKind::Maintenance, 3_000).unwrap();
    runtime.inject_sandbox_event(SandboxEventKind::Maintenance, 3_000);
    activate(runtime, GoalKind::Maintenance);
    decide_and_execute(runtime);
}

#[test]
fn identical_m32_scripts_replay_goal_sandbox_learning_and_audit_state() {
    let mut first = runtime(10_000, 0, 0, 0);
    let mut second = runtime(10_000, 0, 0, 0);

    run_full_m32_script(&mut first);
    run_full_m32_script(&mut second);

    assert_eq!(first.snapshot(), second.snapshot());
    let first_audit: Vec<_> = first.audit().iter().copied().collect();
    let second_audit: Vec<_> = second.audit().iter().copied().collect();
    assert_eq!(first_audit, second_audit);
    assert_eq!(first.stats().sandbox_actions, 8);
    assert_eq!(first.stats().learning_updates, 8);
    for goal_id in 1..=5 {
        assert_completed(&first, goal_id);
        assert_completed(&second, goal_id);
    }
}
