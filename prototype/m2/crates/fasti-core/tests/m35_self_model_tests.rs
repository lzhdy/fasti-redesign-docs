//! M35 集成测试：最小自我快照引用、只读边界、事实保护与确定性重放。
//!
//! 边界：这里只验证目标、学习和记忆账本的引用编号、版本和审计因果；不生成自传、
//! 人格标签、情绪评价、他者信念或自我意识结论。

use fasti_core::{
    DeterministicSandbox, FileGoalStore, FileLearningStore, FileMemoryStore, GoalDraft, GoalKind,
    GoalOrigin, GoalStorePort, LearningStorePort, MemoryKind, MemoryStorePort, Runtime,
    SelfRevisionReason, KIND_SELF_MODEL_UPDATED,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str, suffix: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m35-self-{label}-{}-{counter}.{suffix}",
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

fn draft_resource() -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_000,
        target_bp: 5_000,
        review_at_ns: 1_000,
        abandon_after_ns: 100_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 35,
        evidence: 3_500,
    }
}

fn runtime() -> Runtime {
    Runtime::new(32, 256, 32).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0))
}

fn activate_resource<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort>(
    runtime: &mut Runtime<S, G, L>,
) {
    let proposed = runtime
        .propose_goal(draft_resource())
        .expect("goal proposed");
    runtime
        .activate_goal(proposed.goal_id, 35, proposed.evidence)
        .expect("goal activated");
}

fn decide_and_execute<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort>(
    runtime: &mut Runtime<S, G, L>,
) {
    runtime.decide_now();
    runtime.pump();
}

fn latest_self_update(runtime: &Runtime) -> Option<&fasti_core::Event> {
    runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_SELF_MODEL_UPDATED)
        .last()
}

#[test]
fn goal_transition_refreshes_active_goal_references_and_audit_cause() {
    let mut runtime = runtime();

    let empty = runtime.self_model_snapshot();
    assert!(empty.active_goal_ids.is_empty());

    let proposed = runtime
        .propose_goal(draft_resource())
        .expect("goal proposed");
    let after_proposal = runtime.self_model_snapshot();
    assert!(!after_proposal.active_goal_ids.contains(&proposed.goal_id));

    runtime
        .activate_goal(proposed.goal_id, 35, proposed.evidence)
        .expect("goal activated");
    let after_activation = runtime.self_model_snapshot();
    assert_eq!(after_activation.active_goal_ids, vec![proposed.goal_id]);

    let update = latest_self_update(&runtime).expect("self update audit event");
    assert_eq!(
        update.payload.word(1),
        SelfRevisionReason::GoalTransition.code() as u64
    );
    assert_ne!(update.payload.word(2), 0);
    assert_ne!(update.payload.word(3), 0);
    assert!(update.parent_len > 0);

    runtime
        .complete_goal(proposed.goal_id, 35, proposed.evidence)
        .expect("goal completed");
    let after_completion = runtime.self_model_snapshot();
    assert!(after_completion.active_goal_ids.is_empty());
}

#[test]
fn valid_action_revision_records_version_evidence_parent_and_current_action() {
    let mut runtime = runtime();
    activate_resource(&mut runtime);

    let before = runtime.self_model_snapshot();
    decide_and_execute(&mut runtime);
    let after = runtime.self_model_snapshot();

    assert!(after.revision_version > before.revision_version);
    let action = after.current_action.expect("current action reference");
    assert_ne!(action.action_event_id, 0);
    assert_ne!(action.outcome_id, 0);
    assert_ne!(after.last_parent_event_id, 0);
    assert_ne!(after.last_evidence_id, 0);

    let reasons: Vec<u64> = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_SELF_MODEL_UPDATED)
        .map(|event| event.payload.word(1))
        .collect();
    assert!(reasons.contains(&(SelfRevisionReason::DecisionAction.code() as u64)));
    assert!(reasons.contains(&(SelfRevisionReason::ActionOutcome.code() as u64)));
}

#[test]
fn capability_references_match_learning_ledger_without_duplicate_accounts() {
    let mut runtime = runtime();
    activate_resource(&mut runtime);

    decide_and_execute(&mut runtime);
    decide_and_execute(&mut runtime);

    let learning = runtime.learning().snapshot();
    let self_model = runtime.self_model_snapshot();

    assert_eq!(learning.entries.len(), self_model.capability_refs.len());
    for entry in &learning.entries {
        let reference = self_model
            .capability_refs
            .iter()
            .find(|item| item.context_key == entry.key)
            .expect("capability reference for learning entry");
        assert_eq!(reference.action_kind_code, entry.action_kind.code());
        assert_eq!(
            reference.goal_kind_code,
            entry.goal_kind.map_or(7, |kind| kind.code())
        );
        assert_eq!(reference.attempts, entry.attempts);
    }
}

