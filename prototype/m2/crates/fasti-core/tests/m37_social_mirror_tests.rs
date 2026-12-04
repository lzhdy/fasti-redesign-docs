//! M37 集成测试：社会镜映候选、Runtime 受控入口、只读查询与重启空重建。
//!
//! 这里只验证确定性来源引用、候选修订视图和审计因果；不生成读心、人格、声誉或身份结论。

use fasti_core::{
    FileMemoryStore, MemoryKind, MirrorDisposition, MirrorSourceGrade, MirrorTargetArea, Runtime,
    WorldInputRequest, KIND_AUDIT_FAULT, KIND_SELF_MIRROR_QUERIED, KIND_SELF_MIRROR_UPDATED,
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
    assert!(runtime
        .audit()
        .iter()
        .any(|audit_event| audit_event.kind == KIND_AUDIT_FAULT));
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
    }

    cleanup(&path);
}
