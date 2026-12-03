use fasti_core::{
    Appraisal, AttentionCandidate, AttentionConfig, AttentionDecisionKind, AttentionReason,
    AttentionSource, Event, Payload, ProgressWitness, Runtime, KIND_ATTENTION_DECISION,
    KIND_ATTENTION_SLEEP, KIND_PROGRESS_WITNESS, KIND_WORLD_ACTION, MODULE_WORLD,
};

fn candidate(id: u64, goal_id: Option<u64>, appraisal: Appraisal) -> AttentionCandidate {
    AttentionCandidate {
        id,
        source: if goal_id.is_some() {
            AttentionSource::Goal
        } else {
            AttentionSource::WorldEvent
        },
        goal_id,
        appraisal,
        created_at_ns: 0,
        expires_at_ns: 5_000_000_000,
        reason_code: 0,
        evidence: id,
    }
}

#[test]
fn world_event_appraisal_is_audited_without_goal_privilege() {
    let mut runtime = Runtime::new(16, 256, 16);
    let event = runtime.inject_world_event(0.6, 42);
    runtime.pump();

    let snapshot = runtime.snapshot();
    assert_eq!(snapshot.attention_focus_len, 1);
    assert_eq!(snapshot.goal_len, 0);
    assert_eq!(runtime.stats().attention_submitted, 1);
    assert_eq!(runtime.stats().attention_admitted, 1);

    let decision = runtime
        .audit()
        .iter()
        .find(|audit| audit.kind == KIND_ATTENTION_DECISION)
        .unwrap();
    assert_eq!(decision.parent_len, 1);
    assert_eq!(decision.parents[0], event.id);
    assert_eq!(decision.payload.word(0), event.id as u64);
    assert_eq!(
        decision.payload.word(1) & 0xffff,
        AttentionDecisionKind::Admit.code() as u64
    );

    let witness = runtime
        .audit()
        .iter()
        .find(|audit| audit.kind == KIND_PROGRESS_WITNESS)
        .unwrap();
    let witness_bits = ProgressWitness::from_bits(witness.payload.word(0) as u8);
    assert!(witness_bits.contains(ProgressWitness::NEW_EVIDENCE));
    assert!(witness_bits.contains(ProgressWitness::EFFECTIVE_DECISION));
}

#[test]
fn repeated_non_threat_content_reduces_novelty_and_salience() {
    let mut runtime = Runtime::new(16, 256, 16);
    runtime.inject_world_event(0.0, 42);
    runtime.pump();
    runtime.inject_world_event(0.0, 42);
    runtime.pump();

    let saliences = runtime
        .audit()
        .iter()
        .filter(|audit| audit.kind == KIND_ATTENTION_DECISION)
        .map(|audit| audit.payload.word(2))
        .collect::<Vec<_>>();
    assert_eq!(saliences.len(), 2);
    assert_eq!(saliences[0], 0);
    assert_eq!(saliences[1], 0);
    assert_eq!(runtime.stats().attention_degraded, 2);
}

#[test]
fn repeated_threat_content_keeps_deterministic_endocrine_attention_bias() {
    let mut runtime = Runtime::new(16, 256, 16);
    runtime.inject_world_event(0.6, 42);
    runtime.pump();
    runtime.inject_world_event(0.6, 42);
    runtime.pump();

    let saliences = runtime
        .audit()
        .iter()
        .filter(|audit| audit.kind == KIND_ATTENTION_DECISION)
        .map(|audit| audit.payload.word(2))
        .collect::<Vec<_>>();
    assert_eq!(saliences.len(), 2);
    assert_eq!(saliences[0], 3_740);
    assert_eq!(saliences[1], 3_280);
    assert_eq!(runtime.stats().attention_degraded, 0);
}

#[test]
fn high_threat_preempts_lower_salience_focus() {
    let config = AttentionConfig {
        focus_capacity: 1,
        preempt_threshold_bp: 7_000,
        hysteresis_bp: 0,
        cooldown_ns: 0,
        ..AttentionConfig::default()
    };
    let mut runtime = Runtime::new(16, 256, 16).with_attention_config(config);
    let first = runtime.inject_world_event(0.6, 1);
    runtime.pump();
    // 0.7 仍低于 M29 反射阈值 0.8，因此验证的是高层注意抢占，而不是反射短路。
    let second = runtime.inject_world_event(0.7, 2);
    runtime.pump();

    assert_eq!(runtime.stats().attention_preempted, 1);
    let decision = runtime
        .audit()
        .iter()
        .filter(|audit| audit.kind == KIND_ATTENTION_DECISION)
        .last()
        .unwrap();
    assert_eq!(decision.payload.word(0), second.id as u64);
    assert_eq!(
        decision.payload.word(1) & 0xffff,
        AttentionDecisionKind::Preempt.code() as u64
    );
    assert_eq!(
        decision.payload.word(1) >> 16,
        AttentionReason::Threat.code() as u64
    );
    assert_eq!(decision.payload.word(3), first.id as u64);
}

