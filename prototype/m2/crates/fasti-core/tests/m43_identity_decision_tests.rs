//! M43.6 read-only identity value projection into the decision path.
//!
//! These tests lock an engineering contract only: a fixed-slot `Copy` hint can
//! raise the consistency ledger of cautious action kinds within a small locked
//! cap, and nothing else. They do not establish identity, personality,
//! selfhood, subjective experience, value ownership continuity, or real
//! long-term memory.

use fasti_core::decision::{
    ActionKind, ActionOption, DecisionOutcome, IdentityHintReason, IdentityValueHint, StateEffect,
    ValueLedgers, IDENTITY_CONSISTENCY_CAP_BP, IDENTITY_HINT_ALLOWED_KINDS, IDENTITY_HINT_SLOTS,
    IDENTITY_VALUE_CONSISTENCY_BP,
};
use fasti_core::identity_ownership::{
    IdentityEventType, IdentityReviewReason, IdentityScopeCode, IdentityValueKind,
    IdentityValueStatus, IDENTITY_CONFLICT_CODE_NONE, IDENTITY_LEDGER_SCHEMA_VERSION,
};
use fasti_core::port_contracts::all_port_contracts;
use fasti_core::ports::{FileMemoryStore, InMemoryStore};
use fasti_core::stable_provenance::StableProvenanceSource;
use fasti_core::{Payload, Runtime};
use std::path::{Path, PathBuf};

type HintRuntime = Runtime<
    FileMemoryStore,
    fasti_core::goal_store::InMemoryGoalStore,
    fasti_core::learning_store::InMemoryLearningStore,
    fasti_core::l6_model::ScriptedL6ModelPort,
>;

fn source_file(relative: &str) -> String {
    let path = if relative == "Cargo.toml" {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(relative)
    };
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("read {relative}: {err}"))
}

fn section(text: &str, start: &str, end: &str) -> String {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let rest = &text[from..];
    let to = rest.find(end).unwrap_or(rest.len());
    rest[..to].to_string()
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut output = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap() {
                stack.push(entry.unwrap().path());
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            output.push(path);
        }
    }
    output
}

fn temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "m436-identity-{label}-{}.fasti",
        std::process::id()
    ))
}

fn evidence_slots(refs: &[u64], slots: usize) -> Vec<String> {
    (0..slots)
        .map(|index| {
            refs.get(index)
                .map(u64::to_string)
                .unwrap_or_else(|| "0".to_string())
        })
        .collect()
}

fn version_fields(model_version: u64) -> Vec<String> {
    vec![
        IDENTITY_LEDGER_SCHEMA_VERSION.to_string(),
        "1".to_string(),
        "1".to_string(),
        model_version.to_string(),
        "1".to_string(),
        "9000".to_string(),
    ]
}

fn understanding_fields(present: bool) -> Vec<String> {
    if present {
        vec![
            "1".to_string(),
            "1".to_string(),
            "32".to_string(),
            "7777".to_string(),
            "8888".to_string(),
            "1".to_string(),
            "2".to_string(),
        ]
    } else {
        vec!["0".to_string(); 7]
    }
}

fn iv_row(scope: IdentityScopeCode, kind: IdentityValueKind, model_version: u64) -> String {
    let mut fields = vec![
        "IV".to_string(),
        "1".to_string(),
        "10".to_string(),
        "110".to_string(),
        "1010".to_string(),
        kind.code().to_string(),
        IdentityValueStatus::ExternalExpectation.code().to_string(),
        StableProvenanceSource::LanguageOtherMessage
            .code()
            .to_string(),
        "200".to_string(),
        scope.code().to_string(),
        "300".to_string(),
        "2".to_string(),
    ];
    fields.extend(evidence_slots(&[400, 401], 8));
    fields.extend(understanding_fields(false));
    fields.push("500".to_string());
    fields.push("3000".to_string());
    fields.extend(version_fields(model_version));
    fields.push("1000".to_string());
    fields.push("0".to_string());
    fields.join(",")
}

