//! M24 集成测试：Runtime 沙箱执行、学习反馈、驱动批量持久化、快照与统计。
//!
//! 边界：纯内存/确定性沙箱，不接大模型、自然语言、网络、真实机器人或多智能体。

use fasti_core::{
    ActionKind, DecisionContext, DecisionEngine, DecisionPolicy, DeniedReason,
    DeterministicSandbox, DriveKind, DriveState, Event, FileLearningStore, Goal, GoalContext,
    GoalDraft, GoalKind, GoalLedgerSnapshot, GoalOrigin, GoalStatus, GoalStorePort, GoalTransition,
    InMemoryGoalStore, InMemoryLearningStore, InMemoryStore, LearningHint, LearningSnapshot,
    LearningStorePort, LearningUpdate, MemoryStorePort, Payload, PlanState, PortError, Runtime,
    SandboxEventKind, SandboxZoneKind, KIND_ACTION_OUTCOME, KIND_DECISION_DENIED,
    KIND_DRIVE_CHANGED, KIND_GOAL_TRANSITION, KIND_LEARNING_UPDATED, KIND_PROGRESS_WITNESS,
    KIND_SANDBOX_EVENT, KIND_WORLD_ACTION, MODULE_ACTION, MODULE_WORLD,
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

fn runtime_with_sandbox() -> Runtime {
    Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::with_levels(10_000, 0, 0, 0))
}

fn republish_first_action(runtime: &mut Runtime) {
    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .cloned()
        .expect("world action output");
    runtime.publisher().publish(action).unwrap();
    runtime.pump();
}

/// 故障学习存储：前 `remaining_failures` 次追加直接失败，之后委托内存存储。
struct FaultLearningStore {
    inner: InMemoryLearningStore,
    remaining_failures: u8,
}

impl FaultLearningStore {
    fn new(remaining_failures: u8) -> Self {
        Self {
            inner: InMemoryLearningStore::new(),
            remaining_failures,
        }
    }
}

impl LearningStorePort for FaultLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        self.inner.load_learning()
    }

    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError> {
        if self.remaining_failures > 0 {
            self.remaining_failures -= 1;
            return Err(PortError::Unavailable);
        }
        self.inner.append_learning_update(update)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        self.inner.replace_learning_snapshot(snapshot)
    }
}

#[test]
fn sandbox_action_feeds_learning_and_audits_outcome() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().sandbox_action_failures, 0);
    assert_eq!(runtime.stats().learning_updates, 1);
    assert_eq!(runtime.stats().learning_duplicates, 0);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_ACTION_OUTCOME));
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_LEARNING_UPDATED));
    assert!(runtime.goals().goal(1).unwrap().progress_bp > 0);
}

#[test]
fn feedback_outcome_id_uses_learning_next_not_sandbox_local() {
    // 预置跨会话水位：learning last=5、next=6；沙箱本地编号从 1 开始。
    let mut store = InMemoryLearningStore::new();
    store
        .replace_learning_snapshot(&LearningSnapshot {
            next_outcome_id: 6,
            last_outcome_id: 5,
            updates_count: 5,
            entries: Vec::new(),
        })
        .unwrap();
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        store,
    )
    .with_sandbox(DeterministicSandbox::new());
    runtime.restore_learning().unwrap();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.learning().last_outcome_id(), 6);
    assert_eq!(runtime.learning().next_outcome_id(), 7);

    let learning = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_LEARNING_UPDATED && event.payload.word(0) == 6)
        .last()
        .unwrap();
    // 反馈编号取自学习账本 next_outcome_id（6），而非沙箱本地 outcome_id。
    assert_eq!(learning.payload.word(0), 6);

    let outcome = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_ACTION_OUTCOME)
        .unwrap();
    // 沙箱本地引用编号从 1 开始。
    assert_eq!(outcome.payload.word(0), 1);
}

