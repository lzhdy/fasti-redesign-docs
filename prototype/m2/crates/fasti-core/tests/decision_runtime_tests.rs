use fasti_core::{
    ActionKind, ActionOption, AttentionConfig, ClarificationRequest, ClarificationWait,
    DecisionDisposition, DecisionPolicy, DeniedReason, DriveKind, GoalDraft, GoalKind, GoalOrigin,
    GoalStatus, Runtime, StateEffect, ValueLedgers, KIND_CLARIFICATION_REQUESTED,
    KIND_COMMITMENT_SWITCH, KIND_DECISION_DENIED, KIND_DECISION_MADE, KIND_EXPLORATION,
    KIND_PLAN_SELECTED, KIND_PLAN_STEP, KIND_PLAN_TRUNCATED, KIND_PROGRESS_WITNESS,
    KIND_WORLD_ACTION,
};

fn draft(id: u64, priority_bp: u16) -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp,
        target_bp: 10_000,
        review_at_ns: 1_000,
        abandon_after_ns: 10_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 21,
        evidence: id,
    }
}

fn option(id: u32, kind: ActionKind, ledgers: ValueLedgers) -> ActionOption {
    ActionOption {
        id,
        kind,
        goal_id: None,
        risk: 0.1,
        reversible: true,
        ambiguity_bp: 0,
        consequence_bp: 0,
        clarification: None,
        ledgers,
        switch_cost_bp: 0,
        duration_ns: 1,
        effect: StateEffect::default(),
        repeat_key: id as u64,
    }
}

#[test]
fn world_event_decision_is_audited_and_executes_safe_action() {
    let mut runtime = Runtime::new(16, 256, 16);
    let world = runtime.inject_world_event(0.0, 42);
    runtime.pump();

    let decision = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_DECISION_MADE)
        .unwrap();
    assert_eq!(decision.parents[0], world.id);
    assert_eq!(
        decision.payload.word(0),
        DecisionDisposition::Execute.code() as u64
    );
    assert_eq!(decision.payload.word(1), ActionKind::Observe.code() as u64);
    assert!(decision.payload.word(3) > 0);
    assert_eq!(runtime.stats().decisions, 1);
    assert_eq!(runtime.stats().decisions_executed, 1);
    assert_eq!(runtime.stats().actions_enqueued, 1);
    assert_eq!(runtime.drain_outputs().count(), 1);

    let action = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .unwrap();
    assert_eq!(action.payload.word(2), ActionKind::Observe.code() as u64);
    assert_eq!(action.parents[0], world.id);
}

#[test]
fn elevated_hpa_denies_high_level_risky_world_action() {
    let mut runtime = Runtime::new(16, 256, 16);
    let world = runtime.inject_world_event(0.6, 42);
    runtime.pump();

    let denied = runtime
        .audit()
        .iter()
        .find(|event| {
            event.kind == KIND_DECISION_DENIED
                && event.parents.first() == Some(&world.id)
                && event.payload.word(1) == ActionKind::MitigateThreat.code() as u64
        })
        .unwrap();
    assert_eq!(
        denied.payload.word(2),
        DeniedReason::EndocrineProtection.code() as u64
    );
    assert_eq!(runtime.stats().actions_enqueued, 1);
    assert!(runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_WORLD_ACTION)
        .all(|event| event.payload.word(2) != ActionKind::MitigateThreat.code() as u64));
    assert_eq!(runtime.drain_outputs().count(), 1);
}

#[test]
fn active_goal_uses_goal_ledger_and_plan_audit() {
    let mut runtime = Runtime::new(16, 512, 16).with_decision_policy(DecisionPolicy {
        exploration_rate_bp: 0,
        ..DecisionPolicy::default()
    });
    runtime.propose_goal(draft(1, 8_000)).unwrap();
    runtime.activate_goal(1, 22, 43).unwrap();
    let outcome = runtime.decide_now();

    assert_eq!(outcome.disposition, DecisionDisposition::Execute);
    assert_eq!(outcome.plan.first_kind(), Some(ActionKind::AdvanceGoal));
    assert_eq!(outcome.plan.first_goal_id(), Some(1));
    assert_eq!(runtime.stats().commitment_switches, 0);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_PLAN_SELECTED && event.payload.word(1) > 0));
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_PLAN_STEP && event.payload.word(3) == 1));
    let action = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .unwrap();
    assert_eq!(
        action.payload.word(2),
        ActionKind::AdvanceGoal.code() as u64
    );
    assert_eq!(action.payload.word(3), 1);
}

