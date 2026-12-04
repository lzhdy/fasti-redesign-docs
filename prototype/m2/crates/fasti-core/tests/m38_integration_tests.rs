//! M38.4：M35–M37 确定性多会话集成脚本。
//!
//! 本文件把 WorldBoundary Other 信封、关系/行为事实、OtherModel、SocialMirror、
//! SelfModel、DecisionContext/ActionGate 和 Audit 放进同一条可重放脚本。所有 Self/Other/
//! SocialMirror 都只是事实账本派生或 revision layer：不生成读心、人格、身份核心或自我意识结论。

use fasti_core::{
    DecisionDisposition, DeterministicSandbox, FileGoalStore, FileLearningStore, FileMemoryStore,
    GoalDraft, GoalKind, GoalOrigin, GoalStorePort, LearningStorePort, MemoryKind, MemoryStorePort,
    MirrorDisposition, MirrorFaultReason, MirrorTargetArea, Runtime, WorldInputRequest,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const OBSERVER_ID: u16 = 23;
const TARGET_REF_KEY: u64 = 21;

fn temp_path(label: &str, suffix: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m38-integration-{label}-{}-{counter}.{suffix}",
        std::process::id()
    ))
}

fn cleanup(paths: &[PathBuf]) {
    for path in paths {
        let _ = std::fs::remove_file(path);
        let mut journal = path.as_os_str().to_os_string();
        journal.push(".tasks");
        let _ = std::fs::remove_file(PathBuf::from(journal));
    }
}

fn resource_goal() -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_000,
        target_bp: 5_000,
        review_at_ns: 1_000,
        abandon_after_ns: 100_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 38,
        evidence: 3_800,
    }
}

fn seed_seven_other_observations<S, G, L>(runtime: &mut Runtime<S, G, L>) -> u32
where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: LearningStorePort,
{
    let mut last_event_id = 0;
    for index in 0..7u16 {
        let event = runtime
            .inject_world_envelope(WorldInputRequest::other(
                OBSERVER_ID,
                0.0,
                u64::from(600 + index),
                77 + u32::from(index),
            ))
            .expect("valid other envelope");
        runtime.pump();
        last_event_id = event.id;
    }
    last_event_id
}