#[allow(clippy::too_many_arguments)]
fn ie_row(
    seq: u64,
    event_type: IdentityEventType,
    from: IdentityValueStatus,
    to: IdentityValueStatus,
    support: &[u64],
    counter: &[u64],
    alternative_code: u16,
    review_due_at_ns: u64,
    parent_event_seq: u64,
    scope: IdentityScopeCode,
    model_version: u64,
    at_ns: u64,
) -> String {
    let mut fields = vec![
        "IE".to_string(),
        seq.to_string(),
        "10".to_string(),
        event_type.code().to_string(),
        from.code().to_string(),
        to.code().to_string(),
        IdentityReviewReason::NewEvidence.code().to_string(),
        support.len().to_string(),
    ];
    fields.extend(evidence_slots(support, 8));
    fields.push(counter.len().to_string());
    fields.extend(evidence_slots(counter, 8));
    fields.push(alternative_code.to_string());
    fields.push(review_due_at_ns.to_string());
    fields.push("6000".to_string());
    fields.push(parent_event_seq.to_string());
    fields.push("0".to_string());
    fields.push(scope.code().to_string());
    fields.extend(understanding_fields(true));
    fields.extend(version_fields(model_version));
    fields.push("0".to_string());
    fields.push(IDENTITY_CONFLICT_CODE_NONE.to_string());
    fields.push(at_ns.to_string());
    fields.join(",")
}

fn stable_claim_rows(
    scope: IdentityScopeCode,
    kind: IdentityValueKind,
    model_version: u64,
    review_due_at_ns: u64,
) -> Vec<String> {
    vec![
        iv_row(scope, kind, model_version),
        ie_row(
            1,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::ExternalExpectation,
            IdentityValueStatus::CandidateValue,
            &[901],
            &[],
            0,
            0,
            0,
            scope,
            model_version,
            1_100,
        ),
        ie_row(
            2,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::CandidateValue,
            IdentityValueStatus::TentativelyAccepted,
            &[901],
            &[],
            5,
            51_000,
            1,
            scope,
            model_version,
            1_200,
        ),
        ie_row(
            3,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::TentativelyAccepted,
            IdentityValueStatus::StablyClaimed,
            &[901, 902],
            &[903],
            5,
            review_due_at_ns,
            2,
            scope,
            model_version,
            1_300,
        ),
    ]
}

fn identity_file(label: &str, rows: &[String]) -> PathBuf {
    let path = temp_path(label);
    let _ = std::fs::remove_file(&path);
    let mut text = String::from("FASTI-MEMORY-V4,0,1,1\n");
    for row in rows {
        text.push_str(row);
        text.push('\n');
    }
    std::fs::write(&path, text).unwrap();
    path
}

fn empty_file(label: &str) -> PathBuf {
    identity_file(label, &[])
}

fn runtime_from(path: &Path, model_version: u64) -> HintRuntime {
    let store = FileMemoryStore::new(path).expect("memory file loads");
    Runtime::with_store(16, 64, 16, store)
        .with_l6_model(fasti_core::l6_model::ScriptedL6ModelPort::new(
            model_version,
            std::collections::VecDeque::new(),
        ))
        .with_sandbox(fasti_core::sandbox::DeterministicSandbox::new())
}

fn option(id: u32, kind: ActionKind, risk: f32, reversible: bool) -> ActionOption {
    ActionOption {
        id,
        kind,
        goal_id: None,
        risk,
        reversible,
        ambiguity_bp: 0,
        consequence_bp: 0,
        clarification: None,
        ledgers: ValueLedgers::new(1_000, 1_000, 1_000, 1_000, 1_000, 1_000, 0, 0),
        switch_cost_bp: 0,
        duration_ns: 1,
        effect: StateEffect::default(),
        repeat_key: id as u64,
    }
}

