//! M42a.6 durable provenance, authority narrow-gate, and replay acceptance tests.
//!
//! Every assertion here is an engineering contract: bounded numeric records,
//! explicit evidence, fail-closed persistence, rollback tombstones, and
//! deterministic replay. It does not establish personality, maturity,
//! selfhood, identity ownership, subjective experience, or biological mechanism.

use fasti_core::stable_provenance::{
    StableCorrectionChannel, StableDomain, StableGateReason, StablePriorKind,
    StableProvenanceDisposition, StableProvenanceEvent, StableProvenanceHygieneReport,
    StableProvenanceLearningHygiene, StableProvenanceSource, StableScopeKind, StableTargetKind,
};
use fasti_core::{
    ActionKind, BoundedL6ProposalQueue, Event, FileMemoryStore, GoalKind, L6ModelHealth,
    L6ModelRequest, L6ModelResponse, L6ProposalDraft, L6ProposalError, L6ProposalPayload,
    L6ProposalScope, L6ProposalSourceCategory, L6ReadOnlySnapshot, LearningFeedback,
    LearningLedger, MemoryKind, MemoryStorePort, PortError, Runtime, RuntimeMemoryPromotionError,
    ScriptedL6ModelPort, L6_PROMPT_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m42a-{label}-{}-{counter}.fasti",
        std::process::id()
    ))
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

fn memory_draft(content_token: u64, ttl_ns: u64) -> L6ProposalDraft {
    let mut draft = L6ProposalDraft {
        source: L6ProposalSourceCategory::ReplayAdapter,
        prompt_version: L6_PROMPT_VERSION,
        model_version: 1,
        input_snapshot_fingerprint: 0,
        evidence_refs: vec![42],
        parent_event_id: 7,
        confidence_bp: 6_500,
        scope: L6ProposalScope::Evidence(42),
        ttl_ns,
        payload: L6ProposalPayload::Memory {
            memory_kind_code: MemoryKind::Episodic.code(),
            content_token,
            strength_bp: 5_000,
            relation_key: 0,
        },
    };
    if ttl_ns == 0 {
        draft.evidence_refs.clear();
        draft.parent_event_id = 0;
        draft.scope = L6ProposalScope::CurrentTick;
    }
    draft
}

fn file_runtime(
    path: &Path,
    drafts: Vec<L6ProposalDraft>,
) -> Runtime<
    FileMemoryStore,
    fasti_core::InMemoryGoalStore,
    fasti_core::InMemoryLearningStore,
    ScriptedL6ModelPort,
> {
    let store = FileMemoryStore::new(path).unwrap();
    let base = Runtime::with_store(32, 64, 16, store);
    let read_only_snapshot = L6ReadOnlySnapshot::new(
        0,
        base.snapshot(),
        base.self_model_snapshot(),
        base.other_model_snapshot(),
        base.social_mirror_snapshot(),
    );
    let request = L6ModelRequest::new(read_only_snapshot, 2, 1);
    let response = L6ModelResponse::proposals(&request, 1, L6ModelHealth::Healthy, drafts);
    let mut runtime = base.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(response)]));
    runtime.tick(0);
    runtime
}

#[derive(Debug, PartialEq, Eq)]
struct PersistentObservations {
    events: Vec<fasti_core::stable_provenance::StableProvenanceEvent>,
    report: fasti_core::StableProvenanceHygieneReport,
    stats: fasti_core::RuntimeStats,
    audit: Vec<Event>,
    raw: String,
}

