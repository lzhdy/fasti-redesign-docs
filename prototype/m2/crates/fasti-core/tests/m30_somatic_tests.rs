//! M30 集成测试：躯体状态来源、内感受消费者、睡眠调节和热接口裁剪。
//!
//! 边界：疲劳、睡眠压力和完整性都是工程阈值，不代表主观感受或身体意识。

use fasti_core::{
    ActionKind, Appraisal, AttentionCandidate, AttentionDecisionKind, AttentionSource,
    DeterministicSandbox, DriveKind, PortError, ProgressWitness, Runtime, SomaticField,
    SomaticPort, SomaticState, KIND_WORLD_ACTION,
};

fn reflex_runtime() -> Runtime {
    Runtime::new(16, 256, 64).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0))
}

fn trigger_reflex(runtime: &mut Runtime, evidence: u64) {
    runtime.inject_world_event(0.9, evidence);
    runtime.pump();
}

fn republish_first_action(runtime: &mut Runtime) {
    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .cloned()
        .expect("world action");
    runtime.publisher().publish(action).unwrap();
    runtime.pump();
}

fn goal_candidate(id: u64, now_ns: u64) -> AttentionCandidate {
    AttentionCandidate {
        id,
        source: AttentionSource::Goal,
        goal_id: None,
        appraisal: Appraisal::new(0, 0, 10_000, 0, 10_000, 0),
        created_at_ns: now_ns,
        expires_at_ns: now_ns + 5_000_000_000,
        reason_code: 0,
        evidence: id,
    }
}

#[test]
fn action_load_failure_damage_and_maintenance_repair_close_the_somatic_loop() {
    let mut runtime = reflex_runtime();
    trigger_reflex(&mut runtime, 501);
    assert!((runtime.snapshot().somatic.fatigue - 5.94).abs() < 0.000_1);
    assert_eq!(runtime.snapshot().somatic.integrity, 1.0);

    republish_first_action(&mut runtime);
    republish_first_action(&mut runtime);
    assert_eq!(runtime.stats().sandbox_action_failures, 2);
    let damaged_integrity = runtime.snapshot().somatic.integrity;
    assert!((damaged_integrity - 0.8).abs() < f32::EPSILON);

    runtime.drain_outputs().count();
    runtime.set_drive(DriveKind::Maintenance, 9_000).unwrap();
    runtime.decide_now();
    runtime.pump();

    assert!(runtime.drain_outputs().any(|event| {
        event.kind == KIND_WORLD_ACTION
            && event.payload.word(2) == u64::from(ActionKind::Maintain as u16)
    }));
    let repaired_integrity = runtime.snapshot().somatic.integrity;
    assert!((repaired_integrity - 0.9).abs() < f32::EPSILON);
}

#[test]
fn repeated_no_progress_triggers_sleep_and_recovers_fatigue() {
    let mut runtime = reflex_runtime();
    trigger_reflex(&mut runtime, 502);
    assert!((runtime.snapshot().somatic.fatigue - 5.94).abs() < 0.000_1);

    for _ in 0..2 {
        assert_eq!(
            runtime.record_progress_witness(ProgressWitness::empty()),
            fasti_core::AttentionDisposition::Continue
        );
    }
    let disposition = runtime.record_progress_witness(ProgressWitness::empty());
    assert_eq!(disposition, fasti_core::AttentionDisposition::Sleep);
    let somatic = runtime.snapshot().somatic;
    assert_eq!(somatic.sleep_pressure, 0.0);
    assert_eq!(somatic.fatigue, 0.0);
    assert!(runtime.stats().attention_sleeps >= 1);
}

#[test]
fn maintenance_debt_can_open_sleep_window_but_reflex_still_fires() {
    let mut runtime = reflex_runtime();
    runtime.set_drive(DriveKind::Maintenance, 9_000).unwrap();
    for _ in 0..16 {
        runtime.advance_ns(100_000_000);
    }
    assert_eq!(runtime.snapshot().somatic.sleep_pressure, 80.0);

    let now_ns = 1_600_000_000;
    let decision = runtime.submit_attention_candidate(goal_candidate(1, now_ns));
    assert_eq!(decision.kind, AttentionDecisionKind::Shelve);
    assert_eq!(runtime.attention().is_sleeping(now_ns), true);

    let decisions_before = runtime.stats().decisions;
    trigger_reflex(&mut runtime, 503);
    assert_eq!(runtime.stats().decisions, decisions_before);
    assert_eq!(runtime.stats().actions_enqueued, 1);
    assert!(runtime.drain_outputs().any(|event| {
        event.kind == KIND_WORLD_ACTION
            && event.payload.word(2) == u64::from(ActionKind::MitigateThreat as u16)
    }));
}

#[test]
fn thermal_remains_an_explicit_unavailable_interface_slot() {
    let mut somatic = SomaticState::default();
    assert_eq!(
        SomaticPort::request_change(&mut somatic, SomaticField::Thermal, 42.0),
        Err(PortError::Unavailable)
    );
    let snapshot = somatic.snapshot();
    assert_eq!(snapshot.integrity, 1.0);
    assert_eq!(snapshot.fatigue, 0.0);
    assert_eq!(snapshot.sleep_pressure, 0.0);
}

#[test]
fn identical_m30_runs_produce_identical_somatic_snapshots_and_audits() {
    let run = || {
        let mut runtime = reflex_runtime();
        trigger_reflex(&mut runtime, 504);
        republish_first_action(&mut runtime);
        for _ in 0..3 {
            runtime.record_progress_witness(ProgressWitness::empty());
        }
        let snapshot = runtime.snapshot().somatic;
        let audit = runtime
            .audit()
            .iter()
            .map(|event| (event.kind, event.payload))
            .collect::<Vec<_>>();
        (snapshot, audit)
    };
    assert_eq!(run(), run());
}