#[test]
fn preview_then_apply_advances_next_id_only_on_success() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.learning().last_outcome_id(), 1);
    assert_eq!(runtime.learning().next_outcome_id(), 2);

    // 重发同一 WORLD_ACTION，验证沙箱判重而不是生成新 action_id=2。
    republish_first_action(&mut runtime);
    assert_eq!(runtime.stats().sandbox_action_failures, 1);
    assert_eq!(runtime.stats().learning_updates, 1);
    assert_eq!(runtime.learning().last_outcome_id(), 1);
    assert_eq!(runtime.learning().next_outcome_id(), 2);
}

#[test]
fn duplicate_action_does_not_double_reward() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();
    let first_progress = runtime.goals().goal(1).unwrap().progress_bp;

    republish_first_action(&mut runtime);
    let second_progress = runtime.goals().goal(1).unwrap().progress_bp;

    assert_eq!(first_progress, second_progress);
    assert_eq!(runtime.stats().learning_updates, 1);
}

#[test]
fn goal_reaching_target_is_explicitly_completed() {
    let mut runtime = runtime_with_sandbox();
    // 目标阈值 2_000，单次 AdvanceGoal 推进 2_500，达到 target 必须显式完成。
    activate_resource_goal(&mut runtime, 2_000);

    runtime.decide_now();
    runtime.pump();

    let goal = runtime.goals().goal(1).unwrap();
    assert_eq!(goal.status, GoalStatus::Completed);
    assert!(goal.progress_bp >= goal.target_bp);
}

#[test]
fn fault_store_failure_leaves_sandbox_retryable() {
    let store = FaultLearningStore::new(1);
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        store,
    )
    .with_sandbox(DeterministicSandbox::new());
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    // 持久化失败：真实 sandbox 未前进，学习账本未提交，可安全重试。
    assert_eq!(runtime.stats().learning_store_failures, 1);
    assert_eq!(runtime.stats().learning_updates, 0);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
    assert_eq!(runtime.sandbox().unwrap().next_outcome_id(), 1);
    assert_eq!(runtime.learning().next_outcome_id(), 1);

    // 故障清除后同动作重试成功，不触发 DuplicateAction。
    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().learning_updates, 1);
}

#[test]
fn drive_batch_is_persisted_audited_and_recoverable() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert!(runtime.stats().drive_updates >= 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_DRIVE_CHANGED));

    // 资源 10_000 -> 9_000，能量压力 = 10_000 - 9_000 = 1_000；躯体能量因成本下降 5%。
    assert_eq!(runtime.drives().get(DriveKind::Energy), 1_000);
    let somatic = runtime.snapshot().somatic;
    assert!(somatic.energy > 94.0 && somatic.energy < 96.0);

    // 驱动状态已落盘，重启恢复后保持一致。
    let restored = runtime.restore_goals().unwrap();
    assert!(restored > 0);
    assert_eq!(runtime.drives().get(DriveKind::Energy), 1_000);
}