fn exercise_conflicted_then_rollback_social_chain<S, G, L>(runtime: &mut Runtime<S, G, L>)
where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: LearningStorePort,
{
    let evidence_id = seed_seven_other_observations(runtime);
    assert!(runtime.record_other_counter(OBSERVER_ID, 608, evidence_id));

    assert!(runtime.record_social_mirror(
        OBSERVER_ID,
        MirrorTargetArea::CapabilityReference.code(),
        TARGET_REF_KEY,
        700,
        250,
        u64::from(evidence_id),
        evidence_id,
    ));
    let initial = runtime.social_mirror_snapshot();
    assert_eq!(initial.active_count, 1);
    assert_eq!(
        initial.propositions[0].disposition_code,
        MirrorDisposition::Accepted.code()
    );
    let proposition_id = initial.propositions[0].proposition_id;

    assert!(runtime.record_social_mirror(
        OBSERVER_ID,
        MirrorTargetArea::CapabilityReference.code(),
        TARGET_REF_KEY,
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

    runtime.query_social_mirror(TARGET_REF_KEY);
    let rollback_parent = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == fasti_core::KIND_SELF_MIRROR_QUERIED)
        .last()
        .expect("social query audit event");
    assert!(runtime.rollback_social_mirror(
        proposition_id,
        u64::from(rollback_parent.id),
        rollback_parent.id,
    ));
    let rolled_back = runtime.social_mirror_snapshot();
    assert_eq!(rolled_back.active_count, 1);
    assert_eq!(
        rolled_back.propositions[0].disposition_code,
        MirrorDisposition::Accepted.code()
    );
}

fn audit_fingerprint(
    runtime: &Runtime<impl MemoryStorePort, impl GoalStorePort, impl LearningStorePort>,
) -> Vec<(u16, u8, Vec<u32>, [u64; 4])> {
    runtime
        .audit()
        .iter()
        .map(|event| {
            (
                event.kind,
                event.parent_len,
                event.parents.to_vec(),
                [
                    event.payload.word(0),
                    event.payload.word(1),
                    event.payload.word(2),
                    event.payload.word(3),
                ],
            )
        })
        .collect()
}

#[test]
fn m35_m37_chain_is_deterministic_and_social_context_remains_read_only() {
    fn run() -> (
        fasti_core::SelfModelSnapshot,
        fasti_core::OtherModelSnapshot,
        fasti_core::SocialMirrorSnapshot,
        Vec<fasti_core::MemoryRecord>,
        fasti_core::RuntimeStats,
        Vec<(u16, u8, Vec<u32>, [u64; 4])>,
    ) {
        let mut runtime = Runtime::new(32, 512, 64)
            .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        exercise_conflicted_then_rollback_social_chain(&mut runtime);

        let goals_before = runtime.goals().snapshot();
        let learning_before = runtime.learning().snapshot();
        let episodic_before = runtime.recall_memory(MemoryKind::Episodic, 0, 64);
        let relational_before = runtime.recall_memory(MemoryKind::Relational, 0, 64);
        let other_before = runtime.other_model_snapshot();
        let social_before = runtime.social_mirror_snapshot();

        let idle_decision = runtime.decide_with_options(Vec::new());
        assert_eq!(idle_decision.denied.len(), 0);
        assert_eq!(runtime.stats().decision_safety_denied, 0);
        assert_eq!(runtime.goals().snapshot(), goals_before);
        assert_eq!(runtime.learning().snapshot(), learning_before);
        assert_eq!(
            runtime.recall_memory(MemoryKind::Episodic, 0, 64),
            episodic_before
        );
        assert_eq!(
            runtime.recall_memory(MemoryKind::Relational, 0, 64),
            relational_before
        );
        assert_eq!(runtime.other_model_snapshot(), other_before);
        assert_eq!(runtime.social_mirror_snapshot(), social_before);

        let proposed = runtime
            .propose_goal(resource_goal())
            .expect("resource goal proposed");
        runtime
            .activate_goal(proposed.goal_id, 38, proposed.evidence)
            .expect("goal activated");
        let action_decision = runtime.decide_now();
        runtime.pump();
        assert_eq!(action_decision.denied.len(), 0);
        assert_eq!(action_decision.disposition, DecisionDisposition::Execute);
        assert_eq!(runtime.stats().decision_safety_denied, 0);
        assert_eq!(runtime.other_model_snapshot(), other_before);
        assert_eq!(runtime.social_mirror_snapshot(), social_before);

        (
            runtime.self_model_snapshot(),
            runtime.other_model_snapshot(),
            runtime.social_mirror_snapshot(),
            runtime.recall_memory(MemoryKind::Relational, 0, 64),
            runtime.stats(),
            audit_fingerprint(&runtime),
        )
    }

    assert_eq!(run(), run());
}

#[test]
fn restart_rebuilds_m35_m37_views_then_recreates_social_revision_from_facts() {
    let memory_path = temp_path("memory", "txt");
    let goal_path = temp_path("goal", "jsonl");
    let learning_path = temp_path("learning", "jsonl");
    let paths = [
        memory_path.clone(),
        goal_path.clone(),
        learning_path.clone(),
    ];

    let before = {
        let mut runtime = Runtime::with_all_stores(
            32,
            512,
            64,
            FileMemoryStore::new(&memory_path).unwrap(),
            FileGoalStore::new(&goal_path).unwrap(),
            FileLearningStore::new(&learning_path).unwrap(),
        )
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        exercise_conflicted_then_rollback_social_chain(&mut runtime);

        let proposed = runtime
            .propose_goal(resource_goal())
            .expect("resource goal proposed");
        runtime
            .activate_goal(proposed.goal_id, 38, proposed.evidence)
            .expect("goal activated");
        let action = runtime.decide_now();
        assert_eq!(action.disposition, DecisionDisposition::Execute);
        runtime.pump();
        (
            runtime.self_model_snapshot(),
            runtime.other_model_snapshot(),
            runtime.social_mirror_snapshot(),
        )
    };

    let mut reopened = Runtime::with_all_stores(
        32,
        512,
        64,
        FileMemoryStore::new(&memory_path).unwrap(),
        FileGoalStore::new(&goal_path).unwrap(),
        FileLearningStore::new(&learning_path).unwrap(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    reopened.restore_goals().unwrap();
    reopened.restore_learning().unwrap();
    let restored_memory_count = reopened.restore_memory().unwrap();
    assert!(restored_memory_count > 0);

    let restored_other = reopened.other_model_snapshot();
    assert_eq!(restored_other.identities.len(), 1);
    assert_eq!(restored_other.identities[0].observer_id, OBSERVER_ID);
    assert_eq!(restored_other.identities[0].evidence_count, 7);

    let restored_self = reopened.self_model_snapshot();
    assert!(restored_self.continuity_version > 0);
    assert!(!restored_self.capability_refs.is_empty());
    assert_eq!(restored_self.active_goal_ids, before.0.active_goal_ids);

    let empty_social = reopened.social_mirror_snapshot();
    assert_eq!(empty_social.revision_version, 0);
    assert!(empty_social.propositions.is_empty());
    assert!(empty_social.continuity_version > 0);

    assert!(!reopened.record_social_mirror(
        OBSERVER_ID,
        MirrorTargetArea::CapabilityReference.code(),
        TARGET_REF_KEY,
        700,
        250,
        u64::MAX,
        1,
    ));
    assert_eq!(reopened.stats().social_mirror_faults, 1);
    let invalid_evidence_fault = reopened
        .audit()
        .iter()
        .last()
        .expect("missing evidence audit fault");
    assert_eq!(invalid_evidence_fault.kind, fasti_core::KIND_AUDIT_FAULT);
    assert_eq!(
        invalid_evidence_fault.payload.word(3),
        u64::from(MirrorFaultReason::MissingEvidence.code())
    );

    let evidence_id = restored_other.identities[0].last_evidence_id;
    let parent_event_id = restored_other.identities[0].last_parent_event_id;
    assert!(reopened.record_social_mirror(
        OBSERVER_ID,
        MirrorTargetArea::CapabilityReference.code(),
        TARGET_REF_KEY,
        700,
        250,
        evidence_id,
        parent_event_id,
    ));
    let recreated = reopened.social_mirror_snapshot();
    assert!(recreated_proposition_is_active(&recreated), "{recreated:?}");
    assert_eq!(recreated.propositions[0].evidence_id, evidence_id);
    assert_eq!(reopened.stats().self_model_faults, 0);
    assert_eq!(reopened.stats().other_model_faults, 0);

    cleanup(&paths);
}

fn recreated_proposition_is_active(snapshot: &fasti_core::SocialMirrorSnapshot) -> bool {
    snapshot.propositions.first().is_some_and(|proposition| {
        proposition.disposition_code == MirrorDisposition::Accepted.code()
            || proposition.disposition_code == MirrorDisposition::PartialAccepted.code()
    })
}