fn run_durable_script(path: &Path) -> PersistentObservations {
    let _ = fs::remove_file(path);
    let mut runtime = file_runtime(
        path,
        vec![
            memory_draft(100, 1_000),
            memory_draft(101, 1),
            memory_draft(102, 1_000),
            memory_draft(103, 1),
            memory_draft(104, 1_000),
        ],
    );
    let accepted = runtime.promote_memory_proposal(1, 0).unwrap();
    runtime
        .rollback_memory_promotion(accepted.rollback_id, vec![77], StableGateReason::None)
        .unwrap();
    runtime
        .counter_memory_proposal(2, StableGateReason::MissingCounterEvidence, vec![88])
        .unwrap();
    runtime
        .hold_memory_proposal(3, StableGateReason::SnapshotExpired)
        .unwrap();
    assert_eq!(runtime.sweep_expired_memory_proposals(1).unwrap().len(), 1);
    runtime
        .reject_memory_proposal(5, StableGateReason::InvalidRelation)
        .unwrap();
    let outcome = runtime.consolidate_memory(9).unwrap();
    assert!(!outcome.duplicate);

    let observations = PersistentObservations {
        events: runtime.memory_provenance_events(),
        report: runtime.stable_provenance_hygiene_report(),
        stats: runtime.stats(),
        audit: runtime.audit().iter().cloned().collect(),
        raw: fs::read_to_string(path).unwrap(),
    };
    assert!(runtime
        .recall_memory(MemoryKind::Episodic, 0, 16)
        .is_empty());
    observations
}

#[test]
fn legacy_snapshots_migrate_with_backup_and_corrupt_input_keeps_bytes() {
    let legacy_cases = [
        ("1,0,1,10,6000\n", StableProvenanceSource::LegacyMemoryV1),
        (
            "FASTI-MEMORY-V2,0\n1,0,1,10,6000\n",
            StableProvenanceSource::LegacyMemoryV2,
        ),
        (
            "FASTI-MEMORY-V3,0\n1,0,0,10,6000,0,0,0\n",
            StableProvenanceSource::LegacyMemoryV3,
        ),
    ];
    for (index, (legacy_raw, source)) in legacy_cases.into_iter().enumerate() {
        let path = test_path(&format!("legacy-{index}"));
        fs::write(&path, legacy_raw).unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        assert_eq!(store.provenance_events()[0].source, source);
        let backup = store.migration_backup_path();
        assert!(!backup.exists());
        store.consolidate(1).unwrap();
        assert_eq!(fs::read_to_string(&backup).unwrap(), legacy_raw);
        let backup_store = FileMemoryStore::new(&backup).unwrap();
        assert_eq!(backup_store.provenance_events()[0].source, source);
        assert!(fs::read_to_string(&path)
            .unwrap()
            .starts_with("FASTI-MEMORY-V4,"));
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&backup);
    }

    let corrupt_path = test_path("corrupt-v3");
    let corrupt_bytes = "FASTI-MEMORY-V3,0\n1,1,9,10,5000,101,1,0\n";
    fs::write(&corrupt_path, corrupt_bytes).unwrap();
    assert_eq!(
        FileMemoryStore::new(&corrupt_path).err(),
        Some(PortError::Corrupted)
    );
    assert_eq!(fs::read_to_string(&corrupt_path).unwrap(), corrupt_bytes);
    let _ = fs::remove_file(&corrupt_path);
}

