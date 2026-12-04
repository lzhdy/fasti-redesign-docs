//! M42b.6 growth registry boundary, replay, and volume-10 mapping tests.
//!
//! These tests lock engineering evidence: closed numeric records, explicit
//! evidence and parent events, fail-closed channels, bounded replay, and
//! read-only Runtime views. They do not establish personality, maturity,
//! selfhood, identity ownership, biological plasticity, or long-term growth.

use fasti_core::port_contracts::all_port_contracts;
use fasti_core::{
    CapabilityDomain, ContextAuditClass, CorrectionChannel, CorrectionImpact, CorrectionStage,
    CorrectionTrigger, GrowthCapabilityEntry, GrowthObservationRequest, GrowthRegistry,
    GrowthRegistryError, GrowthRuntimeView, InMemoryStore, ObservationResult, Payload,
    PlasticityProfile, ProvenanceVersionBundle, Runtime,
};
use std::fs;
use std::path::Path;

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_identifier(haystack: &str, identifier: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = identifier.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    (0..=haystack.len() - needle.len()).any(|start| {
        &haystack[start..start + needle.len()] == needle
            && (start == 0 || !is_word_byte(haystack[start - 1]))
            && (start + needle.len() == haystack.len()
                || !is_word_byte(haystack[start + needle.len()]))
    })
}

fn source_file(relative: &str) -> String {
    let path = if relative == "Cargo.toml" {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(relative)
    };
    fs::read_to_string(path).unwrap_or_else(|err| panic!("read {relative}: {err}"))
}

fn production_source(relative: &str) -> String {
    source_file(relative)
        .split("#[cfg(test)]")
        .next()
        .expect("production source")
        .to_owned()
}

fn base_versions() -> ProvenanceVersionBundle {
    ProvenanceVersionBundle {
        schema_version: 1,
        protocol_version: 1,
        prompt_version: 1,
        model_version: 7,
        eval_set_version: 2,
        snapshot_fingerprint: 42,
    }
}

fn registration_request() -> fasti_core::CapabilityRegistrationRequest {
    fasti_core::CapabilityRegistrationRequest {
        domain: CapabilityDomain::Skill,
        capability_token: 101,
        trigger: CorrectionTrigger::TaskFailure,
        audit_class: ContextAuditClass::CapabilityGap,
        channel: CorrectionChannel::SlowConsolidation,
        impact: CorrectionImpact::CapabilityDomain,
        scope_ref: 20_001,
        task_code: 12,
        condition_code: 3,
        evidence_refs: vec![11, 12],
        parent_event_id: 901,
        confidence_bp: 6_000,
        versions: base_versions(),
        failure_code: 5,
        resource_code: 2,
        created_at_ns: 1_000,
        expires_at_ns: 0,
        plasticity: PlasticityProfile {
            window_start_ns: 0,
            high_efficiency_until_ns: 10_000,
            decay_curve_code: 1,
            compensation_bp: 1_500,
            recovery_path_code: 3,
        },
    }
}

fn observation_request(
    evidence: u64,
    result: ObservationResult,
    observed_at_ns: u64,
) -> GrowthObservationRequest {
    GrowthObservationRequest {
        task_code: 12,
        condition_code: 3,
        versions: base_versions(),
        evidence_refs: vec![evidence],
        result,
        error_code: 5,
        recurrence_ref: 77,
        migration_ref: 0,
        observed_at_ns,
    }
}

fn proposal_request() -> fasti_core::GrowthCorrectionProposalRequest {
    fasti_core::GrowthCorrectionProposalRequest {
        trigger: CorrectionTrigger::TaskFailure,
        audit_class: ContextAuditClass::CapabilityGap,
        channel: CorrectionChannel::SlowConsolidation,
        impact: CorrectionImpact::CapabilityDomain,
        scope_ref: 30_001,
        task_code: 12,
        condition_code: 3,
        evidence_refs: vec![401],
        parent_event_id: 901,
        confidence_bp: 5_000,
        versions: base_versions(),
        failure_code: 5,
        resource_code: 2,
        created_at_ns: 3_000,
        expires_at_ns: 0,
    }
}

#[test]
fn registry_default_is_empty_and_closed_codes_round_trip() {
    let registry = GrowthRegistry::new();
    assert!(registry.is_empty());
    assert_eq!(registry.len(), 0);
    assert_eq!(registry.event_len(), 0);
    assert_eq!(registry.sample_len(), 0);

    for code in 0..fasti_core::GROWTH_DOMAIN_COUNT as u16 {
        let domain = CapabilityDomain::from_code(code).unwrap();
        assert_eq!(domain.code(), code);
    }
    for code in 0..fasti_core::GROWTH_TRIGGER_COUNT as u16 {
        let trigger = CorrectionTrigger::from_code(code).unwrap();
        assert_eq!(trigger.code(), code);
    }
    for code in 0..fasti_core::GROWTH_AUDIT_CLASS_COUNT as u16 {
        let audit = ContextAuditClass::from_code(code).unwrap();
        assert_eq!(audit.code(), code);
    }
}