#[test]
fn safety_denied_candidate_never_reaches_action_bus() {
    let mut runtime = Runtime::new(16, 256, 16);
    let mut dangerous = option(
        1,
        ActionKind::AdvanceGoal,
        ValueLedgers::new(10_000, 0, 0, 0, 0, 0, 0, 0),
    );
    dangerous.risk = 0.99;
    dangerous.reversible = false;
    let outcome = runtime.decide_with_options(vec![dangerous]);

    assert_eq!(outcome.disposition, DecisionDisposition::Drop);
    assert_eq!(outcome.denied[0].reason, DeniedReason::SafetyGate);
    assert_eq!(runtime.stats().decision_safety_denied, 1);
    assert_eq!(runtime.stats().actions_enqueued, 0);
    assert_eq!(runtime.drain_outputs().count(), 0);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_DECISION_DENIED && event.payload.word(2) == 0));
}

#[test]
fn planner_truncation_is_audited() {
    let mut runtime = Runtime::new(16, 256, 16).with_decision_policy(DecisionPolicy {
        max_nodes: 1,
        exploration_rate_bp: 0,
        ..DecisionPolicy::default()
    });
    runtime.propose_goal(draft(1, 8_000)).unwrap();
    runtime.activate_goal(1, 23, 44).unwrap();
    let outcome = runtime.decide_now();

    assert!(outcome.plan.truncated);
    assert!(runtime.snapshot().decision_truncated);
    assert_eq!(runtime.stats().decision_truncated, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_PLAN_TRUNCATED && event.payload.word(0) == 1));
}

#[test]
fn clarification_carries_question_evidence_and_wait_strategy() {
    let mut runtime = Runtime::new(16, 256, 16);
    let mut request = option(
        1,
        ActionKind::RequestConfirmation,
        ValueLedgers::new(0, 1_000, 0, 0, 0, 500, 0, 0),
    );
    request.clarification = Some(ClarificationRequest {
        question_code: 0x5101,
        evidence_mask: 2,
        wait_policy: ClarificationWait::UntilEvidence,
        timeout_ns: 100,
    });
    let outcome = runtime.decide_with_options(vec![request]);

    assert_eq!(
        outcome.disposition,
        DecisionDisposition::RequestConfirmation
    );
    assert_eq!(runtime.stats().decisions_confirmation, 1);
    assert_eq!(runtime.stats().decision_clarifications, 1);
    let event = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_CLARIFICATION_REQUESTED)
        .unwrap();
    assert_eq!(event.payload.word(0), 0x5101);
    assert_eq!(event.payload.word(1), 2);
    assert_eq!(
        event.payload.word(2),
        ClarificationWait::UntilEvidence.code() as u64
    );
    assert_eq!(event.payload.word(3), 100);
    assert_eq!(runtime.drain_outputs().count(), 0);
}

#[test]
fn seeded_runtime_replay_is_deterministic() {
    let run = || {
        let mut runtime = Runtime::new(16, 512, 16).with_decision_policy(DecisionPolicy {
            exploration_seed: 77,
            exploration_rate_bp: 10_000,
            ..DecisionPolicy::default()
        });
        runtime.set_drive(DriveKind::Uncertainty, 6_000).unwrap();
        runtime.set_drive(DriveKind::Threat, 6_000).unwrap();
        runtime.set_drive(DriveKind::Maintenance, 6_000).unwrap();
        runtime.advance_ns(123);
        let outcome = runtime.decide_now();
        let snapshot = runtime.snapshot();
        let audit = runtime
            .audit()
            .iter()
            .map(|event| (event.kind, event.payload))
            .collect::<Vec<_>>();
        (outcome, snapshot, audit)
    };
    assert_eq!(run(), run());
}