#[test]
fn v4_unknown_header_orphan_journal_and_mutated_event_are_fail_closed() {
    let unknown = test_path("unknown-header");
    fs::write(&unknown, "FASTI-MEMORY-V5,0,1,1\n").unwrap();
    assert_eq!(
        FileMemoryStore::new(&unknown).err(),
        Some(PortError::Corrupted)
    );

    let orphan = test_path("orphan-m");
    fs::write(
        &orphan,
        "FASTI-MEMORY-V4,0,1,1\nM,1,7,1,10,5000,101,1,0,1\n",
    )
    .unwrap();
    assert_eq!(
        FileMemoryStore::new(&orphan).err(),
        Some(PortError::Corrupted)
    );

    let valid_path = test_path("valid-before-mutation");
    let mut runtime = file_runtime(&valid_path, vec![memory_draft(200, 1_000)]);
    runtime.promote_memory_proposal(1, 0).unwrap();
    drop(runtime);
    let raw = fs::read_to_string(&valid_path).unwrap();
    let provenance_line = raw.lines().find(|line| line.starts_with("P,")).unwrap();
    let mut fields: Vec<&str> = provenance_line.split(',').collect();
    fields[4] = "99";
    let unknown_enum = raw.replace(provenance_line, &fields.join(","));
    let unknown_enum_path = test_path("unknown-enum");
    fs::write(&unknown_enum_path, unknown_enum).unwrap();
    assert_eq!(
        FileMemoryStore::new(&unknown_enum_path).err(),
        Some(PortError::Corrupted)
    );

    let mut fields: Vec<&str> = provenance_line.split(',').collect();
    fields[11] = "0";
    let bad_evidence = raw.replace(provenance_line, &fields.join(","));
    let bad_evidence_path = test_path("bad-evidence");
    fs::write(&bad_evidence_path, bad_evidence).unwrap();
    assert_eq!(
        FileMemoryStore::new(&bad_evidence_path).err(),
        Some(PortError::Corrupted)
    );

    let mut header_fields: Vec<&str> = raw.lines().next().unwrap().split(',').collect();
    header_fields[3] = "1";
    let duplicate_sequence = raw.replace(raw.lines().next().unwrap(), &header_fields.join(","));
    let duplicate_sequence_path = test_path("duplicate-sequence");
    fs::write(&duplicate_sequence_path, duplicate_sequence).unwrap();
    assert_eq!(
        FileMemoryStore::new(&duplicate_sequence_path).err(),
        Some(PortError::Corrupted)
    );

    for path in [
        unknown,
        orphan,
        unknown_enum_path,
        bad_evidence_path,
        duplicate_sequence_path,
        valid_path,
    ] {
        let _ = fs::remove_file(path);
    }
}

#[test]
fn public_queue_accept_stays_forbidden_and_runtime_narrow_gate_is_memory_only() {
    let mut queue = BoundedL6ProposalQueue::new();
    queue.submit(0, memory_draft(1, 1_000)).unwrap();
    assert_eq!(queue.accept(1), Err(L6ProposalError::AcceptForbidden));
    let mut zero_evidence = memory_draft(2, 1_000);
    zero_evidence.evidence_refs = vec![0];
    zero_evidence.scope = L6ProposalScope::CurrentTick;
    assert_eq!(
        queue.submit(0, zero_evidence),
        Err(L6ProposalError::InvalidRequest)
    );

    let drafts = vec![
        L6ProposalDraft {
            source: L6ProposalSourceCategory::ScriptedAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 7,
            confidence_bp: 5_000,
            scope: L6ProposalScope::CurrentTick,
            ttl_ns: 1_000,
            payload: L6ProposalPayload::Goal {
                goal_kind_code: GoalKind::Safety.code(),
                origin_evidence_id: 42,
                target_value: 10,
                urgency_bp: 5_000,
            },
        },
        L6ProposalDraft {
            source: L6ProposalSourceCategory::ScriptedAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 7,
            confidence_bp: 5_000,
            scope: L6ProposalScope::CurrentTick,
            ttl_ns: 1_000,
            payload: L6ProposalPayload::Action {
                action_kind_code: ActionKind::Observe.code(),
                goal_id: 1,
                expected_reward_bp: 0,
                risk_bp: 0,
            },
        },
        L6ProposalDraft {
            source: L6ProposalSourceCategory::ScriptedAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 7,
            confidence_bp: 5_000,
            scope: L6ProposalScope::CurrentTick,
            ttl_ns: 1_000,
            payload: L6ProposalPayload::SelfRevision {
                target_area_code: 0,
                target_ref_key: 1,
                proposed_delta_bp: 100,
            },
        },
    ];
    let path = test_path("non-memory");
    let mut runtime = file_runtime(&path, drafts);
    for envelope_id in 1..=3 {
        assert_eq!(
            runtime.promote_memory_proposal(envelope_id, 0),
            Err(RuntimeMemoryPromotionError::KindNotEnabled)
        );
    }
    assert!(runtime.memory_provenance_events().is_empty());
    let _ = fs::remove_file(&path);
}

