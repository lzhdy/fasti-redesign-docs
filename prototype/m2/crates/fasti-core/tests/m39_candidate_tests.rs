//! M39.2 集成测试：学习候选 N 阻塞的显式处置。
//!
//! 边界：纯内存 / 确定性沙箱，不接大模型、自然语言、网络、真实机器人或多智能体。
//! 只断言工程上可引用、可审计、可重放、可回滚的契约；不证明任何脑事实。

use std::path::PathBuf;

use fasti_core::{
    DeterministicSandbox, DriveState, FileLearningStore, Goal, GoalDraft, GoalKind,
    GoalLedgerSnapshot, GoalOrigin, GoalStorePort, GoalTransition, InMemoryGoalStore,
    InMemoryLearningStore, InMemoryStore, LearningDispositionReason, LearningDispositionStatus,
    LearningSnapshot, LearningStorePort, LearningUpdate, MemoryStorePort, PortError, Runtime,
    KIND_LEARNING_CANDIDATE_DISPOSITION,
};

fn draft(target_bp: u16) -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_000,
        target_bp,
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
    target_bp: u16,
) {
    runtime.propose_goal(draft(target_bp)).unwrap();
    runtime.activate_goal(1, 22, 43).unwrap();
}

/// 故障目标存储：首次 `replace_goal_snapshot` 失败，之后委托内存存储。
/// 首次失败正好制造「候选 N 已落盘、目标未提交」的候选窗口。
struct FaultGoalStore {
    inner: InMemoryGoalStore,
    fail_replace: bool,
}

impl GoalStorePort for FaultGoalStore {
    fn load_goals(&mut self) -> Result<Option<GoalLedgerSnapshot>, PortError> {
        self.inner.load_goals()
    }

    fn append_goal_transition(
        &mut self,
        transition: &GoalTransition,
        goal: &Goal,
        drives: DriveState,
    ) -> Result<bool, PortError> {
        self.inner.append_goal_transition(transition, goal, drives)
    }

    fn save_drives(&mut self, drives: DriveState) -> Result<(), PortError> {
        self.inner.save_drives(drives)
    }

    fn replace_goal_snapshot(&mut self, snapshot: &GoalLedgerSnapshot) -> Result<(), PortError> {
        if self.fail_replace {
            self.fail_replace = false;
            return Err(PortError::Unavailable);
        }
        self.inner.replace_goal_snapshot(snapshot)
    }
}

/// 不支持处置记录的学习存储：只用端口默认实现（返回空 / `Ok(false)`）。
struct PlainLearningStore {
    inner: InMemoryLearningStore,
}

impl LearningStorePort for PlainLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        self.inner.load_learning()
    }

    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError> {
        self.inner.append_learning_update(update)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        self.inner.replace_learning_snapshot(snapshot)
    }
}

fn runtime_with_candidate_window() -> Runtime<InMemoryStore, FaultGoalStore, InMemoryLearningStore>
{
    Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        FaultGoalStore {
            inner: InMemoryGoalStore::new(64),
            fail_replace: true,
        },
        InMemoryLearningStore::new(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0))
}

fn temp_path(tag: &str) -> PathBuf {
    PathBuf::from(std::env::temp_dir()).join(format!(
        "fasti-m39-{}-{}-{}.jsonl",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

/// 候选窗口：候选落盘、目标提交失败；跨 tick 重试同一动作也会被候选阻塞
/// （`learning_store_matches` 要求 `updated_at_ns` 逐项相等，而 tick 会推进时钟）。
#[test]
fn a_blocked_candidate_is_detected_and_audited_without_committing() {
    let mut runtime = runtime_with_candidate_window();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    // 候选 1 已落盘、热账本未承认：只读视图可见，且未提交任何动作。
    let pending = runtime
        .pending_learning_candidate()
        .expect("候选窗口应可见");
    assert_eq!(pending.outcome_id, 1);
    assert_eq!(pending.ledger_last_outcome_id, 0);
    assert!(!pending.recorded_prepared, "尚未被后续动作撞上");
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 0);

    // 生产 loop 每个 tick 推进时钟；跨 tick 重试必然与落盘候选不一致。
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().learning_candidate_blocks, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0, "阻塞期间不提交动作");
    assert_eq!(runtime.stats().learning_updates, 0, "阻塞期间不双学");
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_LEARNING_CANDIDATE_DISPOSITION));

    let pending = runtime.pending_learning_candidate().expect("阻塞仍在");
    assert_eq!(pending.outcome_id, 1);
    assert!(pending.recorded_prepared, "已记录 Prepared 处置");
}