#[test]
fn idle_ticks_sleep_after_no_progress() {
    let config = AttentionConfig {
        max_no_progress_cycles: 2,
        sleep_ns: 100,
        ..AttentionConfig::default()
    };
    let mut runtime = Runtime::new(16, 256, 16).with_attention_config(config);
    runtime.tick(0);
    assert_eq!(runtime.snapshot().attention_no_progress_cycles, 1);
    runtime.tick(1);

    assert_eq!(runtime.stats().attention_sleeps, 1);
    assert_eq!(runtime.snapshot().attention_no_progress_cycles, 0);
    assert!(runtime
        .audit()
        .iter()
        .any(|audit| audit.kind == KIND_ATTENTION_SLEEP));
}

#[test]
fn non_witness_event_traffic_still_advances_no_progress_guard() {
    let config = AttentionConfig {
        max_no_progress_cycles: 2,
        ..AttentionConfig::default()
    };
    let mut runtime = Runtime::new(16, 256, 16).with_attention_config(config);
    let publisher = runtime.publisher();
    for id in 0..4 {
        publisher
            .publish(Event::new(
                id,
                0,
                MODULE_WORLD,
                MODULE_WORLD,
                KIND_WORLD_ACTION,
                Payload::default(),
            ))
            .unwrap();
    }
    assert_eq!(runtime.tick(0).handled, 4);
    assert_eq!(runtime.snapshot().attention_no_progress_cycles, 1);
    runtime.tick(1);
    assert_eq!(runtime.stats().attention_sleeps, 1);
}

#[test]
fn progress_witness_resets_no_progress_counter() {
    let config = AttentionConfig {
        max_no_progress_cycles: 2,
        ..AttentionConfig::default()
    };
    let mut runtime = Runtime::new(16, 256, 16).with_attention_config(config);
    runtime.record_progress_witness(ProgressWitness::empty());
    runtime.record_progress_witness(ProgressWitness::NEW_EVIDENCE);
    runtime.record_progress_witness(ProgressWitness::empty());

    assert_eq!(runtime.snapshot().attention_no_progress_cycles, 1);
    assert_eq!(runtime.stats().attention_sleeps, 0);
}

#[test]
fn manual_goal_candidate_retains_goal_link_and_commitment_witness() {
    let mut runtime = Runtime::new(16, 256, 16);
    let decision = runtime.submit_attention_candidate(candidate(
        77,
        Some(7),
        Appraisal::new(0, 0, 10_000, 0, 10_000, 0),
    ));
    assert_eq!(decision.kind, AttentionDecisionKind::Admit);
    assert_eq!(runtime.attention().focus().next().unwrap().goal_id, Some(7));

    runtime.record_progress_witness(ProgressWitness::NEW_COMMITMENT);
    let witness = runtime
        .audit()
        .iter()
        .find(|audit| audit.kind == KIND_PROGRESS_WITNESS)
        .unwrap();
    assert_eq!(
        witness.payload.word(0),
        ProgressWitness::NEW_COMMITMENT.bits() as u64
    );
}

#[test]
fn attention_replay_is_deterministic() {
    let run = || {
        let config = AttentionConfig {
            focus_capacity: 2,
            queue_capacity: 4,
            max_no_progress_cycles: 2,
            ..AttentionConfig::default()
        };
        let mut runtime = Runtime::new(16, 512, 16).with_attention_config(config);
        runtime.inject_world_event(0.2, 1);
        runtime.pump();
        runtime.inject_world_event(0.7, 2);
        runtime.pump();
        runtime.advance_ns(2_000_000_000);
        runtime.tick(2_000_000_000);
        runtime.tick(2_000_000_001);
        (
            runtime.snapshot(),
            runtime.stats(),
            runtime
                .audit()
                .iter()
                .map(|event| (event.kind, event.payload.0, event.parents, event.parent_len))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(run(), run());
}