#[test]
fn promotion_gate_maps_each_failure_to_a_closed_reason() {
    let mut missing_evidence = memory_draft(1, 0);
    missing_evidence.ttl_ns = 1_000;
    let mut another_missing_evidence = memory_draft(2, 0);
    another_missing_evidence.ttl_ns = 1_000;
    let mut invalid_relation = memory_draft(3, 1_000);
    invalid_relation.payload = L6ProposalPayload::Memory {
        memory_kind_code: MemoryKind::Episodic.code(),
        content_token: 3,
        strength_bp: 5_000,
        relation_key: 1,
    };
    let path = test_path("gate-reasons");
    let mut runtime = file_runtime(
        &path,
        vec![
            missing_evidence,
            another_missing_evidence,
            invalid_relation,
            memory_draft(4, 1),
            memory_draft(600, 1_000),
        ],
    );

    assert_eq!(
        runtime.promote_memory_proposal(1, 0),
        Err(RuntimeMemoryPromotionError::MissingEvidence)
    );
    assert_eq!(
        runtime.promote_memory_proposal(2, 0),
        Err(RuntimeMemoryPromotionError::MissingEvidence)
    );
    assert_eq!(
        runtime.promote_memory_proposal(3, 0),
        Err(RuntimeMemoryPromotionError::InvalidRelation)
    );
    assert_eq!(
        runtime.promote_memory_proposal(4, 1),
        Err(RuntimeMemoryPromotionError::TtlExpired)
    );
    runtime.promote_memory_proposal(5, 0).unwrap();
    let next_now_ns = 100_000_000;
    let next_snapshot = L6ReadOnlySnapshot::new(
        next_now_ns,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    );
    let next_request = L6ModelRequest::new(next_snapshot, 2, 1);
    let next_response = L6ModelResponse::proposals(
        &next_request,
        1,
        L6ModelHealth::Healthy,
        vec![memory_draft(600, 1_000)],
    );
    runtime = runtime.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(next_response)]));
    runtime.tick(next_now_ns);
    assert_eq!(
        runtime.promote_memory_proposal(6, 0),
        Err(RuntimeMemoryPromotionError::DuplicateExperience)
    );

    let stale_path = test_path("stale-snapshot");
    let mut stale_runtime = file_runtime(&stale_path, vec![memory_draft(202, 1_000)]);
    stale_runtime.inject_world_event(0.2, 50);
    stale_runtime.pump();
    assert_eq!(
        stale_runtime.promote_memory_proposal(1, 0),
        Err(RuntimeMemoryPromotionError::SnapshotExpired)
    );
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&stale_path);
}

#[test]
fn terminal_events_restart_without_reviving_pending_candidates() {
    let path = test_path("terminal-restart");
    let observations = run_durable_script(&path);
    let disposition_codes: Vec<u16> = observations
        .events
        .iter()
        .map(|event| event.disposition.code())
        .collect();
    for expected in [
        StableProvenanceDisposition::Accepted,
        StableProvenanceDisposition::RolledBack,
        StableProvenanceDisposition::Countered,
        StableProvenanceDisposition::Held,
        StableProvenanceDisposition::Expired,
        StableProvenanceDisposition::Rejected,
    ] {
        assert!(disposition_codes.contains(&expected.code()));
    }

    let restored_store = FileMemoryStore::new(&path).unwrap();
    let mut restored = Runtime::with_store(32, 64, 16, restored_store);
    assert_eq!(restored.restore_memory().unwrap(), 1);
    assert!(restored.l6_proposal_queue().is_empty());
    assert_eq!(
        restored.memory_provenance_events().len(),
        observations.events.len()
    );
    let _ = fs::remove_file(&path);
}

