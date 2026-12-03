//! M29 集成测试：确定性神经平面、故障隔离、保护性反射与 Runtime 接线。
//!
//! 边界：这里的四类调质只是有界工程数值；测试不宣称情绪、人格或自我模型。

use fasti_core::{
    ActionKind, DeterministicSandbox, NeuralFaultReason, NeuralSignal, Payload, Runtime,
    SandboxZoneKind, KIND_NEURAL_AUTONOMIC_CHANGED, KIND_NEURAL_HANDLER_FAULT,
    KIND_NEURAL_MODE_BROADCAST, KIND_NEURAL_REFLEX, KIND_NEURAL_SALIENCE, KIND_SOMATIC_CHANGED,
    KIND_WORLD_ACTION, NEURAL_MAILBOX_CAPACITY, NEURAL_REFLEX_ACTION_KIND_CODE,
    NEURAL_REFLEX_STATE,
};

fn count_kind(events: &[fasti_core::Event], kind: u16) -> usize {
    events.iter().filter(|event| event.kind == kind).count()
}

#[test]
fn high_threat_takes_fixed_protective_reflex_without_decision_engine() {
    let mut runtime = Runtime::new(16, 256, 64);
    runtime.inject_world_event(0.9, 401);
    runtime.pump();

    let stats = runtime.stats();
    assert_eq!(stats.decisions, 0);
    assert_eq!(stats.actions_enqueued, 1);
    assert_eq!(runtime.snapshot().neural.reflex_count, 1);
    assert_eq!(runtime.snapshot().neural.salience_signals, 1);

    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .copied()
        .expect("protective reflex emits a world action");
    assert_eq!(
        action.payload.word(2),
        u64::from(NEURAL_REFLEX_ACTION_KIND_CODE)
    );
    assert_eq!(
        NEURAL_REFLEX_ACTION_KIND_CODE,
        ActionKind::MitigateThreat as u16
    );

    let somatic = runtime.snapshot().somatic;
    assert_eq!(somatic.current_action, ActionKind::MitigateThreat as u16);
    assert_eq!(somatic.reflex_state, NEURAL_REFLEX_STATE);

    let neural = runtime.snapshot().neural;
    assert_eq!(somatic.reflex_updated_ns, neural.last_reflex_ns);
    assert_eq!(neural.modulators.dopamine_bp, 6_000);
    assert_eq!(neural.modulators.serotonin_bp, 3_000);
    assert_eq!(neural.modulators.norepinephrine_bp, 9_000);
    assert_eq!(neural.modulators.acetylcholine_bp, 7_000);
    assert_eq!(neural.autonomic.sympathetic_bp, 8_000);
    assert_eq!(neural.autonomic.parasympathetic_bp, 2_000);
    assert_eq!(neural.autonomic.arousal_bp, 8_000);

    let audit: Vec<_> = runtime.audit().iter().copied().collect();
    assert_eq!(count_kind(&audit, KIND_NEURAL_SALIENCE), 1);
    assert_eq!(count_kind(&audit, KIND_NEURAL_MODE_BROADCAST), 4);
    assert_eq!(count_kind(&audit, KIND_NEURAL_AUTONOMIC_CHANGED), 1);
    assert_eq!(count_kind(&audit, KIND_NEURAL_REFLEX), 1);
    assert_eq!(count_kind(&audit, KIND_SOMATIC_CHANGED), 1);

    let world_event = audit
        .iter()
        .find(|event| event.kind == fasti_core::KIND_WORLD_EVENT)
        .expect("world event audit");
    let reflex = audit
        .iter()
        .find(|event| event.kind == KIND_NEURAL_REFLEX)
        .expect("reflex audit");
    assert_eq!(reflex.parents[0], world_event.id);
    assert_eq!(action.parents[0], world_event.id);
}

#[test]
fn reflex_action_still_passes_through_sandbox_gate_and_reduces_threat() {
    let mut runtime =
        Runtime::new(16, 256, 64).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    runtime.inject_world_event(0.9, 402);
    runtime.pump();

    assert_eq!(runtime.stats().decisions, 0);
    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().sandbox_action_failures, 0);
    assert_eq!(runtime.stats().learning_updates, 1);
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Threat)
            .level_bp,
        6_000
    );
    assert!(runtime
        .outputs()
        .any(|event| event.kind == KIND_WORLD_ACTION
            && event.payload.word(2) == u64::from(ActionKind::MitigateThreat as u16)));
}