#[test]
fn aborting_the_blocked_candidate_lets_a_different_action_learn_again() {
    let mut runtime = runtime_with_candidate_window();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.stats().learning_candidate_blocks, 1);

    // 显式中止：撤销候选效果、推进水位，后续动作可继续学习。
    assert!(runtime
        .abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort)
        .unwrap());
    assert_eq!(runtime.stats().learning_candidate_aborts, 1);
    assert!(runtime.pending_learning_candidate().is_none(), "阻塞已解除");
    assert_eq!(
        runtime.learning().last_outcome_id(),
        1,
        "水位推进到被中止编号"
    );
    assert_eq!(
        runtime.learning().next_outcome_id(),
        2,
        "编号不复用，后续动作用新编号"
    );
    assert_eq!(runtime.learning().len(), 0, "被中止候选的效果未进入账本");

    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().sandbox_actions, 1, "后续动作正常提交");
    assert_eq!(runtime.stats().learning_updates, 1);
    assert_eq!(runtime.learning().last_outcome_id(), 2);
}

#[test]
fn abort_is_idempotent_and_reports_nothing_to_abort_when_clear() {
    let mut runtime = runtime_with_candidate_window();
    activate_resource_goal(&mut runtime, 10_000);

    // 没有候选窗口时中止：Ok(false)，不写任何处置记录。
    assert!(!runtime
        .abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort)
        .unwrap());
    assert_eq!(runtime.stats().learning_candidate_aborts, 0);

    runtime.decide_now();
    runtime.pump();
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();

    assert!(runtime
        .abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort)
        .unwrap());
    // 阻塞已解除后再中止：无候选可中止。
    assert!(!runtime
        .abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort)
        .unwrap());
    assert_eq!(runtime.stats().learning_candidate_aborts, 1);
}

#[test]
fn aborting_without_a_prepared_record_reports_manual_required() {
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        FaultGoalStore {
            inner: InMemoryGoalStore::new(64),
            fail_replace: true,
        },
        PlainLearningStore {
            inner: InMemoryLearningStore::new(),
        },
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    // 端口不支持处置记录：没有 Prepared 记录就无法重建纯数值处置行，如实报告。
    assert_eq!(
        runtime.abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort),
        Err(PortError::InvalidInput)
    );
    assert_eq!(runtime.stats().learning_candidate_manual_required, 1);
    assert!(
        runtime.pending_learning_candidate().is_some(),
        "无法自动处置时阻塞保持，不静默放行"
    );
}

#[test]
fn aborted_candidate_replays_identically_from_the_file_store() {
    let path = temp_path("abort-replay");
    let expected = {
        let mut runtime = Runtime::with_all_stores(
            16,
            256,
            16,
            InMemoryStore::new(16),
            FaultGoalStore {
                inner: InMemoryGoalStore::new(64),
                fail_replace: true,
            },
            FileLearningStore::new(&path).unwrap(),
        )
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        activate_resource_goal(&mut runtime, 10_000);

        runtime.decide_now();
        runtime.pump();
        runtime.advance_ns(1_000_000);
        runtime.decide_now();
        runtime.pump();
        assert!(runtime
            .abort_blocked_learning_candidate(LearningDispositionReason::ExplicitAbort)
            .unwrap());
        runtime.advance_ns(1_000_000);
        runtime.decide_now();
        runtime.pump();

        assert_eq!(runtime.stats().sandbox_actions, 1);
        runtime.learning().snapshot()
    };

    // 重开文件：重放结果与热账本一致，被中止候选不复活、不双学。
    let reopened = FileLearningStore::new(&path).unwrap();
    let replayed = reopened.snapshot().unwrap().clone();
    assert_eq!(replayed.last_outcome_id, expected.last_outcome_id);
    assert_eq!(replayed.updates_count, expected.updates_count);
    assert_eq!(replayed.entries, expected.entries);
    let records = reopened.learning_dispositions();
    assert!(
        records
            .iter()
            .any(|record| record.status == LearningDispositionStatus::Aborted),
        "中止记录跨重放保留"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_restart_absorbs_the_candidate_without_double_learning() {
    let path = temp_path("restart-absorbs");
    {
        let mut runtime = Runtime::with_all_stores(
            16,
            256,
            16,
            InMemoryStore::new(16),
            FaultGoalStore {
                inner: InMemoryGoalStore::new(64),
                fail_replace: true,
            },
            FileLearningStore::new(&path).unwrap(),
        )
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
        activate_resource_goal(&mut runtime, 10_000);
        runtime.decide_now();
        runtime.pump();
        assert_eq!(runtime.stats().sandbox_actions, 0);
    }

    // 重启后从盘上恢复：候选已被承认（at-most-once），后续动作用新编号，
    // 不重复应用候选 1 的学习效果。
    let mut restarted = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        FileLearningStore::new(&path).unwrap(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    restarted.restore_learning().unwrap();
    assert_eq!(restarted.learning().last_outcome_id(), 1);
    assert_eq!(restarted.learning().next_outcome_id(), 2);
    assert!(
        restarted.pending_learning_candidate().is_none(),
        "重启后水位对齐，阻塞自动消失"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn blocked_actions_never_commit_to_the_sandbox() {
    let mut runtime = runtime_with_candidate_window();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();

    // 阻塞动作被拒：不提交沙箱、不推进目标进度、不双学、不双驱动。
    // （动作仍作为审计信封留在输出队列，这是既有语义；被拒的是沙箱提交。）
    assert_eq!(runtime.stats().learning_candidate_blocks, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.stats().learning_updates, 0);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
}