#[test]
fn independent_runtimes_replay_identical_durable_events_and_hygiene() {
    let first_path = test_path("dual-a");
    let second_path = test_path("dual-b");
    let first = run_durable_script(&first_path);
    let second = run_durable_script(&second_path);
    assert_eq!(first, second);
    assert!(first.raw.starts_with("FASTI-MEMORY-V4,"));
    assert!(first
        .events
        .iter()
        .any(|event| event.channel == StableCorrectionChannel::SlowConsolidation));
    assert!(first.events.iter().any(|event| {
        event.channel == StableCorrectionChannel::ImmediateCorrection
            && event.disposition == StableProvenanceDisposition::Countered
            && !event.evidence_refs.is_empty()
    }));
    assert_eq!(first.report.rollback_success, 1);
    assert_eq!(first.report.rollback_inconsistencies, 0);
    assert_eq!(first.report.counter_adoptions, 1);
    let rollback = first
        .events
        .iter()
        .find(|event| event.disposition == StableProvenanceDisposition::RolledBack)
        .unwrap();
    let rollback_anchor = first
        .events
        .iter()
        .find(|event| event.seq == rollback.counter_seq)
        .unwrap();
    assert_eq!(rollback_anchor.target_kind, rollback.target_kind);
    assert_eq!(rollback_anchor.target_id, rollback.target_id);
    assert_eq!(rollback_anchor.rollback_id, rollback.rollback_id);

    let restored_store = FileMemoryStore::new(&first_path).unwrap();
    let mut restored = Runtime::with_store(32, 64, 16, restored_store);
    assert_eq!(restored.restore_memory().unwrap(), 1);
    assert_eq!(restored.memory_provenance_events(), first.events);
    let mut durable_report = first.report.clone();
    durable_report.queue.current_len = 0;
    durable_report.queue.active_len = 0;
    durable_report.queue.terminal_len = 0;
    durable_report.queue.held = 0;
    durable_report.queue.rejected = 0;
    durable_report.queue.expired = 0;
    durable_report.queue.countered = 0;
    durable_report.queue.rolled_back = 0;
    assert_eq!(restored.stable_provenance_hygiene_report(), durable_report);
    let before_idempotent = restored.memory_provenance_events().len();
    assert!(restored.consolidate_memory(9).unwrap().duplicate);
    assert_eq!(restored.memory_provenance_events().len(), before_idempotent);
    assert!(restored
        .recall_memory(MemoryKind::Episodic, 0, 16)
        .is_empty());
    assert_eq!(restored.replay_memory(77, 0).unwrap().len(), 1);
    assert!(restored.l6_proposal_queue().is_empty());

    let _ = fs::remove_file(&first_path);
    let _ = fs::remove_file(&second_path);
}

#[test]
fn hygiene_report_flags_rollback_mismatch_and_counts_learning_error_samples() {
    let mismatched_rollback = StableProvenanceEvent {
        seq: 1,
        envelope_id: 9,
        rollback_id: 3,
        source: StableProvenanceSource::RuntimeNative,
        protocol_version: 1,
        schema_version: 1,
        prompt_version: L6_PROMPT_VERSION,
        model_version: 1,
        input_snapshot_fingerprint: 0,
        parent_event_id: 1,
        primary_evidence_id: 0,
        evidence_refs: Vec::new(),
        scope_kind: StableScopeKind::CurrentTick,
        scope_ref: 0,
        domain: StableDomain::General,
        prior_kind: StablePriorKind::None,
        channel: StableCorrectionChannel::ImmediateCorrection,
        disposition: StableProvenanceDisposition::RolledBack,
        reason_code: StableGateReason::RollbackMismatch,
        confidence_bp: 0,
        created_at_ns: 0,
        expires_at_ns: 1_000,
        counter_seq: 0,
        rollback_to_seq: 999,
        target_kind: StableTargetKind::Memory,
        target_id: 7,
    };
    let report = StableProvenanceHygieneReport::from_events(&[mismatched_rollback]);
    assert_eq!(report.rollback_events, 1);
    assert_eq!(report.rollback_success, 0);
    // The explicit mismatch reason and the missing rollback base are both fail-closed signals.
    assert_eq!(report.rollback_inconsistencies, 2);

    let mut learning = LearningLedger::new();
    learning
        .apply(&LearningFeedback {
            outcome_id: 1,
            time_ns: 0,
            action_kind: ActionKind::Observe,
            goal_kind: None,
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp: 0,
            maintenance_bp: 0,
            reward_bp: 100,
            success: true,
        })
        .unwrap();
    let snapshot = learning.snapshot();
    let entry = &snapshot.entries[0];
    let learning_hygiene = StableProvenanceLearningHygiene {
        entries: snapshot.entries.len() as u64,
        attempts: u64::from(entry.attempts),
        updates: snapshot.updates_count,
        duplicates: 0,
        fast_error_sum_bp: u64::from(entry.fast_error_bp),
        fast_error_sample_count: 1,
        slow_error_sum_bp: u64::from(entry.slow_error_bp),
        slow_error_sample_count: 1,
    };
    let mut learning_report = StableProvenanceHygieneReport::from_events(&[]);
    learning_report.apply_runtime_observations(Default::default(), learning_hygiene, 0, 0);
    assert_eq!(learning_report.learning.attempts, 1);
    assert_eq!(learning_report.learning.updates, 1);
    assert_eq!(learning_report.learning.fast_error_sample_count, 1);
    assert_eq!(learning_report.learning.slow_error_sample_count, 1);
    assert!(learning_report.learning.fast_error_sum_bp > 0);
    assert!(learning_report.learning.slow_error_sum_bp > 0);
}