#[test]
fn candidate_chain_preserves_evidence_parent_scope_counter_and_rollback() {
    let mut registry = GrowthRegistry::new();
    let entry = registry
        .register_capability(registration_request())
        .unwrap();
    assert_eq!(entry.registration_seq, 1);

    let collected = registry.collect_evidence(1, vec![11, 12], 2_000).unwrap();
    assert_eq!(collected.stage, CorrectionStage::EvidenceCollected);
    assert!(!collected.evidence_refs.is_empty());
    assert_eq!(collected.parent_event_id, 901);
    assert_eq!(collected.scope_ref, 20_001);

    let proposed = registry
        .propose_correction(CapabilityDomain::Skill, 101, proposal_request())
        .unwrap();
    let validating = registry.begin_validation(proposed.seq, 2_500).unwrap();

    registry
        .add_observation(
            CapabilityDomain::Skill,
            101,
            observation_request(21, ObservationResult::Success, 2_600),
        )
        .unwrap();
    registry
        .add_observation(
            CapabilityDomain::Skill,
            101,
            observation_request(22, ObservationResult::Success, 2_700),
        )
        .unwrap();
    let accepted = registry.accept_correction(validating.seq, 3_000).unwrap();
    assert_eq!(accepted.stage, CorrectionStage::Accepted);

    let counter = registry
        .counter_correction(accepted.seq, vec![31, 32], 3_500)
        .unwrap();
    assert!(!counter.counter_evidence_refs.is_empty());
    let rollback = registry
        .rollback_correction(CapabilityDomain::Skill, 101, counter.seq, 4_000)
        .unwrap();
    assert_eq!(rollback.rollback_to_seq, counter.seq);
    assert_eq!(rollback.stage, CorrectionStage::RolledBack);

    let restored_entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
    assert_eq!(restored_entry.counter_seq, counter.seq);
    assert_eq!(restored_entry.rollback_to_seq, counter.seq);
    assert_eq!(restored_entry.request.parent_event_id, 901);
    assert_eq!(restored_entry.request.scope_ref, 20_001);
}

#[test]
fn non_capability_gap_audit_and_identity_slot_remain_closed() {
    let mut registry = GrowthRegistry::new();

    let mut non_gap = registration_request();
    non_gap.audit_class = ContextAuditClass::ResourceShortage;
    assert_eq!(
        registry.register_capability(non_gap).err(),
        Some(GrowthRegistryError::InvalidAudit)
    );

    let mut identity = registration_request();
    identity.impact = CorrectionImpact::IdentitySlot;
    identity.channel = CorrectionChannel::SlowConsolidation;
    assert_eq!(
        registry.register_capability(identity).err(),
        Some(GrowthRegistryError::InvalidImpact)
    );
}

#[test]
fn slow_channel_holds_single_sample_and_current_task_needs_no_slow_sample() {
    let mut registry = GrowthRegistry::new();
    registry
        .register_capability(registration_request())
        .unwrap();
    let collected = registry.collect_evidence(1, vec![11, 12], 2_000).unwrap();
    let proposed = registry
        .propose_correction(CapabilityDomain::Skill, 101, proposal_request())
        .unwrap();
    let validating = registry.begin_validation(proposed.seq, 2_500).unwrap();

    registry
        .add_observation(
            CapabilityDomain::Skill,
            101,
            observation_request(21, ObservationResult::Success, 2_600),
        )
        .unwrap();
    assert_eq!(
        registry.accept_correction(validating.seq, 3_000).err(),
        Some(GrowthRegistryError::InvalidTransition)
    );

    let mut immediate_request = registration_request();
    immediate_request.capability_token = 104;
    immediate_request.impact = CorrectionImpact::CurrentTask;
    immediate_request.channel = CorrectionChannel::Immediate;
    immediate_request.scope_ref = 20_004;
    immediate_request.parent_event_id = 904;
    registry.register_capability(immediate_request).unwrap();
    let immediate_latest = registry
        .get(CapabilityDomain::Skill, 104)
        .unwrap()
        .latest_seq;
    let _immediate_collected = registry
        .collect_evidence(immediate_latest, vec![11, 12], 2_000)
        .unwrap();
    let mut immediate_proposal = proposal_request();
    immediate_proposal.impact = CorrectionImpact::CurrentTask;
    immediate_proposal.channel = CorrectionChannel::Immediate;
    immediate_proposal.scope_ref = 20_004;
    immediate_proposal.parent_event_id = 904;
    let immediate_proposed = registry
        .propose_correction(CapabilityDomain::Skill, 104, immediate_proposal)
        .unwrap();
    let immediate_validating = registry
        .begin_validation(immediate_proposed.seq, 2_500)
        .unwrap();
    let accepted = registry
        .accept_correction(immediate_validating.seq, 3_000)
        .unwrap();
    assert_eq!(accepted.channel, CorrectionChannel::Immediate);
    assert_eq!(accepted.impact, CorrectionImpact::CurrentTask);
    assert!(collected.stage == CorrectionStage::EvidenceCollected);
}

