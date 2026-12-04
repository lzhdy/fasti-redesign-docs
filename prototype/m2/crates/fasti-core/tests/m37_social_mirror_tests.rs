//! M37 集成测试：社会镜映候选、Runtime 受控入口、只读查询与重启空重建。
//!
//! 这里只验证确定性来源引用、候选修订视图和审计因果；不生成读心、人格、声誉或身份结论。

use fasti_core::{
    FileMemoryStore, MaintenanceOutcome, MemoryKind, MemoryRecord, MemoryStorePort, MirrorBiasFlag,
    MirrorConflict, MirrorDisposition, MirrorFaultReason, MirrorReasonCode, MirrorSourceGrade,
    MirrorTargetArea, PortError, Runtime, WorldInputRequest, KIND_AUDIT_FAULT,
    KIND_SELF_MIRROR_QUERIED, KIND_SELF_MIRROR_UPDATED, MIRROR_MAX_PROPOSITIONS,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m37-social-{label}-{}-{counter}.txt",
        std::process::id()
    ))
}

fn cleanup(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let mut journal_name = path.as_os_str().to_os_string();
    journal_name.push(".tasks");
    let _ = std::fs::remove_file(PathBuf::from(journal_name));
}

fn seed_other_behavior(runtime: &mut Runtime, observer_id: u16, count: u16) -> u32 {
    let mut last_event_id = 0;
    for index in 0..count {
        let event = runtime
            .inject_world_envelope(WorldInputRequest::other(
                observer_id,
                0.0,
                u64::from(600 + index),
                77 + u32::from(index),
            ))
            .unwrap();
        runtime.pump();
        last_event_id = event.id;
    }
    last_event_id
}

#[test]
fn valid_other_evidence_records_held_mirror_candidate_and_audit() {
    let mut runtime = Runtime::new(32, 256, 32);
    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    let accepted = runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(event.id),
        event.id,
    );
    assert!(accepted);

    let snapshot = runtime.social_mirror_snapshot();
    assert_eq!(snapshot.revision_version, 1);
    assert_eq!(snapshot.propositions.len(), 1);
    assert_eq!(snapshot.held_count, 1);
    let proposition = &snapshot.propositions[0];
    assert_eq!(proposition.disposition_code, MirrorDisposition::Held.code());
    assert_eq!(
        proposition.source.source_grade_code,
        MirrorSourceGrade::DirectObserved.code()
    );
    assert_eq!(proposition.evidence_id, u64::from(event.id));
    assert_eq!(proposition.parent_event_id, event.id);
    assert_eq!(
        proposition.source.source_evidence_ids,
        vec![u64::from(event.id)]
    );

    let update = runtime
        .audit()
        .iter()
        .find(|audit_event| audit_event.kind == KIND_SELF_MIRROR_UPDATED)
        .expect("social mirror update audit event");
    assert_eq!(update.parents[0], event.id);
    assert_eq!(
        update.payload.word(2) & 0xffff,
        u64::from(MirrorTargetArea::CapabilityReference.code())
    );
    assert_eq!((update.payload.word(2) >> 16) & 0xffff, 1);
    assert_eq!((update.payload.word(2) >> 32) & 0xffff, 0);
    assert_eq!(
        (update.payload.word(2) >> 48) & 0xffff,
        u64::from(MirrorReasonCode::LowWeight.code())
    );
    assert_eq!(update.payload.word(3), u64::from(event.id));
    assert_eq!(runtime.stats().social_mirror_faults, 0);
}

#[test]
fn missing_other_identity_is_rejected_and_audited_as_fault() {
    let mut runtime = Runtime::new(32, 256, 32);

    let accepted = runtime.record_social_mirror(
        99,
        MirrorTargetArea::GeneralReference.code(),
        21,
        700,
        250,
        9,
        8,
    );
    assert!(!accepted);
    assert!(runtime.social_mirror_snapshot().propositions.is_empty());
    assert_eq!(runtime.stats().social_mirror_faults, 1);
    let fault = runtime
        .audit()
        .iter()
        .find(|audit_event| audit_event.kind == KIND_AUDIT_FAULT)
        .expect("social mirror fault audit event");
    assert_eq!(
        fault.payload.word(3),
        u64::from(MirrorFaultReason::MissingRelationship.code())
    );
    assert_eq!(
        runtime.social_mirror_snapshot().fault_reason_counts
            [MirrorFaultReason::MissingRelationship.code() as usize],
        1
    );
}

