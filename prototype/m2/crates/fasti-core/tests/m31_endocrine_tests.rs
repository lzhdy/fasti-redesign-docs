//! M31 集成测试：内分泌慢变量来源、参数消费者、社会证据守卫和确定性重放。
//!
//! 这些通道只发布工程参数，不表达主观状态、人格结论或社会关系评价。

use fasti_core::{
    ActionKind, DeterministicSandbox, EndocrineChannel, ProgressWitness, Runtime,
    WorldInputRequest, KIND_ENDOCRINE_ADVANCED, KIND_ENDOCRINE_TRIGGERED, KIND_WORLD_ACTION,
};

fn trigger_count(runtime: &Runtime, channel: EndocrineChannel) -> usize {
    runtime
        .audit()
        .iter()
        .filter(|event| {
            event.kind == KIND_ENDOCRINE_TRIGGERED && event.payload.word(0) == channel as u64
        })
        .count()
}

fn sandbox_runtime() -> Runtime {
    Runtime::new(16, 256, 64).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0))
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

#[test]
fn social_channel_accepts_only_validated_other_envelopes() {
    let mut runtime = Runtime::new(16, 256, 64);

    runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 101))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::observer(9, 0.0, 102, 1))
        .unwrap();
    runtime.pump();
    assert_eq!(runtime.snapshot().endocrine.social, 0.5);
    assert_eq!(trigger_count(&runtime, EndocrineChannel::Social), 0);

    runtime
        .inject_world_envelope(WorldInputRequest::other(8, 0.0, 103, 2))
        .unwrap();
    runtime.pump();
    assert!(runtime.snapshot().endocrine.social > 0.5);
    assert_eq!(trigger_count(&runtime, EndocrineChannel::Social), 1);
}

#[test]
fn hpa_threat_changes_attention_audit_and_memory_encoding_strength() {
    let mut runtime = Runtime::new(16, 256, 64);
    runtime.inject_world_event(0.6, 201);
    runtime.pump();

    let endocrine = runtime.snapshot().endocrine;
    assert!(endocrine.hpa > 0.1);
    assert!(endocrine.hpt > 0.5);
    assert_eq!(trigger_count(&runtime, EndocrineChannel::Hpa), 1);

    let record = runtime
        .memory()
        .replay(0)
        .last()
        .expect("world memory record");
    assert!(record.strength_bp > 5_000);
    assert!(record.strength_bp <= 7_500);
}

#[test]
fn advance_writes_endocrine_decay_audit() {
    let mut runtime = Runtime::new(16, 256, 64);
    runtime.inject_world_event(0.6, 301);
    runtime.pump();
    let before = runtime.snapshot().endocrine.hpa;
    runtime.advance_ns(100_000_000);
    let after = runtime.snapshot().endocrine.hpa;

    assert!(after < before);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_ENDOCRINE_ADVANCED));
}

#[test]
fn hpt_scales_sandbox_fatigue_and_feeds_learning_ledger() {
    let mut runtime = sandbox_runtime();
    runtime.inject_world_event(0.9, 401);
    runtime.pump();
    assert_eq!(runtime.stats().actions_enqueued, 1);
    assert!((runtime.snapshot().somatic.fatigue - 5.94).abs() < 0.000_1);
    assert!(runtime.snapshot().endocrine.hpt > 0.5);

    republish_first_action(&mut runtime);
    assert_eq!(runtime.learning().updates_count(), 1);
    assert_eq!(runtime.learning().updates().len(), 1);
}

#[test]
fn high_threat_reflex_bypasses_high_level_endocrine_risk_gate() {
    let mut runtime = sandbox_runtime();
    assert_eq!(runtime.stats().decisions, 0);
    runtime.inject_world_event(0.9, 501);
    runtime.pump();

    assert_eq!(runtime.stats().decisions, 0);
    assert_eq!(runtime.stats().actions_enqueued, 1);
    assert!(runtime.drain_outputs().any(|event| {
        event.kind == KIND_WORLD_ACTION
            && event.payload.word(2) == u64::from(ActionKind::MitigateThreat as u16)
    }));
}

#[test]
fn sleep_recovery_restores_hpt_and_clears_reflex_fatigue() {
    let mut runtime = sandbox_runtime();
    runtime.inject_world_event(0.9, 402);
    runtime.pump();
    assert!(runtime.snapshot().endocrine.hpt > 0.5);
    assert!(runtime.snapshot().somatic.fatigue > 0.0);

    for _ in 0..3 {
        runtime.record_progress_witness(ProgressWitness::empty());
    }

    assert_eq!(runtime.snapshot().endocrine.hpt, 0.5);
    assert_eq!(runtime.snapshot().somatic.fatigue, 0.0);
}

#[test]
fn identical_m31_scripts_replay_endocrine_snapshots_and_audits() {
    let run = || {
        let mut runtime = sandbox_runtime();
        runtime
            .inject_world_envelope(WorldInputRequest::other(8, 0.0, 601, 1))
            .unwrap();
        runtime.pump();
        runtime.inject_world_event(0.9, 602);
        runtime.pump();
        republish_first_action(&mut runtime);
        runtime.advance_ns(500_000_000);
        let snapshot = runtime.snapshot().endocrine;
        let audit = runtime
            .audit()
            .iter()
            .map(|event| (event.kind, event.payload))
            .collect::<Vec<_>>();
        (snapshot, audit)
    };

    assert_eq!(run(), run());
}