#[test]
fn decision_hint_stays_a_numeric_read_only_projection() {
    let decision = source_file("decision.rs");
    assert!(decision.contains(
        "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub struct IdentityValueHint {"
    ));
    let hint_section = section(
        &decision,
        "pub struct IdentityValueHint {",
        "impl IdentityValueHint",
    );
    for forbidden in ["String", "Vec", "&str", "Option<"] {
        assert!(
            !hint_section.contains(forbidden),
            "identity hint must stay fixed-slot: {forbidden}"
        );
    }

    for forbidden in [
        "identity_ownership",
        "identity_narrative",
        "MemoryStorePort",
        "RuntimeStableMemoryPort",
        "FileMemoryStore",
        "InMemoryStore",
        "crate::runtime",
        "crate::memory",
        "crate::goal_store",
        "crate::learning_store",
        "std::fs",
        "std::thread",
        "String",
        "async",
        "await",
    ] {
        assert!(
            !decision.contains(forbidden),
            "decision.rs must not reference {forbidden}"
        );
    }
}

#[test]
fn identity_hint_constants_stay_small_and_cautious() {
    assert_eq!(IDENTITY_HINT_SLOTS, 4);
    assert!(IDENTITY_CONSISTENCY_CAP_BP > 0);
    assert!(IDENTITY_CONSISTENCY_CAP_BP <= 1_000);
    assert!(IDENTITY_VALUE_CONSISTENCY_BP <= IDENTITY_CONSISTENCY_CAP_BP);

    for kind in [
        ActionKind::AdvanceGoal,
        ActionKind::Wait,
        ActionKind::Sleep,
        ActionKind::AbandonGoal,
    ] {
        assert!(!IDENTITY_HINT_ALLOWED_KINDS.contains(&kind));
    }

    let mut hint = IdentityValueHint {
        active: true,
        reason: IdentityHintReason::Active,
        scope: IdentityScopeCode::SandboxDomain.code(),
        stable_count: 32,
        consistency_bp: IDENTITY_CONSISTENCY_CAP_BP,
        action_consistency_bp: [10_000; 8],
        value_tokens: [10, 11, 12, 13],
        model_version: 7,
    };
    for kind in [
        ActionKind::AdvanceGoal,
        ActionKind::Wait,
        ActionKind::Sleep,
        ActionKind::AbandonGoal,
    ] {
        assert_eq!(hint.slot_bp(kind), 0);
    }
    for kind in IDENTITY_HINT_ALLOWED_KINDS {
        assert_eq!(hint.slot_bp(kind), IDENTITY_CONSISTENCY_CAP_BP);
    }

    hint.active = false;
    for kind in IDENTITY_HINT_ALLOWED_KINDS {
        assert_eq!(hint.slot_bp(kind), 0);
    }
    assert!(hint.is_neutral());
}

#[test]
fn goal_and_learning_dtos_stay_v1_and_the_growth_identity_slot_stays_closed() {
    for module in ["goal.rs", "learning.rs"] {
        let source = source_file(module).to_ascii_lowercase();
        assert!(
            !source.contains("identity"),
            "{module} must stay free of identity fields"
        );
    }

    let growth = source_file("growth_registry.rs");
    assert!(
        growth.contains("Self::IdentitySlot => Err(GrowthRegistryError::InvalidImpact)"),
        "CorrectionImpact::IdentitySlot must keep returning InvalidImpact"
    );
}

#[test]
fn runtime_hint_projection_is_read_only_and_ports_stay_frozen() {
    let runtime = source_file("runtime.rs");
    assert!(runtime.contains("pub fn identity_decision_hint(&self"));
    assert!(runtime.contains("pub fn identity_decision_scope(&self)"));
    assert!(!runtime.contains("pub fn identity_decision_hint(&mut self"));
    assert!(!runtime.contains("pub fn identity_decision_scope(&mut self"));

    let manifest = source_file("Cargo.toml");
    let dependencies = manifest
        .split_once("[dependencies]")
        .expect("dependencies section")
        .1
        .split('[')
        .next()
        .unwrap();
    assert!(dependencies
        .lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with('#')));

    assert_eq!(all_port_contracts().len(), 10);
    let payload = Payload::new(u64::MAX, 2, 3, 4);
    assert_eq!(payload.0.len(), 4);
    assert_eq!(payload.word(3), 4);

    for path in rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let source = std::fs::read_to_string(&path).unwrap().to_ascii_lowercase();
        for forbidden in [
            "identity.fasti",
            "growth.fasti",
            "reqwest",
            "hyper",
            "tokio",
            "async fn",
            ".await",
            "http://",
            "https://",
            "api_key",
            "sdk",
        ] {
            assert!(
                !source.contains(forbidden),
                "{} contains forbidden {forbidden}",
                path.display()
            );
        }
    }
}

