//! M36 集成测试：Other 身份引用、持久恢复、只读边界、确定性重放与静态隔离。
//!
//! 边界：这里只校验身份键、行为证据引用、假设槽位、关系引用和审计因果；不生成信任、
//! 亲近、人格、情绪或必然意图结论。反例计数和衰减在 `other_model.rs` 单元测试中同步覆盖。

use fasti_core::{
    FileMemoryStore, MemoryKind, OtherHypothesisStatus, Runtime, WorldInputRequest,
    WorldObserverRole, KIND_AUDIT_FAULT, KIND_OTHER_MODEL_QUERIED, KIND_OTHER_MODEL_UPDATED,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m36-other-{label}-{}-{counter}.txt",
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
fn other_envelope_records_identity_behavior_reference_and_audit() {
    let mut runtime = Runtime::new(32, 256, 32);

    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    let snapshot = runtime.other_model_snapshot();
    assert_eq!(snapshot.identities.len(), 1);
    let identity = &snapshot.identities[0];
    assert_eq!(identity.observer_id, 23);
    assert_eq!(identity.role_code, WorldObserverRole::Other.code());
    assert_eq!(identity.evidence_count, 1);
    assert_eq!(snapshot.hypotheses.len(), 1);
    assert_eq!(snapshot.hypotheses[0].support_count, 1);
    assert_eq!(snapshot.recent_evidence.len(), 1);
    assert_eq!(snapshot.recent_evidence[0].content_token, 602);
    assert_eq!(snapshot.recent_evidence[0].layer_code, 0);

    let update = runtime
        .audit()
        .iter()
        .find(|audit_event| audit_event.kind == KIND_OTHER_MODEL_UPDATED)
        .expect("other model update audit event");
    assert_eq!(update.parents[0], event.id);
    assert_ne!(update.payload.word(0), 0);

    let queried = runtime.query_other_model(identity.relation_key);
    assert_eq!(queried.identities.len(), 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|audit_event| audit_event.kind == KIND_OTHER_MODEL_QUERIED));
    assert_eq!(runtime.stats().other_model_faults, 0);
}

#[test]
fn observer_and_envelope_do_not_create_other_identity() {
    let mut runtime = Runtime::new(32, 256, 32);

    runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::observer(44, 0.0, 603, 78))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 604))
        .unwrap();
    runtime.pump();

    let snapshot = runtime.other_model_snapshot();
    assert_eq!(snapshot.identities.len(), 1);
    assert_eq!(snapshot.identities[0].observer_id, 23);
}

#[test]
fn repeated_other_evidence_updates_one_identity_without_duplicate_account() {
    let mut runtime = Runtime::new(32, 256, 32);

    runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 603, 78))
        .unwrap();
    runtime.pump();

    let snapshot = runtime.other_model_snapshot();
    assert_eq!(snapshot.identities.len(), 1);
    assert_eq!(snapshot.identities[0].evidence_count, 2);
    assert_eq!(snapshot.hypotheses[0].support_count, 2);
    assert_eq!(snapshot.recent_evidence.len(), 2);
}

#[test]
fn counter_evidence_records_counter_ref_without_removing_support_evidence() {
    let mut runtime = Runtime::new(32, 256, 32);
    let support_event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    assert!(runtime.record_other_counter(23, 608, support_event.id));

    let snapshot = runtime.other_model_snapshot();
    let hypothesis = &snapshot.hypotheses[0];
    assert_eq!(hypothesis.support_count, 1);
    assert_eq!(hypothesis.counter_count, 1);
    assert_eq!(hypothesis.support_evidence_id, u64::from(support_event.id));
    assert_ne!(hypothesis.counter_evidence_id, 0);
    assert_eq!(
        hypothesis.status_code,
        OtherHypothesisStatus::Countered.code()
    );
    assert_eq!(snapshot.recent_evidence.len(), 2);
    assert!(snapshot
        .recent_evidence
        .iter()
        .any(|evidence| evidence.evidence_id == u64::from(support_event.id)));
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_OTHER_MODEL_UPDATED));
}