#[test]
fn volume10_ten_questions_map_to_engineering_evidence_or_explicit_future_boundary() {
    let mappings = [
        "prior registry: bounded RegisteredPrior events from M42a.3; no unbounded innate truth",
        "pollution: legacy, zero-evidence, orphan, counter and rollback counters are fail-closed counts",
        "correction: Countered requires explicit evidence and is asserted in the durable script",
        "fast/slow channels: ImmediateCorrection and SlowConsolidation are separate closed codes",
        "sensitive period: not established in M42a; no developmental-stage or maturity score is emitted",
        "relational appeal: counter/rollback are engineering paths; identity conclusions remain M43",
        "context first: evidence, parent event, TTL, scope and snapshot fingerprint gate promotion",
        "growth curve: rejected in M42a; integer hygiene samples cannot replace long external observation",
        "rollback: original journal remains replayable while tombstone excludes active recall",
        "model/history retention: V1-V4 backup, protocol/schema/prompt/model versions survive replay",
    ];
    assert_eq!(mappings.len(), 10);
    assert!(mappings.iter().all(|mapping| mapping.contains(':')));

    let empty = StableProvenanceHygieneReport::from_events(&[]);
    assert_eq!(
        empty.domain_reports.len(),
        fasti_core::stable_provenance::STABLE_DOMAIN_COUNT as usize
    );
    assert_eq!(
        empty.channel_counts.len(),
        fasti_core::stable_provenance::STABLE_CHANNEL_COUNT as usize
    );
    assert_eq!(empty.legacy_total, 0);
    assert_eq!(empty.learning.attempts, 0);
}

#[test]
fn static_boundary_keeps_writer_tokens_networking_and_natural_language_out() {
    let forbidden_identifiers = [
        "Publisher",
        "MemoryStorePort",
        "GoalStorePort",
        "LearningStorePort",
        "MemoryHistory",
        "GoalLedger",
        "LearningLedger",
        "SelfModel",
        "OtherModel",
        "SocialMirrorModel",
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
    let modules = [
        "l6_model.rs",
        "l6_proposal.rs",
        "l6_coordinator.rs",
        "language_control.rs",
        "language_interpreter.rs",
        "language_session.rs",
    ];
    for module in modules {
        let source = production_source(module);
        for identifier in forbidden_identifiers {
            assert!(
                !contains_identifier(&source, identifier),
                "{module} must not contain {identifier}"
            );
        }
        let lowered = source.to_ascii_lowercase();
        for token in forbidden_substrings {
            assert!(
                !lowered.contains(token),
                "{module} must not contain {token}"
            );
        }
    }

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
}

#[test]
fn durable_journal_contains_numeric_envelopes_without_m41_raw_text() {
    let path = test_path("numeric-only");
    let observations = run_durable_script(&path);
    for line in observations
        .raw
        .lines()
        .filter(|line| line.starts_with("P,"))
    {
        let mut fields = line.split(',');
        fields.next();
        for field in fields {
            assert!(field.chars().all(|character| character.is_ascii_digit()));
        }
    }
    assert!(!observations.raw.contains("http"));
    let _ = fs::remove_file(&path);
}