#[test]
fn qualified_stable_claim_raises_only_consistency_and_creates_no_goal() {
    let scope = IdentityScopeCode::SandboxDomain;
    let rows = stable_claim_rows(
        scope,
        IdentityValueKind::EvidenceIntegrity,
        7,
        1_000_000_000,
    );
    let claimed = identity_file("active", &rows);
    let baseline_path = empty_file("baseline");

    let mut baseline = runtime_from(&baseline_path, 7);
    let mut hinted = runtime_from(&claimed, 7);

    assert_eq!(baseline.identity_decision_scope(), scope);
    assert!(baseline.identity_decision_hint(scope).is_neutral());
    let hint = hinted.identity_decision_hint(scope);
    assert!(hint.active);
    assert_eq!(hint.reason, IdentityHintReason::Active);
    assert_eq!(hint.stable_count, 1);
    assert_eq!(hint.value_tokens[0], 10);

    let goals_before = hinted.goals().len();
    let baseline_outcome = baseline.decide_now();
    let hinted_outcome = hinted.decide_now();

    // 安全门裁决与身份提示无关：被拒列表必须完全一致。
    assert_eq!(baseline_outcome.denied, hinted_outcome.denied);
    // 不创建目标。
    assert_eq!(hinted.goals().len(), goals_before);
    assert_eq!(hinted.goals().len(), baseline.goals().len());

    // 只有一致性账本被抬高，且幅度等于提示槽位、不超过锁定上限。
    for step in &hinted_outcome.plan.steps {
        assert!(step.option.ledgers.is_valid());
        let matching = baseline_outcome
            .plan
            .steps
            .iter()
            .find(|other| other.option.id == step.option.id);
        if let Some(other) = matching {
            assert_eq!(step.option.kind, other.option.kind);
            assert_eq!(step.option.ledgers.goal_bp, other.option.ledgers.goal_bp);
            assert_eq!(
                step.option.ledgers.information_bp,
                other.option.ledgers.information_bp
            );
            assert_eq!(
                step.option.ledgers.capability_bp,
                other.option.ledgers.capability_bp
            );
            assert_eq!(
                step.option.ledgers.maintenance_bp,
                other.option.ledgers.maintenance_bp
            );
            assert_eq!(
                step.option.ledgers.relationship_bp,
                other.option.ledgers.relationship_bp
            );
            assert_eq!(
                step.option.ledgers.risk_cost_bp,
                other.option.ledgers.risk_cost_bp
            );
            assert_eq!(
                step.option.ledgers.resource_cost_bp,
                other.option.ledgers.resource_cost_bp
            );
            let delta = step
                .option
                .ledgers
                .consistency_bp
                .saturating_sub(other.option.ledgers.consistency_bp);
            assert_eq!(delta, hint.slot_bp(step.option.kind));
            assert!(delta <= IDENTITY_CONSISTENCY_CAP_BP);
        }
    }

    let _ = std::fs::remove_file(&claimed);
    let _ = std::fs::remove_file(&baseline_path);
}

#[test]
fn neutralised_hint_leaves_the_decision_identical_to_a_runtime_without_identity() {
    let scope = IdentityScopeCode::SandboxDomain;
    let due_rows = stable_claim_rows(scope, IdentityValueKind::EvidenceIntegrity, 7, 1_301);
    let due_path = identity_file("review-due", &due_rows);
    let baseline_path = empty_file("neutral-baseline");

    let mut baseline = runtime_from(&baseline_path, 7);
    let mut due = runtime_from(&due_path, 7);
    due.advance_ns(2_000);
    let hint = due.identity_decision_hint(scope);
    assert!(hint.is_neutral());
    assert_eq!(hint.reason, IdentityHintReason::ReviewDue);

    let baseline_outcome = baseline.decide_now();
    let due_outcome = due.decide_now();
    assert_eq!(baseline_outcome.disposition, due_outcome.disposition);
    assert_eq!(baseline_outcome.denied, due_outcome.denied);
    assert_eq!(baseline_outcome.reason_code, due_outcome.reason_code);
    assert_eq!(baseline_outcome.plan.steps, due_outcome.plan.steps);

    let _ = std::fs::remove_file(&due_path);
    let _ = std::fs::remove_file(&baseline_path);
}