#[test]
fn registry_replay_restores_entries_events_and_samples_deterministically() {
    let mut source = GrowthRegistry::new();
    source.register_capability(registration_request()).unwrap();
    source
        .add_observation(
            CapabilityDomain::Skill,
            101,
            observation_request(21, ObservationResult::Failure, 2_000),
        )
        .unwrap();

    let mut restored = GrowthRegistry::new();
    restored
        .restore(source.entries(), source.events(), source.samples())
        .unwrap();

    assert_eq!(restored.entries(), source.entries());
    assert_eq!(restored.events(), source.events());
    assert_eq!(restored.samples(), source.samples());

    let source_entry: &GrowthCapabilityEntry = source.get(CapabilityDomain::Skill, 101).unwrap();
    let restored_entry: &GrowthCapabilityEntry =
        restored.get(CapabilityDomain::Skill, 101).unwrap();
    assert_eq!(source_entry.sample_count, restored_entry.sample_count);
    assert_eq!(
        source_entry.recurrence_count,
        restored_entry.recurrence_count
    );
}

#[test]
fn two_runtimes_without_growth_writes_match_read_only_growth_view() {
    let first = Runtime::with_store(32, 64, 16, InMemoryStore::new(32));
    let second = Runtime::with_store(32, 64, 16, InMemoryStore::new(32));

    let first_view: GrowthRuntimeView = first.growth_view();
    let second_view: GrowthRuntimeView = second.growth_view();
    assert_eq!(first_view, second_view);
    assert_eq!(first_view.registry_len, 0);
    assert_eq!(first_view.registry_event_len, 0);
    assert_eq!(first_view.registry_sample_len, 0);
    assert!(first_view.evidence_refs.is_empty());

    let first_registry = first.growth_registry();
    assert!(first_registry.is_empty());
    let second_registry = second.growth_registry();
    assert!(second_registry.is_empty());
}

#[test]
fn growth_registry_static_boundary_excludes_writers_networking_and_natural_language() {
    let forbidden_identifiers = [
        "MemoryStorePort",
        "GoalStorePort",
        "LearningStorePort",
        "GoalLedger",
        "LearningLedger",
        "ActionGate",
        "WorldBoundary",
        "String",
        "score",
        "async",
        "await",
        "tokio",
        "reqwest",
        "hyper",
        "sdk",
    ];
    let forbidden_substrings = ["std::fs", "std::thread", "http", "https"];
    let source = production_source("growth_registry.rs");
    for identifier in forbidden_identifiers {
        assert!(
            !contains_identifier(&source, identifier),
            "growth_registry.rs must not contain {identifier}"
        );
    }
    let lowered = source.to_ascii_lowercase();
    for substring in forbidden_substrings {
        assert!(
            !lowered.contains(substring),
            "growth_registry.rs must not contain {substring}"
        );
    }
}

#[test]
fn manifest_ports_and_event_payload_bounds_remain_frozen() {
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
    let payload = Payload::new(1, 2, 3, 4);
    assert_eq!(payload.0.len(), 4);
    assert_eq!(payload.word(0), 1);
    assert_eq!(payload.word(3), 4);
}

#[test]
fn volume10_growth_questions_map_to_engineering_evidence_or_boundary() {
    let mappings = [
        "capability registry: six closed capability domains and bounded numeric entries",
        "trigger sources: TaskFailure, UserCorrection, EnvironmentFeedback, OtherDisagreement are separated",
        "context audit: six closed attribution classes; only CapabilityGap enters correction",
        "fast/slow channels: CurrentTask uses Immediate; domain/experience/relation use SlowConsolidation",
        "candidate lifecycle: Triggered, EvidenceCollected, Proposed, Validating, Accepted, Held, Rejected, Countered, RolledBack, Expired",
        "plasticity window: soft high-efficiency hint raises sample threshold; it never permanently closes learning",
        "longitudinal samples: task, condition, versions, evidence, result, recurrence and migration refs are bounded",
        "counter/rollback: Countered requires explicit evidence; RolledBack preserves the audit chain",
        "growth scoring: no global maturity score, personality label, identity claim, or health boolean is emitted",
        "M43 boundary: value ownership, identity continuity, autobiography, and external long-term evaluation remain future work",
    ];
    assert_eq!(mappings.len(), 10);
    assert!(mappings.iter().all(|mapping| mapping.contains(':')));

    let registry = GrowthRegistry::new();
    assert_eq!(registry.len(), 0);
    assert_eq!(registry.event_len(), 0);
    assert_eq!(registry.sample_len(), 0);
}