#[test]
fn countered_other_source_records_rejected_candidate_without_write_fault() {
    let mut runtime = Runtime::new(32, 256, 32);
    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    assert!(runtime.record_other_counter(23, 608, event.id));

    let accepted = runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(event.id),
        event.id,
    );

    assert!(accepted);
    let snapshot = runtime.social_mirror_snapshot();
    assert_eq!(snapshot.rejected_count, 1);
    assert_eq!(
        snapshot.propositions[0].disposition_code,
        MirrorDisposition::Rejected.code()
    );
    assert_eq!(
        snapshot.propositions[0].source.source_grade_code,
        MirrorSourceGrade::Unverified.code()
    );
    assert_eq!(runtime.stats().social_mirror_faults, 0);
}

#[test]
fn accepted_mirror_candidate_is_reachable_and_audited_with_version_chain() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 7);
    assert!(runtime.record_other_counter(23, 608, evidence_id));

    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let snapshot = runtime.social_mirror_snapshot();
    assert_eq!(
        snapshot.propositions[0].disposition_code,
        MirrorDisposition::Accepted.code()
    );
    assert_eq!(snapshot.propositions[0].version, 1);
    assert_eq!(snapshot.propositions[0].prior_version, 0);
    assert_eq!(snapshot.propositions[0].bias_flag_mask, 0);
    assert_eq!(snapshot.active_count, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_SELF_MIRROR_UPDATED));
}

#[test]
fn full_capacity_rejects_new_key_but_allows_existing_key_revision() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 7);
    assert!(runtime.record_other_counter(23, 608, evidence_id));

    for target in 1..=MIRROR_MAX_PROPOSITIONS as u64 {
        assert!(runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            target,
            700 + target,
            250,
            u64::from(evidence_id),
            evidence_id,
        ));
    }
    assert!(!runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        99,
        800,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let audit_events: Vec<_> = runtime.audit().iter().collect();
    let fault = audit_events
        .iter()
        .rev()
        .find(|event| event.kind == KIND_AUDIT_FAULT)
        .unwrap();
    assert_eq!(
        fault.payload.word(3),
        u64::from(MirrorFaultReason::CapacityRejected.code())
    );

    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        1,
        801,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let snapshot = runtime.social_mirror_snapshot();
    assert_eq!(snapshot.propositions.len(), MIRROR_MAX_PROPOSITIONS);
    assert_eq!(snapshot.propositions[0].content_token, 801);
    assert_eq!(snapshot.propositions[0].version, 17);
    assert_eq!(snapshot.recent_revisions.len(), 18);
    assert!(snapshot.recent_revisions.len() <= 32);
}

#[test]
fn unverified_evidence_ref_is_rejected_and_audited_as_fault() {
    let mut runtime = Runtime::new(32, 256, 32);
    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    let accepted = runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(event.id).saturating_add(100),
        event.id,
    );

    assert!(!accepted);
    assert!(runtime.social_mirror_snapshot().propositions.is_empty());
    assert_eq!(runtime.stats().social_mirror_faults, 1);
}

#[test]
fn social_mirror_query_is_audited_without_changing_fact_ledgers() {
    let mut runtime = Runtime::new(32, 256, 32);
    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(event.id),
        event.id,
    ));

    let goals_before = runtime.goals().snapshot();
    let learning_before = runtime.learning().snapshot();
    let memory_before = runtime.recall_memory(MemoryKind::Relational, 0, 32);
    let self_before = runtime.self_model_snapshot();
    let other_before = runtime.other_model_snapshot();

    let queried = runtime.query_social_mirror(77);
    assert_eq!(queried.propositions.len(), 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|audit_event| audit_event.kind == KIND_SELF_MIRROR_QUERIED));
    assert_eq!(runtime.goals().snapshot(), goals_before);
    assert_eq!(runtime.learning().snapshot(), learning_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Relational, 0, 32),
        memory_before
    );
    assert_eq!(runtime.self_model_snapshot(), self_before);
    assert_eq!(runtime.other_model_snapshot(), other_before);
}

#[test]
fn restart_rebuilds_empty_revision_layer_from_fact_continuity() {
    let path = temp_path("restart");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        let event = runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
            .unwrap();
        runtime.pump();
        assert!(runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::from(event.id),
            event.id,
        ));
        assert_eq!(runtime.social_mirror_snapshot().revision_version, 1);
    }

    {
        let mut reopened = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        assert_eq!(reopened.restore_memory().unwrap(), 2);
        let snapshot = reopened.social_mirror_snapshot();
        assert_eq!(snapshot.revision_version, 0);
        assert!(snapshot.propositions.is_empty());
        assert!(snapshot.recent_revisions.is_empty());
        assert!(snapshot.continuity_version > 0);
        assert!(reopened.other_model_snapshot().identities.len() == 1);
        assert!(!reopened.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::MAX,
            1,
        ));
        assert_eq!(reopened.stats().social_mirror_faults, 1);
    }

    cleanup(&path);
}

