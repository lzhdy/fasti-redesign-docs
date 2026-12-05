//! M39.3 集成测试：学习 journal 压缩失败计数、告警与硬上界。
//!
//! 边界：纯内存 / 确定性沙箱，不接大模型、自然语言、网络、真实机器人或多智能体。
//! 只断言工程上可引用、可审计、可重放、可回滚的契约；不证明任何脑事实。

use std::path::PathBuf;

use fasti_core::{
    DeterministicSandbox, FileLearningStore, GoalDraft, GoalKind, GoalOrigin, GoalStorePort,
    InMemoryGoalStore, InMemoryLearningStore, InMemoryStore, LearningCompactionHealth,
    LearningSnapshot, LearningStorePort, LearningUpdate, MemoryStorePort, PortError, Runtime,
    KIND_AUDIT_FAULT, MAX_LEARNING_JOURNAL_LINES,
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

/// journal 已达硬上界的学习存储：追加一律拒绝（fail-closed），并如实报告达界。
struct BoundedLearningStore {
    inner: InMemoryLearningStore,
}

impl LearningStorePort for BoundedLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        self.inner.load_learning()
    }

    fn append_learning_update(&mut self, _update: &LearningUpdate) -> Result<bool, PortError> {
        Err(PortError::Capacity)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        self.inner.replace_learning_snapshot(snapshot)
    }

    fn learning_compaction_health(&self) -> LearningCompactionHealth {
        LearningCompactionHealth {
            journal_lines: MAX_LEARNING_JOURNAL_LINES as u64,
            compaction_failures: 3_073,
            consecutive_compaction_failures: 3_073,
            last_failure_code: PortError::Io.code(),
            at_hard_bound: true,
        }
    }
}

/// 不维护压缩状态的端口：只用 trait 默认实现。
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

fn temp_path(tag: &str) -> PathBuf {
    PathBuf::from(std::env::temp_dir()).join(format!(
        "fasti-m39c-{}-{}-{}.jsonl",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

/// 硬上界拒绝路径：记 fault、不提交、不双学，且每个动作只拒绝一次（无重试风暴）。
#[test]
fn a_refused_journal_append_records_a_fault_without_committing() {
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        BoundedLearningStore {
            inner: InMemoryLearningStore::new(),
        },
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    // 拒绝是 fail-closed：不提交沙箱、不推进目标、不双学、不双驱动。
    assert_eq!(runtime.stats().learning_journal_bound_rejections, 1);
    assert_eq!(runtime.stats().learning_store_failures, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.stats().learning_updates, 0);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
    assert!(
        runtime
            .audit()
            .iter()
            .any(|event| event.kind == KIND_AUDIT_FAULT),
        "拒绝路径必须记 fault"
    );
    // 候选从未落盘，因此没有候选窗口。
    assert!(runtime.pending_learning_candidate().is_none());

    // 下一个动作同样被拒一次：每个动作一次拒绝，不放大成重试风暴。
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.stats().learning_journal_bound_rejections, 2);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.learning().last_outcome_id(), 0, "水位不推进");
}

/// 只读透出：健康度可读且不写任何状态。
#[test]
fn compaction_health_is_read_only_and_reports_the_hard_bound() {
    let runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        BoundedLearningStore {
            inner: InMemoryLearningStore::new(),
        },
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));

    let audit_len = runtime.audit().len();
    let stats = runtime.stats();
    let health = runtime.learning_compaction_health();
    assert_eq!(health.journal_lines, MAX_LEARNING_JOURNAL_LINES as u64);
    assert_eq!(health.compaction_failures, 3_073);
    assert_eq!(health.consecutive_compaction_failures, 3_073);
    assert_eq!(health.last_failure_code, PortError::Io.code());
    assert!(health.at_hard_bound);

    // 再读一次：审计环与统计完全不变。
    let again = runtime.learning_compaction_health();
    assert_eq!(again, health);
    assert_eq!(runtime.audit().len(), audit_len);
    assert_eq!(runtime.stats(), stats);
}

/// 端口不维护压缩状态时默认实现如实返回「无压缩状态」，不会谎报达界。
#[test]
fn a_port_without_compaction_state_reports_a_healthy_default() {
    let runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        PlainLearningStore {
            inner: InMemoryLearningStore::new(),
        },
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));

    let health = runtime.learning_compaction_health();
    assert_eq!(health, LearningCompactionHealth::default());
    assert!(!health.at_hard_bound);
}

/// 正常路径：真实文件存储下 journal 有界、无失败计数、无拒绝。
#[test]
fn a_healthy_file_store_reports_a_bounded_journal() {
    let path = temp_path("healthy-journal");
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        FileLearningStore::new(&path).unwrap(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0));
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().sandbox_actions, 1);
    let health = runtime.learning_compaction_health();
    assert_eq!(health.journal_lines, 1);
    assert_eq!(health.compaction_failures, 0);
    assert_eq!(health.consecutive_compaction_failures, 0);
    assert_eq!(health.last_failure_code, 0);
    assert!(!health.at_hard_bound);
    assert_eq!(runtime.stats().learning_journal_bound_rejections, 0);
    let _ = std::fs::remove_file(&path);
}