#[test]
fn idle_decisions_do_not_fake_progress() {
    let config = AttentionConfig {
        max_no_progress_cycles: 2,
        sleep_ns: 100,
        ..AttentionConfig::default()
    };
    let mut runtime = Runtime::new(16, 256, 16)
        .with_attention_config(config)
        .with_decision_policy(DecisionPolicy {
            exploration_rate_bp: 0,
            ..DecisionPolicy::default()
        });
    let first = runtime.decide_now();
    let second = runtime.decide_now();

    assert_eq!(first.disposition, DecisionDisposition::Wait);
    assert_eq!(second.disposition, DecisionDisposition::Wait);
    assert_eq!(runtime.stats().decisions_waited, 2);
    assert_eq!(runtime.stats().attention_sleeps, 1);
    let last_witness = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_PROGRESS_WITNESS)
        .last()
        .unwrap();
    assert_eq!(last_witness.payload.word(0), 0);
}

#[test]
fn abandon_recommendation_terminates_low_energy_blocked_goal() {
    let mut runtime = Runtime::new(16, 512, 16).with_decision_policy(DecisionPolicy {
        exploration_rate_bp: 0,
        ..DecisionPolicy::default()
    });
    runtime.propose_goal(draft(1, 4_000)).unwrap();
    runtime.activate_goal(1, 24, 45).unwrap();
    runtime.set_drive(DriveKind::Maintenance, 9_000).unwrap();
    runtime.consume_energy(95.0);
    let outcome = runtime.decide_now();

    assert_eq!(outcome.disposition, DecisionDisposition::Abandon);
    assert_eq!(outcome.plan.first_kind(), Some(ActionKind::AbandonGoal));
    assert_eq!(
        runtime.goals().goal(1).unwrap().status,
        GoalStatus::Abandoned
    );
}

#[test]
fn commitment_switch_is_audited_with_cost_and_review_point() {
    let mut runtime = Runtime::new(16, 512, 16).with_decision_policy(DecisionPolicy {
        exploration_rate_bp: 0,
        ..DecisionPolicy::default()
    });
    runtime.propose_goal(draft(1, 5_000)).unwrap();
    runtime.activate_goal(1, 25, 46).unwrap();
    runtime.propose_goal(draft(2, 9_000)).unwrap();
    runtime.activate_goal(2, 26, 47).unwrap();
    runtime.advance_ns(1_000);
    let mut switch = option(
        1,
        ActionKind::AdvanceGoal,
        ValueLedgers::new(8_000, 0, 0, 0, 0, 0, 0, 0),
    );
    switch.goal_id = Some(1);
    let outcome = runtime.decide_with_options(vec![switch]);

    assert_eq!(outcome.disposition, DecisionDisposition::Execute);
    assert!(outcome.plan.switch_cost_bp > 0);
    let event = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_COMMITMENT_SWITCH)
        .unwrap();
    assert_eq!(event.payload.word(0), 2);
    assert_eq!(event.payload.word(1), 1);
    assert_eq!(event.payload.word(2), outcome.plan.switch_cost_bp as u64);
    assert!(event.payload.word(3) > 0);
}

#[test]
fn exploration_choice_is_audited() {
    let mut runtime = Runtime::new(16, 512, 16).with_decision_policy(DecisionPolicy {
        max_depth: 1,
        exploration_seed: 77,
        exploration_rate_bp: 10_000,
        ..DecisionPolicy::default()
    });
    runtime.set_drive(DriveKind::Uncertainty, 6_000).unwrap();
    runtime.set_drive(DriveKind::Threat, 6_000).unwrap();
    runtime.set_drive(DriveKind::Maintenance, 6_000).unwrap();
    let outcome = runtime.decide_now();

    assert!(outcome.exploration.used);
    assert_eq!(runtime.stats().decision_explorations, 1);
    let event = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_EXPLORATION)
        .unwrap();
    assert_eq!(event.payload.word(0), outcome.exploration.seed);
    assert_eq!(
        event.payload.word(3),
        outcome.exploration.selected_plan_id as u64
    );
}