#[test]
fn learning_restores_across_sessions_while_sandbox_restarts_from_one() {
    let path = std::env::temp_dir().join(format!(
        "fasti-m24-learning-{}-{}.jsonl",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    ));
    let _ = std::fs::remove_file(&path);

    {
        let store = FileLearningStore::new(&path).unwrap();
        let mut runtime = Runtime::with_all_stores(
            16,
            256,
            16,
            InMemoryStore::new(16),
            InMemoryGoalStore::new(64),
            store,
        )
        .with_sandbox(DeterministicSandbox::new());
        activate_resource_goal(&mut runtime, 10_000);
        runtime.decide_now();
        runtime.pump();
        assert_eq!(runtime.learning().last_outcome_id(), 1);
    }

    // 新会话：学习水位恢复；沙箱不持久化，本地编号仍从 1 开始。
    let store = FileLearningStore::new(&path).unwrap();
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        store,
    )
    .with_sandbox(DeterministicSandbox::new());
    let entries = runtime.restore_learning().unwrap();
    assert!(entries >= 1);
    assert_eq!(runtime.learning().last_outcome_id(), 1);
    assert_eq!(runtime.learning().next_outcome_id(), 2);

    // 恢复后继续学习：跨会话反馈编号续接到 2，沙箱本地 outcome_id 仍从 1 开始。
    activate_resource_goal(&mut runtime, 10_000);
    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.learning().last_outcome_id(), 2);
    assert_eq!(runtime.learning().next_outcome_id(), 3);
    let local_outcome = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_ACTION_OUTCOME)
        .unwrap();
    assert_eq!(local_outcome.payload.word(0), 1);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn snapshot_carries_sandbox_zones_and_learning_fields() {
    let idle = Runtime::new(16, 256, 16);
    assert!(idle.snapshot().sandbox_zones.is_none());

    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);
    runtime.decide_now();
    runtime.pump();

    let snapshot = runtime.snapshot();
    assert!(snapshot.sandbox_zones.is_some());
    assert_eq!(snapshot.sandbox_zones.unwrap().len(), 4);
    assert!(snapshot.learning_entries >= 1);
    assert_eq!(snapshot.learning_updates, 1);
    assert!(snapshot.learning_progress_bp <= 10_000);
}

#[test]
fn inject_sandbox_event_updates_zone_and_audits() {
    let mut runtime = runtime_with_sandbox();

    let evidence = runtime.inject_sandbox_event(SandboxEventKind::Threat, 2_000);
    assert!(evidence > 0);
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(fasti_core::SandboxZoneKind::Threat)
            .level_bp,
        2_000
    );
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_SANDBOX_EVENT));
}

#[test]
fn default_hint_keeps_m23_decision_baseline() {
    let context = DecisionContext {
        now_ns: 0,
        state: PlanState {
            goal_progress_bp: 0,
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp: 10_000,
            maintenance_bp: 0,
            fatigue_bp: 0,
            sleep_pressure_bp: 0,
            integrity_bp: 10_000,
            hpa_bp: 1_000,
            social_bp: 5_000,
            evidence: 0,
        },
        active_goal: Some(GoalContext {
            id: 1,
            kind: GoalKind::Resource,
            priority_bp: 8_000,
            progress_bp: 0,
            review_at_ns: 1_000,
        }),
        committed_goal_id: Some(1),
        next_review_ns: 1_000,
        memory_evidence: 0,
        abandon_recommended: false,
        learning: LearningHint::default(),
        other_relationship: None,
        self_mirror: None,
        identity: fasti_core::IdentityValueHint::default(),
    };
    let outcome = DecisionEngine::new(DecisionPolicy::default()).decide(context);

    let advance = outcome
        .plan
        .steps
        .iter()
        .find(|step| step.option.kind == ActionKind::AdvanceGoal)
        .expect("AdvanceGoal option present");
    let ledgers = advance.option.ledgers;
    // 默认提示：价值中性点 5_000、置信度 0，缩放偏差为 0，不改动 M23 基线账本。
    assert_eq!(ledgers.capability_bp, 250);
    assert_eq!(ledgers.information_bp, 0);
    assert_eq!(ledgers.maintenance_bp, 0);
    assert_eq!(ledgers.goal_bp, 1_600);
}

#[test]
fn sandbox_disabled_action_still_written_to_outputs() {
    let mut runtime = Runtime::new(16, 256, 16);
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.drain_outputs().count(), 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.stats().learning_updates, 0);
}

fn publish_sandbox_action(
    runtime: &mut Runtime,
    action_id: u32,
    kind: ActionKind,
    goal_id: u64,
    risk: f32,
    reversible: bool,
) {
    let reversible_bit = if reversible { 1u64 << 32 } else { 0 };
    let event = Event::new(
        action_id,
        runtime.clock().now_ns(),
        MODULE_ACTION,
        MODULE_WORLD,
        KIND_WORLD_ACTION,
        Payload::new(
            action_id as u64,
            reversible_bit | risk.to_bits() as u64,
            kind.code() as u64,
            goal_id,
        ),
    );
    runtime.publisher().publish(event).unwrap();
    runtime.pump();
}

