//! M34 集成测试：分层记忆、证据引用、关系键与持久恢复。
//!
//! 边界：这里只保存确定性 u64 工程 token、证据 ID 和父事件引用；不生成自然语言事实、
//! 不做他者心智、信任评价、人格标签或自我叙事。

use fasti_core::{
    decode_world_envelope, DeterministicSandbox, GoalDraft, GoalKind, GoalOrigin, GoalStorePort,
    LearningStorePort, MemoryKind, MemoryRecord, MemoryStorePort, PortError, Runtime,
    RuntimeSnapshot, WorldInputRequest, WorldObserverRole, KIND_WORLD_ACTION,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m34-memory-{label}-{}-{counter}.txt",
        std::process::id()
    ))
}

fn cleanup(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let mut journal_name = path.as_os_str().to_os_string();
    journal_name.push(".tasks");
    let _ = std::fs::remove_file(PathBuf::from(journal_name));
    let mut backup_name = path.as_os_str().to_os_string();
    backup_name.push(".v4-migration-backup");
    let _ = std::fs::remove_file(PathBuf::from(backup_name));
}

fn draft_resource() -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_000,
        target_bp: 10_000,
        review_at_ns: 1_000,
        abandon_after_ns: 100_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 21,
        evidence: 7,
    }
}

fn activate_resource_goal<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort>(
    runtime: &mut Runtime<S, G, L>,
) {
    runtime.propose_goal(draft_resource()).unwrap();
    runtime.activate_goal(1, 22, 43).unwrap();
}

#[test]
fn repeated_content_writes_episodic_and_semantic_with_independent_evidence() {
    let mut runtime = Runtime::new(32, 256, 32);

    let first = runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 701))
        .unwrap();
    runtime.pump();
    let second = runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 701))
        .unwrap();
    runtime.pump();

    let episodic = runtime.recall_memory(MemoryKind::Episodic, 0, 10);
    let semantic = runtime.recall_memory(MemoryKind::Semantic, 0, 10);

    assert_eq!(episodic.len(), 2);
    assert_eq!(semantic.len(), 1);

    let first_episodic = episodic
        .iter()
        .find(|record| record.evidence_id == u64::from(first.id))
        .expect("first episodic record");
    let second_episodic = episodic
        .iter()
        .find(|record| record.evidence_id == u64::from(second.id))
        .expect("second episodic record");
    assert_eq!(first_episodic.parent_event_id, first.id);
    assert_eq!(second_episodic.parent_event_id, second.id);
    assert_eq!(first_episodic.relation_key, 0);
    assert_eq!(second_episodic.relation_key, 0);

    let semantic = semantic[0];
    assert_eq!(semantic.evidence_id, u64::from(second.id));
    assert_eq!(semantic.parent_event_id, second.id);
    assert_eq!(semantic.relation_key, 0);
}

#[test]
fn other_envelope_writes_relational_only_when_boundary_validates() {
    let mut runtime = Runtime::new(32, 256, 32);

    let other_request = WorldInputRequest::other(23, 0.0, 602, 77);
    let other = runtime
        .inject_world_envelope(other_request.clone())
        .unwrap();
    runtime.pump();

    let observer_request = WorldInputRequest::observer(44, 0.0, 603, 78);
    let observer = runtime
        .inject_world_envelope(observer_request.clone())
        .unwrap();
    runtime.pump();

    let environment = runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 604))
        .unwrap();
    runtime.pump();

    let other_meta = decode_world_envelope(other.payload).unwrap();
    let other_key =
        (u64::from(other_meta.observer_id) << 16) | u64::from(WorldObserverRole::Other.code());
    let observer_meta = decode_world_envelope(observer.payload).unwrap();
    let observer_key = (u64::from(observer_meta.observer_id) << 16)
        | u64::from(WorldObserverRole::Observer.code());

    let relational = runtime.recall_relation_memory(other_key, 0, 10);
    assert_eq!(relational.len(), 1);
    assert_eq!(relational[0].kind, MemoryKind::Relational);
    assert_eq!(relational[0].evidence_id, u64::from(other.id));
    assert_eq!(relational[0].parent_event_id, other.id);
    assert_eq!(relational[0].relation_key, other_key);

    assert!(runtime
        .recall_relation_memory(observer_key, 0, 10)
        .is_empty());
    assert!(runtime
        .recall_relation_memory(environment.payload.word(2), 0, 10)
        .is_empty());

    let episodic = runtime.recall_memory(MemoryKind::Episodic, 0, 10);
    assert_eq!(episodic.len(), 3);
}

#[test]
fn successful_learning_writes_procedural_reference_and_duplicate_stays_single() {
    let mut runtime =
        Runtime::new(32, 256, 32).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    activate_resource_goal(&mut runtime);

    runtime.decide_now();
    runtime.pump();

    let before_duplicate = runtime.recall_memory(MemoryKind::Procedural, 0, 10);
    assert_eq!(before_duplicate.len(), 1);

    let snapshot = runtime.learning().snapshot();
    let entry = snapshot.entries.first().expect("learning entry");
    let procedural = before_duplicate[0];
    assert_eq!(procedural.kind, MemoryKind::Procedural);
    assert_eq!(procedural.content, u64::from(entry.key));
    assert_eq!(procedural.evidence_id, snapshot.last_outcome_id);
    assert_ne!(procedural.parent_event_id, 0);
    assert_eq!(procedural.relation_key, 0);

    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .cloned()
        .expect("world action output");
    runtime.publisher().publish(action).unwrap();
    runtime.pump();
    runtime.drain_outputs().count();

    let after_duplicate = runtime.recall_memory(MemoryKind::Procedural, 0, 10);
    assert_eq!(after_duplicate.len(), 1);
    assert_eq!(runtime.stats().learning_updates, 1);
}