#[test]
fn conflict_keeps_both_sources_and_rollback_only_changes_revision_layer() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 1);
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let first_id = runtime.social_mirror_snapshot().propositions[0].proposition_id;
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        701,
        -250,
        u64::from(evidence_id),
        evidence_id,
    ));

    let conflicted = runtime.social_mirror_snapshot();
    assert_eq!(conflicted.conflict_count, 1);
    assert_eq!(
        conflicted.propositions[0].disposition_code,
        MirrorDisposition::Held.code()
    );
    assert_eq!(conflicted.propositions[0].direction_bp, -250);
    let countered_prior = conflicted
        .recent_revisions
        .iter()
        .rev()
        .find(|proposition| proposition.proposition_id == first_id)
        .expect("countered prior source");
    assert_eq!(
        countered_prior.disposition_code,
        MirrorDisposition::Countered.code()
    );
    assert_eq!(countered_prior.direction_bp, 250);
    assert_eq!(
        countered_prior.source.relation_key,
        conflicted.propositions[0].source.relation_key
    );

    let goals_before = runtime.goals().snapshot();
    let learning_before = runtime.learning().snapshot();
    let memory_before = runtime.recall_memory(MemoryKind::Relational, 0, 32);
    let self_before = runtime.self_model_snapshot();
    let other_before = runtime.other_model_snapshot();
    runtime.query_social_mirror(21);
    let audit_events: Vec<_> = runtime.audit().iter().collect();
    let rollback_event = audit_events
        .iter()
        .rev()
        .find(|event| event.kind == KIND_SELF_MIRROR_QUERIED)
        .expect("rollback parent audit event");

    assert!(runtime.rollback_social_mirror(
        first_id,
        u64::from(rollback_event.id),
        rollback_event.id,
    ));
    let rolled_back = runtime.social_mirror_snapshot();
    assert_eq!(rolled_back.propositions.len(), 1);
    assert_eq!(rolled_back.propositions[0].direction_bp, 250);
    assert_eq!(
        rolled_back.propositions[0].reason_code,
        MirrorReasonCode::Rollback.code()
    );
    assert_eq!(
        rolled_back.propositions[0].conflict_code,
        MirrorConflict::Resolved.code()
    );
    assert_eq!(runtime.goals().snapshot(), goals_before);
    assert_eq!(runtime.learning().snapshot(), learning_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Relational, 0, 32),
        memory_before
    );
    assert_eq!(runtime.self_model_snapshot(), self_before);
    assert_eq!(runtime.other_model_snapshot(), other_before);
}

#[test]
fn invalid_rollback_requests_are_rejected_and_audited() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 1);

    assert!(!runtime.rollback_social_mirror(999, u64::from(evidence_id), evidence_id));
    assert!(!runtime.rollback_social_mirror(0, u64::from(evidence_id), evidence_id));
    assert_eq!(runtime.stats().social_mirror_faults, 2);
    let fault_codes: Vec<u64> = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_AUDIT_FAULT)
        .map(|event| event.payload.word(3))
        .collect();
    assert_eq!(
        fault_codes,
        vec![
            u64::from(MirrorFaultReason::UnknownProposition.code()),
            u64::from(MirrorFaultReason::InvalidInput.code()),
        ]
    );
    assert!(runtime.social_mirror_snapshot().propositions.is_empty());
}

#[test]
fn deterministic_bias_flags_keep_projection_and_stereotype_slots_clear() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 6);
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let direct = &runtime.social_mirror_snapshot().propositions[0];
    assert_eq!(
        direct.disposition_code,
        MirrorDisposition::PartialAccepted.code()
    );
    assert_ne!(
        direct.bias_flag_mask & MirrorBiasFlag::MissingAlternative.mask(),
        0
    );
    assert_eq!(direct.bias_flag_mask & MirrorBiasFlag::SingleCue.mask(), 0);
    assert_eq!(
        direct.bias_flag_mask & MirrorBiasFlag::OverMentalization.mask(),
        0
    );
    assert_eq!(direct.bias_flag_mask & MirrorBiasFlag::Projection.mask(), 0);
    assert_eq!(direct.bias_flag_mask & MirrorBiasFlag::Stereotype.mask(), 0);

    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::GeneralReference.code(),
        22,
        701,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let general = &runtime.social_mirror_snapshot().propositions[1];
    assert_eq!(general.disposition_code, MirrorDisposition::Held.code());
    assert_ne!(
        general.bias_flag_mask & MirrorBiasFlag::OverMentalization.mask(),
        0
    );
    assert_eq!(
        general.bias_flag_mask & MirrorBiasFlag::Projection.mask(),
        0
    );
    assert_eq!(
        general.bias_flag_mask & MirrorBiasFlag::Stereotype.mask(),
        0
    );
}

#[test]
fn source_evidence_refs_are_bounded() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 17);
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));

    let proposition = &runtime.social_mirror_snapshot().propositions[0];
    assert_eq!(proposition.source.source_evidence_ids.len(), 16);
    assert!(proposition
        .source
        .source_evidence_ids
        .contains(&u64::from(evidence_id)));
}