#[test]
fn initial_sandbox_zones_mirror_into_drives_before_first_action() {
    let runtime = Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::with_levels(
        10_000, 5_000, 2_000, 3_000,
    ));
    assert_eq!(runtime.drives().get(DriveKind::Threat), 5_000);
    assert_eq!(runtime.drives().get(DriveKind::Uncertainty), 2_000);
    assert_eq!(runtime.drives().get(DriveKind::Maintenance), 3_000);
    assert_eq!(runtime.drives().get(DriveKind::Energy), 0);
}

#[test]
fn threat_zone_mirror_selects_mitigate_on_first_decide() {
    let mut runtime = Runtime::new(16, 256, 16)
        .with_sandbox(DeterministicSandbox::with_levels(10_000, 5_000, 0, 0));
    runtime.decide_now();
    runtime.pump();
    let action = runtime
        .outputs()
        .find(|event| event.kind == KIND_WORLD_ACTION)
        .expect("mitigate action published");
    assert_eq!(
        action.payload.word(2),
        ActionKind::MitigateThreat.code() as u64
    );
}

#[test]
fn learned_hint_raises_advance_goal_goal_ledger() {
    let mut hint = LearningHint::default();
    let index = ActionKind::AdvanceGoal.code() as usize;
    hint.action_value_bp[index] = 10_000;
    hint.action_confidence_bp[index] = 10_000;
    let context = DecisionContext {
        now_ns: 0,
        state: PlanState {
            goal_progress_bp: 0,
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp: 10_000,
            maintenance_bp: 0,
            fatigue_bp: 0,
            sleep_pressure_bp: 0,
            integrity_bp: 10_000,
            hpa_bp: 1_000,
            social_bp: 5_000,
            evidence: 0,
        },
        active_goal: Some(GoalContext {
            id: 1,
            kind: GoalKind::Resource,
            priority_bp: 8_000,
            progress_bp: 0,
            review_at_ns: 1_000,
        }),
        committed_goal_id: Some(1),
        next_review_ns: 1_000,
        memory_evidence: 0,
        abandon_recommended: false,
        learning: hint,
        other_relationship: None,
        self_mirror: None,
        identity: fasti_core::IdentityValueHint::default(),
    };
    let outcome = DecisionEngine::new(DecisionPolicy::default()).decide(context);
    let advance = outcome
        .plan
        .steps
        .iter()
        .find(|step| step.option.kind == ActionKind::AdvanceGoal)
        .expect("AdvanceGoal option present");
    // 基线 goal_bp 1_600 + 学到偏差缩放 5_000 = 6_600。
    assert_eq!(advance.option.ledgers.goal_bp, 6_600);
}

#[test]
fn observe_action_lowers_uncertainty_zone() {
    let mut runtime = runtime_with_sandbox();
    runtime.inject_sandbox_event(SandboxEventKind::Uncertainty, 5_000);

    publish_sandbox_action(&mut runtime, 1, ActionKind::Observe, 0, 0.05, true);

    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Uncertainty)
            .level_bp,
        2_500
    );
    assert_eq!(runtime.stats().sandbox_actions, 1);
}

#[test]
fn maintain_action_lowers_maintenance_zone() {
    let mut runtime = runtime_with_sandbox();
    runtime.inject_sandbox_event(SandboxEventKind::Maintenance, 4_000);

    publish_sandbox_action(&mut runtime, 2, ActionKind::Maintain, 0, 0.15, true);

    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Maintenance)
            .level_bp,
        1_000
    );
    assert_eq!(runtime.stats().sandbox_actions, 1);
}