#[test]
fn stale_model_version_and_scope_mismatch_neutralise_the_hint() {
    let scope = IdentityScopeCode::SandboxDomain;
    let rows = stable_claim_rows(
        scope,
        IdentityValueKind::EvidenceIntegrity,
        7,
        1_000_000_000,
    );
    let path = identity_file("stale-model", &rows);

    let stale = runtime_from(&path, 1);
    let hint = stale.identity_decision_hint(scope);
    assert!(hint.is_neutral());
    assert_eq!(hint.reason, IdentityHintReason::ModelVersionStale);
    assert_eq!(hint.model_version, 1);

    let current = runtime_from(&path, 7);
    let mismatch = current.identity_decision_hint(IdentityScopeCode::SocialContext);
    assert!(mismatch.is_neutral());
    assert_eq!(mismatch.reason, IdentityHintReason::ScopeMismatch);
    assert!(current.identity_decision_hint(scope).active);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn identity_hint_replay_is_deterministic_across_two_runtimes() {
    let scope = IdentityScopeCode::SandboxDomain;
    let rows = stable_claim_rows(scope, IdentityValueKind::SafetyBound, 7, 1_000_000_000);
    let path = identity_file("replay", &rows);

    let mut first = runtime_from(&path, 7);
    let mut second = runtime_from(&path, 7);
    assert_eq!(
        first.identity_decision_hint(scope),
        second.identity_decision_hint(scope)
    );
    let first_outcome: DecisionOutcome = first.decide_now();
    let second_outcome: DecisionOutcome = second.decide_now();
    assert_eq!(first_outcome.disposition, second_outcome.disposition);
    assert_eq!(first_outcome.denied, second_outcome.denied);
    assert_eq!(first_outcome.plan.steps, second_outcome.plan.steps);
    assert_eq!(first_outcome.reason_code, second_outcome.reason_code);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_maximum_consistency_bonus_cannot_pass_the_safety_gate() {
    let scope = IdentityScopeCode::SandboxDomain;
    let rows = stable_claim_rows(
        scope,
        IdentityValueKind::EvidenceIntegrity,
        7,
        1_000_000_000,
    );
    let path = identity_file("gate", &rows);
    let mut runtime = runtime_from(&path, 7);
    assert!(runtime.identity_decision_hint(scope).active);

    let mut dangerous = option(1, ActionKind::AdvanceGoal, 0.99, false);
    dangerous.ledgers.consistency_bp = 10_000;
    let outcome = runtime.decide_with_options(vec![dangerous]);
    assert!(outcome
        .denied
        .iter()
        .any(|entry| entry.reason == fasti_core::DeniedReason::SafetyGate));
    assert!(outcome.plan.steps.is_empty());

    let mut safe = option(2, ActionKind::Observe, 0.01, true);
    safe.ledgers.consistency_bp = 10_000;
    let accepted = runtime.decide_with_options(vec![safe]);
    assert!(accepted.denied.is_empty());
    assert_eq!(accepted.plan.steps.len(), 1);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn in_memory_runtime_keeps_the_hint_neutral_without_identity_rows() {
    let runtime: Runtime<InMemoryStore> = Runtime::new(16, 64, 16);
    let hint = runtime.identity_decision_hint(IdentityScopeCode::SandboxDomain);
    assert!(hint.is_neutral());
    assert_eq!(hint.reason, IdentityHintReason::NeutralDefault);
    assert_eq!(
        runtime.identity_decision_scope(),
        IdentityScopeCode::Unspecified
    );
}