#[test]
fn invalid_social_inputs_and_non_other_observer_are_faults() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 1);
    let invalid_calls = [
        (0u16, 1u16, 21u64, 700u64, 250i16),
        (23, 99, 21, 700, 250),
        (23, 1, 0, 700, 250),
        (23, 1, 21, 0, 250),
        (23, 1, 21, 700, 0),
    ];
    for (observer_id, area_code, target, content, direction) in invalid_calls {
        assert!(!runtime.record_social_mirror(
            observer_id,
            area_code,
            target,
            content,
            direction,
            u64::from(evidence_id),
            evidence_id,
        ));
    }
    assert!(!runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        0,
        evidence_id,
    ));
    assert!(!runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        0,
    ));

    runtime
        .inject_world_envelope(WorldInputRequest::observer(44, 0.0, 603, 78))
        .unwrap();
    runtime.pump();
    assert!(!runtime.record_social_mirror(
        44,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    assert_eq!(runtime.stats().social_mirror_faults, 8);
}

#[test]
fn identical_scripts_replay_social_mirror_snapshot_deterministically() {
    fn run() -> fasti_core::SocialMirrorSnapshot {
        let mut runtime = Runtime::new(32, 256, 32);
        let evidence_id = seed_other_behavior(&mut runtime, 23, 6);
        runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::from(evidence_id),
            evidence_id,
        );
        runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            701,
            -250,
            u64::from(evidence_id),
            evidence_id,
        );
        runtime.social_mirror_snapshot()
    }

    assert_eq!(run(), run());
}

#[test]
fn active_mirror_context_does_not_write_decision_ledgers_during_pump() {
    let mut runtime = Runtime::new(32, 256, 32);
    let evidence_id = seed_other_behavior(&mut runtime, 23, 6);
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    assert_eq!(runtime.social_mirror_snapshot().active_count, 1);

    let goals_before = runtime.goals().snapshot();
    let learning_before = runtime.learning().snapshot();
    let episodic_before = runtime.recall_memory(MemoryKind::Episodic, 0, 32);
    let relational_before = runtime.recall_memory(MemoryKind::Relational, 0, 32);
    let self_before = runtime.self_model_snapshot();
    let other_before = runtime.other_model_snapshot();
    runtime.pump();
    assert_eq!(runtime.goals().snapshot(), goals_before);
    assert_eq!(runtime.learning().snapshot(), learning_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Episodic, 0, 32),
        episodic_before
    );
    assert_eq!(
        runtime.recall_memory(MemoryKind::Relational, 0, 32),
        relational_before
    );
    assert_eq!(runtime.self_model_snapshot(), self_before);
    assert_eq!(runtime.other_model_snapshot(), other_before);
}

struct InvalidRestoreStore;

impl MemoryStorePort for InvalidRestoreStore {
    fn write(&mut self, _record: MemoryRecord) -> Result<(), PortError> {
        Ok(())
    }

    fn recall(
        &self,
        _kind: MemoryKind,
        _since_ns: u64,
        _limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        Ok(Vec::new())
    }

    fn replay(&self, _since_ns: u64) -> Result<Vec<MemoryRecord>, PortError> {
        Ok(vec![MemoryRecord {
            id: 1,
            time_ns: 1,
            kind: MemoryKind::Episodic,
            content: 999,
            strength_bp: 10_001,
            evidence_id: 1,
            parent_event_id: 1,
            relation_key: 0,
        }])
    }

    fn consolidate(&mut self, _task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        Ok(MaintenanceOutcome {
            task_id: 1,
            duplicate: false,
            records: 0,
        })
    }

    fn len(&self) -> usize {
        0
    }
}

#[test]
fn failed_restore_keeps_hot_memory_and_social_mirror_revision_layer() {
    let mut runtime = Runtime::with_plain_store(32, 256, 32, InvalidRestoreStore);
    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    assert!(runtime.record_social_mirror(
        23,
        MirrorTargetArea::CapabilityReference.code(),
        21,
        700,
        250,
        u64::from(event.id),
        event.id,
    ));

    let memory_len_before = runtime.snapshot().memory_len;
    let memory_before = runtime.recall_memory(MemoryKind::Episodic, 0, 32);
    let mirror_before = runtime.social_mirror_snapshot();
    assert_eq!(runtime.restore_memory(), Err(PortError::Corrupted));
    assert_eq!(runtime.snapshot().memory_len, memory_len_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Episodic, 0, 32),
        memory_before
    );
    assert_eq!(runtime.social_mirror_snapshot(), mirror_before);
    assert_eq!(runtime.stats().memory_restore_failures, 1);
    assert_eq!(runtime.stats().social_mirror_faults, 0);
}