#[test]
fn mitigate_threat_action_lowers_threat_zone() {
    let mut runtime = runtime_with_sandbox();
    runtime.inject_sandbox_event(SandboxEventKind::Threat, 5_000);

    publish_sandbox_action(&mut runtime, 3, ActionKind::MitigateThreat, 0, 0.2, true);

    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Threat)
            .level_bp,
        2_000
    );
    assert_eq!(runtime.stats().sandbox_actions, 1);
}

#[test]
fn insufficient_resource_outcome_counts_failure_without_progress() {
    let mut runtime =
        Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::with_levels(0, 0, 0, 0));
    activate_resource_goal(&mut runtime, 10_000);

    publish_sandbox_action(&mut runtime, 1, ActionKind::AdvanceGoal, 1, 0.1, true);

    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().sandbox_action_failures, 1);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 0);
}

#[test]
fn irreversible_high_risk_action_is_rejected_by_second_gate() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    // risk 0.9 > 0.8 且可逆位为 0：二次安全门拒绝。
    publish_sandbox_action(&mut runtime, 1, ActionKind::AdvanceGoal, 1, 0.9, false);

    assert_eq!(runtime.stats().sandbox_action_failures, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.snapshot().output_len, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
}

#[test]
fn successful_outcome_audits_goal_transition_chain() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_GOAL_TRANSITION));
}

/// 故障目标存储：首次 `replace_goal_snapshot` 失败，之后委托内存存储。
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

#[test]
fn goal_store_replace_failure_keeps_sandbox_and_progress_untouched() {
    let store = FaultGoalStore {
        inner: InMemoryGoalStore::new(64),
        fail_replace: true,
    };
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        store,
        InMemoryLearningStore::new(),
    )
    .with_sandbox(DeterministicSandbox::new());
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    // 账本提交失败：sandbox 未回写、进度未推进、学习水位不前进，可安全重试。
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert!(runtime.stats().goal_store_failures >= 1);
    assert_eq!(runtime.goals().goal(1).unwrap().progress_bp, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
}

/// 冲突学习存储：追加幂等返回 false，但盘上快照水位与候选更新不一致。
struct ConflictLearningStore {
    inner: InMemoryLearningStore,
}

impl LearningStorePort for ConflictLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        match self.inner.load_learning()? {
            Some(mut snapshot) => {
                snapshot.last_outcome_id = 0;
                Ok(Some(snapshot))
            }
            None => Ok(Some(LearningSnapshot::default())),
        }
    }

    fn append_learning_update(&mut self, _update: &LearningUpdate) -> Result<bool, PortError> {
        Ok(false)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        self.inner.replace_learning_snapshot(snapshot)
    }
}

#[test]
fn idempotent_replay_mismatch_aborts_without_commit() {
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        InMemoryStore::new(16),
        InMemoryGoalStore::new(64),
        ConflictLearningStore {
            inner: InMemoryLearningStore::new(),
        },
    )
    .with_sandbox(DeterministicSandbox::new());
    activate_resource_goal(&mut runtime, 10_000);

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().learning_store_failures, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.stats().learning_updates, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
}

#[test]
fn same_seed_runs_replay_deterministically() {
    let mut first = Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::new());
    let mut second = Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::new());
    activate_resource_goal(&mut first, 10_000);
    activate_resource_goal(&mut second, 10_000);

    first.decide_now();
    first.pump();
    second.decide_now();
    second.pump();

    assert_eq!(
        first.snapshot().sandbox_zones,
        second.snapshot().sandbox_zones
    );
    assert_eq!(
        first.stats().sandbox_actions,
        second.stats().sandbox_actions
    );
    assert_eq!(
        first.learning().last_outcome_id(),
        second.learning().last_outcome_id()
    );
}