#[test]
fn file_memory_restores_kind_evidence_parent_relation_and_order() {
    let path = temp_path("restart");
    {
        let mut runtime = Runtime::with_store(
            32,
            256,
            32,
            fasti_core::FileMemoryStore::new(&path).unwrap(),
        )
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        activate_resource_goal(&mut runtime);
        runtime.decide_now();
        runtime.pump();

        let other_request = WorldInputRequest::other(31, 0.0, 812, 91);
        let _ = runtime.inject_world_envelope(other_request);
        runtime.pump();
        let _ = runtime.inject_world_envelope(WorldInputRequest::environment(0.0, 813));
        runtime.pump();
        let _ = runtime.inject_world_envelope(WorldInputRequest::environment(0.0, 813));
        runtime.pump();
    }

    {
        let mut reopened = Runtime::with_store(
            32,
            256,
            32,
            fasti_core::FileMemoryStore::new(&path).unwrap(),
        );
        let restored = reopened.restore_memory().unwrap();
        assert_eq!(restored, 9);

        let episodic = reopened.recall_memory(MemoryKind::Episodic, 0, 10);
        let semantic = reopened.recall_memory(MemoryKind::Semantic, 0, 10);
        let relational = reopened.recall_memory(MemoryKind::Relational, 0, 10);
        let procedural = reopened.recall_memory(MemoryKind::Procedural, 0, 10);

        assert_eq!(episodic.len(), 3);
        assert_eq!(semantic.len(), 1);
        assert_eq!(relational.len(), 1);
        assert_eq!(procedural.len(), 4);

        for record in reopened.replay_memory(1, 0).unwrap() {
            assert_ne!(record.evidence_id, 0);
            assert_ne!(record.parent_event_id, 0);
            if record.kind != MemoryKind::Relational {
                assert_eq!(record.relation_key, 0);
            }
        }

        let replay = reopened.replay_memory(2, 0).unwrap();
        let times: Vec<u64> = replay.iter().map(|record| record.time_ns).collect();
        assert!(times.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    cleanup(&path);
}

#[test]
fn v2_legacy_migrates_to_episodic_and_v3_invalid_evidence_is_rejected() {
    let path = temp_path("v2");
    std::fs::write(&path, "FASTI-MEMORY-V2,3\n1,0,5,10,6000\n").unwrap();

    {
        let mut store = fasti_core::FileMemoryStore::new(&path).unwrap();
        let legacy = store.replay(0).unwrap();
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].kind, MemoryKind::Episodic);
        assert_eq!(legacy[0].evidence_id, 0);
        assert_eq!(legacy[0].parent_event_id, 0);
        assert_eq!(legacy[0].relation_key, 0);

        store
            .write(MemoryRecord {
                id: 2,
                time_ns: 1,
                kind: MemoryKind::Semantic,
                content: 20,
                strength_bp: 5_000,
                evidence_id: 102,
                parent_event_id: 2,
                relation_key: 0,
            })
            .unwrap();
    }

    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.starts_with("FASTI-MEMORY-V4,3,1,3\n"));
    assert!(raw.contains("\nM,1,0,0,10,6000,0,0,0,1\n"));
    assert!(raw.contains("\nM,2,1,1,20,5000,102,2,0,2\n"));
    let reopened = fasti_core::FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.len(), 2);
    cleanup(&path);

    let zero_evidence_path = temp_path("v3-zero-evidence");
    std::fs::write(
        &zero_evidence_path,
        "FASTI-MEMORY-V3,3\n1,0,1,10,5000,0,1,0\n",
    )
    .unwrap();
    assert_eq!(
        fasti_core::FileMemoryStore::new(&zero_evidence_path).err(),
        Some(PortError::Corrupted)
    );
    cleanup(&zero_evidence_path);

    let relational_path = temp_path("v3-relational");
    std::fs::write(
        &relational_path,
        "FASTI-MEMORY-V3,3\n2,1,3,20,5000,202,2,0\n",
    )
    .unwrap();
    assert_eq!(
        fasti_core::FileMemoryStore::new(&relational_path).err(),
        Some(PortError::Corrupted)
    );
    cleanup(&relational_path);
}

#[test]
fn identical_m34_scripts_replay_deterministically() {
    fn run() -> (RuntimeSnapshot, Vec<(u16, fasti_core::Payload)>) {
        let mut runtime = Runtime::new(32, 256, 32);
        runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 901, 77))
            .unwrap();
        runtime.pump();
        let _ = runtime.inject_world_envelope(WorldInputRequest::environment(0.0, 902));
        runtime.pump();
        let _ = runtime.inject_world_envelope(WorldInputRequest::environment(0.0, 902));
        runtime.pump();

        let audit = runtime
            .audit()
            .iter()
            .map(|event| (event.kind, event.payload))
            .collect::<Vec<_>>();
        (runtime.snapshot(), audit)
    }

    assert_eq!(run(), run());
}