#[test]
fn invalid_counter_evidence_is_rejected_and_audited_as_fault() {
    let mut runtime = Runtime::new(32, 256, 32);

    assert!(!runtime.record_other_counter(0, 608, 0));

    let snapshot = runtime.other_model_snapshot();
    assert!(snapshot.identities.is_empty());
    assert_eq!(runtime.stats().other_model_faults, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_AUDIT_FAULT));
}

#[test]
fn file_restart_rebuilds_other_identity_from_relational_memory() {
    let path = temp_path("restart");
    let before = {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
            .unwrap();
        runtime.pump();
        runtime.other_model_snapshot()
    };

    {
        let mut reopened = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        assert_eq!(reopened.restore_memory().unwrap(), 2);
        let after = reopened.other_model_snapshot();

        assert_eq!(after.identities.len(), 1);
        assert_eq!(
            after.identities[0].relation_key,
            before.identities[0].relation_key
        );
        assert_eq!(
            after.identities[0].last_evidence_id,
            before.identities[0].last_evidence_id
        );
        assert_eq!(after.recent_evidence, before.recent_evidence);
        assert_eq!(after.hypotheses.len(), 1);
    }

    cleanup(&path);
}

#[test]
fn read_only_other_query_does_not_change_fact_ledgers() {
    let mut runtime = Runtime::new(32, 256, 32);
    runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    let goals_before = runtime.goals().snapshot();
    let learning_before = runtime.learning().snapshot();
    let memory_before = runtime.recall_memory(MemoryKind::Relational, 0, 32);
    let self_before = runtime.self_model_snapshot();
    let other_before = runtime.other_model_snapshot();

    let queried = runtime.query_other_model(other_before.identities[0].relation_key);

    assert_eq!(runtime.goals().snapshot(), goals_before);
    assert_eq!(runtime.learning().snapshot(), learning_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Relational, 0, 32),
        memory_before
    );
    assert_eq!(runtime.self_model_snapshot(), self_before);
    assert_eq!(runtime.other_model_snapshot(), other_before);
    assert_eq!(queried.identities.len(), 1);
}

#[test]
fn identical_scripts_replay_other_snapshot_deterministically() {
    fn run() -> fasti_core::OtherModelSnapshot {
        let mut runtime = Runtime::new(32, 256, 32);
        runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
            .unwrap();
        runtime.pump();
        runtime
            .inject_world_envelope(WorldInputRequest::other(24, 0.0, 603, 78))
            .unwrap();
        runtime.pump();
        runtime.advance_ns(1_000);
        runtime.other_model_snapshot()
    }

    assert_eq!(run(), run());
}

#[test]
fn zero_observer_is_rejected_before_other_account_is_created() {
    let mut runtime = Runtime::new(32, 256, 32);

    assert!(runtime
        .inject_world_envelope(WorldInputRequest::other(0, 0.0, 602, 77))
        .is_err());
    let snapshot = runtime.other_model_snapshot();
    assert!(snapshot.identities.is_empty());
    assert_eq!(runtime.stats().other_model_faults, 0);
}

#[test]
fn leaf_modules_do_not_reference_other_model_writer() {
    let base = std::env!("CARGO_MANIFEST_DIR");
    for source in [
        "decision.rs",
        "attention.rs",
        "goal.rs",
        "learning.rs",
        "motivation.rs",
        "action.rs",
        "neural.rs",
    ] {
        let text = std::fs::read_to_string(format!("{base}/src/{source}"))
            .unwrap_or_else(|error| panic!("read {source}: {error}"));
        for forbidden in [
            "OtherModel",
            "record_behavior",
            "record_counter",
            "rebuild_other_model",
        ] {
            assert!(
                !text.contains(forbidden),
                "{source} must not reference {forbidden}"
            );
        }
    }

    let other =
        std::fs::read_to_string(format!("{base}/src/other_model.rs")).expect("read other_model.rs");
    for forbidden in [
        "self_model",
        "SelfModel",
        "trust",
        "personality",
        "affinity",
    ] {
        assert!(
            !other.contains(forbidden),
            "other_model.rs must not reference {forbidden}"
        );
    }
}