#[test]
fn completed_goal_action_is_rejected_without_learning_placement() {
    let mut runtime = runtime_with_sandbox();
    activate_resource_goal(&mut runtime, 10_000);
    runtime.complete_goal(1, 1, 0).unwrap();
    let next_before = runtime.learning().next_outcome_id();

    // 指向已完成目标的 AdvanceGoal：二次门之前即按非 Active 拒绝，不写学习存储。
    publish_sandbox_action(&mut runtime, 1, ActionKind::AdvanceGoal, 1, 0.1, true);

    assert_eq!(runtime.stats().sandbox_action_failures, 1);
    assert_eq!(runtime.stats().sandbox_actions, 0);
    assert_eq!(runtime.learning().next_outcome_id(), next_before);
    assert_eq!(runtime.learning().len(), 0);
    assert_eq!(runtime.stats().learning_updates, 0);
    assert!(runtime.sandbox().unwrap().last_action_id().is_none());
}

#[test]
fn world_threat_event_injects_zone_but_endocrine_gate_holds_mitigation() {
    let mut runtime = runtime_with_sandbox();

    // threat=0.5 -> 5_000 bp，世界事件先镜像进沙箱 Threat 区域；M31 高层风险门拦截 MitigateThreat。
    runtime.inject_world_event(0.5, 7_001);
    runtime.pump();

    let threat = runtime
        .sandbox()
        .unwrap()
        .zone(SandboxZoneKind::Threat)
        .level_bp;
    assert_eq!(threat, 5_000);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_DECISION_DENIED
            && event.payload.word(1) == ActionKind::MitigateThreat.code() as u64
            && event.payload.word(2) == DeniedReason::EndocrineProtection.code() as u64));
    assert!(runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_ACTION_OUTCOME)
        .all(|event| (event.payload.word(2) >> 16) != ActionKind::MitigateThreat.code() as u64));
    assert_eq!(runtime.stats().sandbox_actions, 1);
}

#[test]
fn novel_evidence_event_injects_uncertainty_zone_and_observe_has_delta() {
    let mut runtime = runtime_with_sandbox();

    // 新证据（未知 content）-> Uncertainty 注入 5_000；闭环决策执行 Observe。
    runtime.inject_world_event(0.0, 7_002);
    runtime.pump();

    let uncertainty = runtime
        .sandbox()
        .unwrap()
        .zone(SandboxZoneKind::Uncertainty)
        .level_bp;
    // Observe 实际 delta=-2_500：5_000 -> 2_500。
    assert_eq!(uncertainty, 2_500);
    let outcome = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_ACTION_OUTCOME)
        .expect("sandbox outcome audited");
    assert_ne!(outcome.payload.word(2) & 1, 0);
    assert_eq!(runtime.stats().sandbox_actions, 1);
}

#[test]
fn drives_mirror_sandbox_mut_zone_change_without_persist() {
    let mut runtime = runtime_with_sandbox();

    runtime
        .sandbox_mut()
        .unwrap()
        .inject_event(SandboxEventKind::Threat, 3_000, 1);
    assert_eq!(runtime.drives().get(DriveKind::Threat), 3_000);

    runtime
        .sandbox_mut()
        .unwrap()
        .inject_event(SandboxEventKind::Uncertainty, 2_000, 2);
    assert_eq!(runtime.drives().get(DriveKind::Uncertainty), 2_000);
    assert_eq!(
        runtime.snapshot().drive_total_pressure,
        runtime.drives().total_pressure()
    );
}

#[test]
fn zero_level_action_emits_no_effective_decision_witness() {
    let mut runtime = runtime_with_sandbox();
    // 不确定度为 0：Observe 的 actual delta=0，不产生 EFFECTIVE_DECISION 见证。
    publish_sandbox_action(&mut runtime, 1, ActionKind::Observe, 0, 0.05, true);

    let witness = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_PROGRESS_WITNESS)
        .last()
        .expect("progress witness recorded");
    let bits = witness.payload.word(0) as u8;
    const NEW_EVIDENCE: u8 = 1 << 0;
    const EFFECTIVE_DECISION: u8 = 1 << 2;
    assert_ne!(bits & NEW_EVIDENCE, 0);
    assert_eq!(bits & EFFECTIVE_DECISION, 0);
}