#[test]
fn outcome_reference_is_completed_and_restart_drops_inflight_action() {
    let memory_path = temp_path("memory", "txt");
    let goal_path = temp_path("goal", "jsonl");
    let learning_path = temp_path("learning", "jsonl");
    let paths = [
        memory_path.clone(),
        goal_path.clone(),
        learning_path.clone(),
    ];

    {
        let mut runtime = Runtime::with_all_stores(
            32,
            256,
            32,
            FileMemoryStore::new(&memory_path).unwrap(),
            FileGoalStore::new(&goal_path).unwrap(),
            FileLearningStore::new(&learning_path).unwrap(),
        )
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        activate_resource(&mut runtime);
        decide_and_execute(&mut runtime);

        let action = runtime
            .self_model_snapshot()
            .current_action
            .expect("inflight action before restart");
        assert_ne!(action.outcome_id, 0);
        assert_eq!(action.outcome_id, runtime.learning().last_outcome_id());
    }

    let mut reopened = Runtime::with_all_stores(
        32,
        256,
        32,
        FileMemoryStore::new(&memory_path).unwrap(),
        FileGoalStore::new(&goal_path).unwrap(),
        FileLearningStore::new(&learning_path).unwrap(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    reopened.restore_goals().unwrap();
    reopened.restore_learning().unwrap();
    reopened.restore_memory().unwrap();

    let restored = reopened.self_model_snapshot();
    assert!(restored.current_action.is_none());
    assert!(restored.continuity_version > 0);
    assert!(!restored.capability_refs.is_empty());
    assert!(restored
        .experience_refs
        .iter()
        .any(|reference| reference.kind_code == MemoryKind::Procedural.code() as u16));

    let learning = reopened.learning().snapshot();
    assert_eq!(
        restored
            .capability_refs
            .iter()
            .map(|reference| reference.context_key)
            .collect::<Vec<_>>(),
        learning
            .entries
            .iter()
            .map(|entry| entry.key)
            .collect::<Vec<_>>()
    );

    cleanup(&paths);
}

#[test]
fn read_only_self_query_does_not_change_goal_learning_or_memory_facts() {
    let mut runtime = runtime();
    activate_resource(&mut runtime);
    decide_and_execute(&mut runtime);

    let goals_before = runtime.goals().snapshot();
    let learning_before = runtime.learning().snapshot();
    let memory_before = runtime.recall_memory(MemoryKind::Episodic, 0, 32);
    let procedural_before = runtime.recall_memory(MemoryKind::Procedural, 0, 32);

    let _ = runtime.query_self_model(3_501);

    assert_eq!(runtime.goals().snapshot(), goals_before);
    assert_eq!(runtime.learning().snapshot(), learning_before);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Episodic, 0, 32),
        memory_before
    );
    assert_eq!(
        runtime.recall_memory(MemoryKind::Procedural, 0, 32),
        procedural_before
    );
}

#[test]
fn leaf_modules_do_not_reference_self_model_writer() {
    let base = std::env!("CARGO_MANIFEST_DIR");
    for source in [
        "decision.rs",
        "attention.rs",
        "learning.rs",
        "goal.rs",
        "motivation.rs",
        "action.rs",
        "neural.rs",
    ] {
        let text = std::fs::read_to_string(format!("{base}/src/{source}"))
            .unwrap_or_else(|error| panic!("read {source}: {error}"));
        for forbidden in [
            "self_model",
            "SelfModel",
            "record_decision_action",
            "record_action_outcome",
        ] {
            assert!(
                !text.contains(forbidden),
                "{source} must not reference {forbidden}"
            );
        }
    }
}

#[test]
fn identical_scripts_replay_self_snapshot_deterministically() {
    fn run() -> fasti_core::SelfModelSnapshot {
        let mut runtime = runtime();
        activate_resource(&mut runtime);
        decide_and_execute(&mut runtime);
        decide_and_execute(&mut runtime);
        runtime.self_model_snapshot()
    }

    assert_eq!(run(), run());
}

#[test]
fn empty_fact_ledgers_return_empty_references_without_inventing_memory() {
    let mut runtime = Runtime::new(32, 256, 32);
    let snapshot = runtime.query_self_model(3_502);

    assert_eq!(snapshot.continuity_version, 0);
    assert_eq!(snapshot.revision_version, 0);
    assert!(snapshot.active_goal_ids.is_empty());
    assert!(snapshot.current_action.is_none());
    assert!(snapshot.capability_refs.is_empty());
    assert!(snapshot.experience_refs.is_empty());
}