#[test]
fn lower_threat_keeps_existing_high_level_decision_path() {
    let mut runtime = Runtime::new(16, 256, 64);
    runtime.inject_world_event(0.6, 403);
    runtime.pump();

    let stats = runtime.stats();
    assert!(stats.decisions >= 1);
    assert_eq!(runtime.snapshot().neural.reflex_count, 0);
    assert_eq!(runtime.snapshot().neural.salience_signals, 1);
    let audit: Vec<_> = runtime.audit().iter().copied().collect();
    assert_eq!(
        count_kind(&audit, KIND_NEURAL_REFLEX),
        0,
        "sub-reflex threat must not emit reflex audit"
    );
}

#[test]
fn handler_fault_and_mailbox_pressure_do_not_block_healthy_subscribers() {
    let mut runtime = Runtime::new(16, 256, 64);
    let faulty = runtime.subscribe_neural(KIND_NEURAL_REFLEX).unwrap();
    let healthy = runtime.subscribe_neural(KIND_NEURAL_REFLEX).unwrap();
    runtime
        .neural_plane_mut()
        .set_handler_fault(faulty, true)
        .unwrap();

    let signal = NeuralSignal {
        source: fasti_core::MODULE_NEURAL,
        kind: KIND_NEURAL_REFLEX,
        payload: Payload::new(7, 0, 0, 0),
    };
    let report = runtime.publish_neural(signal).unwrap();
    assert_eq!(report.delivered_subscriber_ids, [healthy]);
    assert_eq!(report.faults.len(), 1);
    assert_eq!(report.faults[0].reason, NeuralFaultReason::HandlerFault);
    let fault_audit: Vec<_> = runtime.audit().iter().copied().collect();
    assert_eq!(count_kind(&fault_audit, KIND_NEURAL_HANDLER_FAULT), 1);
    assert_eq!(runtime.neural_plane_mut().drain(healthy).unwrap().len(), 1);

    let mut isolated = Runtime::new(16, 256, 64);
    let bounded_id = isolated.subscribe_neural(KIND_NEURAL_REFLEX).unwrap();
    for index in 0..=u16::try_from(NEURAL_MAILBOX_CAPACITY).unwrap() {
        let attempt = isolated.publish_neural(NeuralSignal {
            source: fasti_core::MODULE_NEURAL,
            kind: KIND_NEURAL_REFLEX,
            payload: Payload::new(u64::from(index) + 1, 0, 0, 0),
        });
        if usize::from(index) < NEURAL_MAILBOX_CAPACITY {
            assert_eq!(attempt.unwrap().fault_count(), 0);
        } else {
            let full = attempt.unwrap();
            assert_eq!(full.fault_count(), 1);
            assert_eq!(full.faults[0].reason, NeuralFaultReason::MailboxFull);
        }
    }
    assert_eq!(
        isolated.neural_plane_mut().drain(bounded_id).unwrap().len(),
        NEURAL_MAILBOX_CAPACITY
    );
}

#[test]
fn identical_runs_produce_identical_neural_snapshots_and_audit_sequences() {
    let mut first = Runtime::new(16, 256, 64);
    let mut second = Runtime::new(16, 256, 64);
    first.inject_world_event(0.95, 404);
    second.inject_world_event(0.95, 404);
    first.pump();
    second.pump();

    assert_eq!(first.snapshot().neural, second.snapshot().neural);
    let first_audit: Vec<_> = first.audit().iter().copied().collect();
    let second_audit: Vec<_> = second.audit().iter().copied().collect();
    assert_eq!(first_audit, second_audit);
    assert_eq!(
        first.drain_outputs().collect::<Vec<_>>(),
        second.drain_outputs().collect::<Vec<_>>()
    );
}

#[test]
fn neural_plane_has_no_high_level_or_persistence_dependencies() {
    let source =
        std::fs::read_to_string(format!("{}/src/neural.rs", std::env!("CARGO_MANIFEST_DIR")))
            .expect("read neural.rs");

    for forbidden in [
        "crate::attention",
        "crate::decision",
        "crate::memory",
        "crate::goal_store",
        "crate::learning_store",
        "crate::runtime",
        "std::fs",
        "std::thread",
    ] {
        assert!(
            !source.contains(forbidden),
            "neural.rs must not reference {forbidden}"
        );
    }
}
