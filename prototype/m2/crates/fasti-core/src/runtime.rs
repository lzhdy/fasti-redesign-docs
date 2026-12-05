use std::collections::BTreeMap;

use crate::action::{
    decode_action_permission, decode_candidate_id, encode_action_permission, ActionCandidate,
    ActionGate, ActionGrant, ActionPermission,
};
use crate::adapter::{
    validate_percept, AdapterCounters, AdapterPumpReport, AdapterSlot, WorldAdapter,
};
use crate::attention::{
    Appraisal, AttentionCandidate, AttentionConfig, AttentionDecision, AttentionDecisionKind,
    AttentionDisposition, AttentionManager, AttentionSource, EndocrineLoad, InteroceptiveLoad,
    ProgressWitness,
};
use crate::audit::AuditRing;
use crate::bus::{bounded_channel, PublishError, Publisher, Subscriber};
use crate::clock::LogicalClock;
use crate::cross_file::{evaluate_cross_file_watermarks, CrossFileWatermarkReport};
use crate::decision::{
    ActionKind, DecisionContext, DecisionDisposition, DecisionEngine, DecisionOutcome,
    DecisionPolicy, GoalContext, IdentityHintReason, IdentityValueHint, PlanState,
    IDENTITY_CONSISTENCY_CAP_BP, IDENTITY_HINT_SLOTS, IDENTITY_VALUE_CONSISTENCY_BP,
};
use crate::drive::{DriveError, DriveKind, DriveState};
use crate::endocrine::{
    EndocrineAdvanceReport, EndocrineChannel, EndocrineSnapshot, EndocrineState,
    EndocrineTriggerReport,
};
use crate::event::{
    Event, Payload, KIND_ACTION_AUTHORIZATION, KIND_ACTION_OUTCOME, KIND_ATTENTION_DECISION,
    KIND_ATTENTION_SLEEP, KIND_AUDIT_FAULT, KIND_CLARIFICATION_REQUESTED, KIND_COMMITMENT_SWITCH,
    KIND_DECISION_DENIED, KIND_DECISION_MADE, KIND_DRIVE_CHANGED, KIND_ENDOCRINE_ADVANCED,
    KIND_ENDOCRINE_TRIGGERED, KIND_EXPLORATION, KIND_GOAL_PROPOSED, KIND_GOAL_RESTORED,
    KIND_GOAL_TRANSITION, KIND_LANGUAGE_CONTROL_DISPOSITION, KIND_LEARNING_CANDIDATE_DISPOSITION,
    KIND_LEARNING_UPDATED, KIND_MEMORY_CONSOLIDATED, KIND_MEMORY_EVIDENCE_RECALLED,
    KIND_MEMORY_PROMOTION_DISPOSITION, KIND_MEMORY_RECALLED, KIND_MEMORY_RELATION_RECALLED,
    KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN, KIND_MOTIVATION_INTERRUPT,
    KIND_MOTIVATION_PRESSURE_RELEASED, KIND_NEURAL_AUTONOMIC_CHANGED, KIND_NEURAL_HANDLER_FAULT,
    KIND_NEURAL_MODE_BROADCAST, KIND_NEURAL_REFLEX, KIND_NEURAL_SALIENCE, KIND_OTHER_MODEL_QUERIED,
    KIND_OTHER_MODEL_UPDATED, KIND_PLAN_SELECTED, KIND_PLAN_STEP, KIND_PLAN_TRUNCATED,
    KIND_PROGRESS_WITNESS, KIND_SANDBOX_EVENT, KIND_SELF_MIRROR_QUERIED, KIND_SELF_MIRROR_UPDATED,
    KIND_SELF_MODEL_QUERIED, KIND_SELF_MODEL_UPDATED, KIND_SOMATIC_CHANGED, KIND_VALUE_CONFLICT,
    KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_ACTION, MODULE_ATTENTION, MODULE_AUDIT,
    MODULE_BRAIN, MODULE_DECISION, MODULE_ENDOCRINE, MODULE_GOAL, MODULE_LANGUAGE, MODULE_LEARNING,
    MODULE_MEMORY, MODULE_MOTIVATION, MODULE_NEURAL, MODULE_OTHER, MODULE_SANDBOX, MODULE_SELF,
    MODULE_SOMATIC, MODULE_WORLD,
};
use crate::event::{
    KIND_ADAPTER_ACTION, KIND_ADAPTER_FAULT, KIND_ADAPTER_PERCEPT,
    KIND_OUTBOUND_PROMOTION_DISPOSITION, KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT,
};
use crate::goal::{
    Goal, GoalDraft, GoalError, GoalKind, GoalLedger, GoalLedgerSnapshot, GoalStatus,
    GoalTransition, GoalTransitionKind,
};
use crate::goal_store::{GoalStorePort, InMemoryGoalStore};
use crate::growth_registry::{
    CapabilityDomain, CapabilityRegistrationRequest, GrowthCapabilityEntry, GrowthCorrectionEvent,
    GrowthCorrectionProposalRequest, GrowthObservationRequest, GrowthObservationSample,
    GrowthRegistry, GrowthRegistryError,
};
use crate::identity_narrative::{
    IdentityMigrationLedger, IdentityNarrativeChain, IdentityNarrativeRequest,
    IdentityNarrativeVersion, MigrationReviewStatus, ModelMigrationResolveRequest,
    ModelMigrationReview, ModelMigrationReviewRequest,
};
use crate::identity_ownership::{
    IdentityConflict, IdentityConflictOpenRequest, IdentityConflictResolveRequest,
    IdentityOwnershipEvent, IdentityOwnershipRegistry, IdentityRegistryError, IdentityScopeCode,
    IdentityTransitionRequest, IdentityValueKind, IdentityValueRecord,
    IdentityValueRegistrationRequest, IdentityValueStatus,
};
use crate::identity_scope_jump::{evaluate_identity_scope_jump, IdentityScopeJump};
use crate::l6_coordinator::{
    L6CallBudget, L6CallDecision, L6CallReport, L6CircuitState, L6DegradationPosture,
    L6RuntimeCoordinator, L6RuntimeStats,
};
use crate::l6_model::{
    L6ModelFaultReason, L6ModelPort, L6ModelRequest, L6ModelStatus, L6ReadOnlySnapshot,
    PlaceholderL6ModelPort, L6_PROTOCOL_VERSION,
};
use crate::l6_outbound::{
    L6OutboundDisposition, L6OutboundHostHealth, L6OutboundLaneReport, L6OutboundModelPort,
    L6OutboundPingOutcome, L6OutboundSessionOutcome, L6OutboundStats, L6_OUTBOUND_PROTOCOL_VERSION,
};
use crate::l6_proposal::{
    L6ProposalDisposition, L6ProposalEnvelope, L6ProposalError, L6ProposalKind, L6ProposalPayload,
    L6ProposalScope, L6ProposalSourceCategory, L6_PROMPT_VERSION,
};
use crate::language_control::LanguageControlRequest;
use crate::language_interpreter::{
    L6LanguageInterpretRequest, L6LanguageInterpreter, LanguageControlDecision,
    PlaceholderL6LanguageInterpreter,
};
use crate::language_session::{
    LanguageAuditEntry, LanguageRuntimeSession, LanguageRuntimeStats, LanguageSessionDisposition,
    LanguageSessionError, LanguageSubmissionReport, LANGUAGE_DETAIL_CIRCUIT_OPEN,
};
use crate::learning::{
    LearningFeedback, LearningLedger, LearningRateProfile, LearningUpdate, ACTION_SLOTS,
    FAST_ALPHA_BP, SLOW_ALPHA_BP,
};
use crate::learning_store::{
    InMemoryLearningStore, LearningCompactionHealth, LearningDisposition,
    LearningDispositionReason, LearningDispositionStatus, LearningStorePort,
};
use crate::memory::{
    MemoryHistory, MemoryKind, MemoryRecord, MemoryWriteError, MemoryWriteRequest,
};
use crate::motivation::{
    MotivationGoalRequest, MotivationGoalRevision, MotivationOutcomeRequest, MotivationPlanner,
    MotivationState, MotivationTrigger,
};
use crate::neural::{
    NeuralDeliveryReport, NeuralPlane, NeuralPlaneSnapshot, NeuralReflexDecision,
    NeuralReflexRequest,
};
use crate::other_model::{
    other_relation_key, OtherModel, OtherModelSnapshot, OtherRelationshipRef,
};
use crate::other_recovery::{evaluate_other_recovery, OtherRecoveryReport};
use crate::port_contracts::NeuralSignal;
use crate::ports::{
    InMemoryStore, MaintenanceOutcome, MaintenanceResumeOutcome, MemoryStorePort, PortError,
    RuntimeStableMemoryPort,
};
use crate::sandbox::{
    DeterministicSandbox, SandboxError, SandboxEventKind, SandboxOutcome, SandboxZoneKind,
    SANDBOX_SLEEP_RESOURCE_RECOVERY_BP,
};
use crate::scheduler::{LaneId, MultiRateScheduler};
use crate::self_model::{SelfModel, SelfModelSnapshot, SelfRevisionReason};
use crate::social_mirror::{
    MirrorFaultReason, MirrorReasonCode, SocialMirrorModel, SocialMirrorSnapshot,
};
use crate::somatic::{
    SomaticError, SomaticField, SomaticSnapshot, SomaticState, SOMATIC_DAMAGE_STEP,
    SOMATIC_MAINTENANCE_PRESSURE_STEP, SOMATIC_REPAIR_STEP, SOMATIC_SLEEP_PRESSURE_STEP,
};
use crate::stable_provenance::{
    StableCorrectionChannel, StableDomain, StableGateReason, StablePriorKind,
    StableProvenanceDisposition, StableProvenanceEvent, StableProvenanceHygieneReport,
    StableProvenanceLearningHygiene, StableProvenanceQueueHygiene, StableProvenanceSource,
    StableScopeKind, StableTargetKind, STABLE_PROVENANCE_SCHEMA_VERSION,
};
use crate::world_boundary::{
    decode_world_envelope, WorldBoundary, WorldEnvelopeMeta, WorldInputRequest, WorldObserverRole,
};

#[derive(Debug)]
pub enum WorldEventError {
    Boundary(PortError),
    Bus(PublishError),
}

const M31_HPT_ACUTE_STEP: f64 = 0.02;
const M31_HPT_FATIGUE_STEP: f64 = -0.05;
const M31_HPT_SLEEP_RESTORE_STEP: f64 = 0.1;
const M31_SOCIAL_TRIGGER_STEP: f64 = 0.05;
const M31_HIGH_THREAT_HPT_TRIGGER_BP: u16 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeMemoryPromotionError {
    KindNotEnabled,
    UnknownEnvelope,
    AlreadyTerminal,
    MissingEvidence,
    SnapshotExpired,
    TtlExpired,
    DuplicateExperience,
    InvalidRelation,
    MissingCounterEvidence,
    RollbackTargetMissing,
    RollbackMismatch,
    /// 记忆写入侧判据拒绝（证据/父事件为零、关系键与类型不符或 ID 溢出）。
    /// 上游守卫已覆盖当前生产路径，此处是防御性 fail-closed 出口。
    MemoryWriteRejected(MemoryWriteError),
    /// M48.2：该信封不是进程外适配器来源，不能走进程外提升入口。
    NotOutboundEnvelope,
    /// M48.2：协调器侧表里没有该信封的请求链接（易失，或从未由进程外响应产生）。
    OutboundLinkMissing,
    /// M48.2：账本终态环里已经没有该请求的记录（被挤出或从未结算）。
    OutboundRecordUnavailable,
    /// M48.2：账本记得该请求，但结算处置不是 `Admitted`。
    OutboundRecordNotAdmitted,
    /// M48.2：账本记录的签发指纹与信封指纹不一致。
    OutboundFingerprintMismatch,
    Port(PortError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryPromotionReceipt {
    pub envelope_id: u64,
    pub rollback_id: u64,
    pub memory_id: u32,
    pub provenance_seq: u64,
    pub disposition: L6ProposalDisposition,
}

/// M48.2 origin of one memory promotion attempt. It selects which freshness
/// rule applies and whether dual-fingerprint evidence is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemoryPromotionOrigin {
    /// Produced inside the tick by the synchronous lane.
    InProcess,
    /// Produced by an admitted out-of-process response for `request_id`.
    OutOfProcess {
        request_id: u64,
        issued_fingerprint: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryTerminalReceipt {
    pub envelope_id: u64,
    pub rollback_id: u64,
    pub provenance_seq: u64,
    pub disposition: L6ProposalDisposition,
    pub reason: StableGateReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRollbackReceipt {
    pub envelope_id: u64,
    pub rollback_id: u64,
    pub memory_id: u32,
    pub provenance_seq: u64,
    pub rollback_to_seq: u64,
}

pub const MAX_GROWTH_VIEW_EVIDENCE_REFS: usize = 32;
pub const GROWTH_VIEW_LEARNING_REF: u16 = 1;
pub const GROWTH_VIEW_PROCEDURAL_MEMORY_REF: u16 = 2;
pub const GROWTH_VIEW_OTHER_REF: u16 = 3;
pub const GROWTH_VIEW_SOCIAL_REF: u16 = 4;
pub const GROWTH_VIEW_PROVENANCE_REF: u16 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrowthEvidenceRef {
    pub source_code: u16,
    pub ref_id: u64,
    pub parent_event_id: u32,
    pub evidence_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthRuntimeView {
    pub registry_len: usize,
    pub registry_event_len: usize,
    pub registry_sample_len: usize,
    pub learning_entries: usize,
    pub procedural_memory_records: usize,
    pub other_identities: usize,
    pub social_propositions: usize,
    pub provenance_events: usize,
    pub evidence_refs: Vec<GrowthEvidenceRef>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeSnapshot {
    pub time_ns: u64,
    pub somatic: SomaticSnapshot,
    pub neural: NeuralPlaneSnapshot,
    pub endocrine: EndocrineSnapshot,
    pub hpa: f64,
    pub motivation_pressure: f32,
    pub memory_len: usize,
    pub output_len: usize,
    pub audit_len: usize,
    pub goal_len: usize,
    pub active_goal_len: usize,
    pub goal_transition_len: usize,
    pub drive_total_pressure: u32,
    pub attention_focus_len: usize,
    pub attention_queue_len: usize,
    pub attention_no_progress_cycles: u32,
    pub last_decision_code: u16,
    pub decision_nodes: u64,
    pub decision_truncated: bool,
    pub last_decision_explored: bool,
    pub decision_explorations: u64,
    pub decision_clarifications: u64,
    pub sandbox_zones: Option<[u16; 4]>,
    pub learning_entries: usize,
    pub learning_updates: u64,
    pub learning_progress_bp: u16,
}

pub const DEFAULT_PUMP_BATCH: usize = 1_024;
pub const OVERLOAD_HIGH_WATERMARK_PERCENT: usize = 75;
pub const DEFAULT_GOAL_CAPACITY: usize = 64;
pub const DEFAULT_GOAL_HISTORY_CAPACITY: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickReport {
    pub due_lanes: [Option<LaneId>; 7],
    pub served_lanes: [Option<LaneId>; 7],
    pub lane: Option<LaneId>,
    pub budget: usize,
    pub handled: usize,
    pub queue_len_before: usize,
    pub queue_len_after: usize,
    pub degraded: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeStats {
    pub world_events_injected: u64,
    pub world_events_enqueued: u64,
    pub world_events_dropped: u64,
    pub events_handled: u64,
    pub actions_enqueued: u64,
    pub actions_dropped: u64,
    pub outputs_dropped: u64,
    pub scheduler_ticks: u64,
    pub overload_ticks: u64,
    pub memory_writes: u64,
    pub memory_write_failures: u64,
    pub memory_recalls: u64,
    pub memory_replays: u64,
    pub memory_replay_failures: u64,
    pub memory_restores: u64,
    pub memory_restore_failures: u64,
    pub memory_consolidations: u64,
    pub memory_consolidation_failures: u64,
    pub memory_consolidation_duplicates: u64,
    pub memory_consolidation_batches: u64,
    pub memory_consolidation_batch_failures: u64,
    pub memory_maintenance_journal_failures: u64,
    pub drive_updates: u64,
    pub drive_update_failures: u64,
    pub goal_proposals: u64,
    pub goal_transitions: u64,
    pub goal_restores: u64,
    pub goal_restore_failures: u64,
    pub goal_store_failures: u64,
    pub attention_submitted: u64,
    pub attention_admitted: u64,
    pub attention_preempted: u64,
    pub attention_queued: u64,
    pub attention_degraded: u64,
    pub attention_dropped: u64,
    pub attention_expired: u64,
    pub attention_starvation_promotions: u64,
    pub attention_sleeps: u64,
    pub attention_shelved: u64,
    pub decisions: u64,
    pub decisions_executed: u64,
    pub decisions_waited: u64,
    pub decisions_slept: u64,
    pub decisions_confirmation: u64,
    pub decisions_abandoned: u64,
    pub decisions_dropped: u64,
    pub decision_safety_denied: u64,
    pub decision_ambiguity_denied: u64,
    pub decision_explorations: u64,
    pub decision_clarifications: u64,
    pub decision_nodes: u64,
    pub decision_truncated: u64,
    pub commitment_switches: u64,
    pub sandbox_actions: u64,
    pub sandbox_action_failures: u64,
    pub learning_updates: u64,
    pub learning_duplicates: u64,
    pub learning_store_failures: u64,
    /// 后续动作被已落盘候选阻塞（候选 N 窗口）的次数。
    pub learning_candidate_blocks: u64,
    /// 显式中止阻塞候选并成功解除阻塞的次数。
    pub learning_candidate_aborts: u64,
    /// 候选无法自动处置（已压缩进条目镜像）、需显式重写快照的次数。
    pub learning_candidate_manual_required: u64,
    /// 学习 journal 达硬上界后拒绝追加的次数（fail-closed，不静默丢弃）。
    pub learning_journal_bound_rejections: u64,
    pub self_model_faults: u64,
    pub other_model_faults: u64,
    pub social_mirror_faults: u64,
    /// M44.3：本会话关系模型重建次数（累积）。
    pub other_recovery_rebuilds: u64,
    /// M44.3：最近一次恢复重建出的身份数（快照，非累积）。
    pub other_recovery_restored: u64,
    /// M44.3：最近一次恢复因容量上限未恢复的身份数（快照，非累积）。
    pub other_recovery_evicted: u64,
    /// M44.3：最近一次恢复按重建判据无效的关系记忆条数（快照，非累积）。
    pub other_recovery_invalid_records: u64,
    /// M44.3：最近一次恢复全部 entry 的封闭原因码并集（快照，非累积）。
    pub other_recovery_reason_union: u32,
    /// M44.4：身份 scope 重建边界评估次数（累积）。
    pub identity_scope_boundaries: u64,
    /// M44.4：观察到身份 scope 跳变的边界次数（累积）。
    pub identity_scope_jumps: u64,
    /// M44.4：全部边界的封闭原因码并集（累积按位或）。
    pub identity_scope_reason_union: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeGoalError {
    Drive(DriveError),
    Goal(GoalError),
    Store(PortError),
}

/// 只读视图：盘上已落盘但热账本尚未承认的学习候选（候选 N 窗口）。全部为纯数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingLearningCandidate {
    /// 盘上已落盘、热账本未承认的候选编号。
    pub outcome_id: u64,
    /// 热账本当前已应用的最后编号（恒为 `outcome_id - 1` 或更早）。
    pub ledger_last_outcome_id: u64,
    /// 是否已记录 `Prepared` 处置（没有记录则无法安全中止，需显式重写快照）。
    pub recorded_prepared: bool,
}

impl From<DriveError> for RuntimeGoalError {
    fn from(error: DriveError) -> Self {
        Self::Drive(error)
    }
}

impl From<GoalError> for RuntimeGoalError {
    fn from(error: GoalError) -> Self {
        Self::Goal(error)
    }
}

impl From<PortError> for RuntimeGoalError {
    fn from(error: PortError) -> Self {
        Self::Store(error)
    }
}

#[derive(Debug)]
pub struct Runtime<
    S: MemoryStorePort = InMemoryStore,
    G: GoalStorePort = InMemoryGoalStore,
    L: LearningStorePort = InMemoryLearningStore,
    M: L6ModelPort = PlaceholderL6ModelPort,
> {
    clock: LogicalClock,
    publisher: Publisher,
    subscriber: Subscriber,
    somatic: SomaticState,
    neural: NeuralPlane,
    endocrine: EndocrineState,
    motivation: MotivationState,
    memory: MemoryHistory,
    memory_store: S,
    goals: GoalLedger,
    goal_store: G,
    learning: LearningLedger,
    learning_store: L,
    sandbox: Option<DeterministicSandbox>,
    attention: AttentionManager,
    decision_engine: DecisionEngine,
    committed_goal_id: Option<u64>,
    next_decision_review_ns: u64,
    last_decision_code: u16,
    decision_nodes: u64,
    decision_truncated: bool,
    last_decision_explored: bool,
    audit: AuditRing,
    action_gate: ActionGate,
    world: WorldBoundary,
    /// M46 外部适配器槽；默认 `None`，无适配器时行为与 M45 完全一致。
    adapter: Option<AdapterSlot>,
    progress_witness_generation: u64,
    stats: RuntimeStats,
    next_action_id: u32,
    scheduler: MultiRateScheduler,
    last_learning_progress_bp: u16,
    self_model: SelfModel,
    other_model: OtherModel,
    /// M44.3：最近一次关系恢复差异只读报告（不持久化、不发审计事件）。
    other_recovery: OtherRecoveryReport,
    /// M44.4：最近一次身份 scope 跳变只读报告（不持久化、不发审计事件）。
    identity_scope_jump: IdentityScopeJump,
    social_mirror: SocialMirrorModel,
    l6_model: M,
    l6: L6RuntimeCoordinator,
    promotion_event_seqs: BTreeMap<u64, u64>,
    language: LanguageRuntimeSession,
    growth: GrowthRegistry,
    identity: IdentityOwnershipRegistry,
    identity_narratives: IdentityNarrativeChain,
    identity_migrations: IdentityMigrationLedger,
}

impl Runtime {
    pub fn new(bus_capacity: usize, audit_capacity: usize, memory_capacity: usize) -> Self {
        Runtime::<InMemoryStore, InMemoryGoalStore, InMemoryLearningStore>::with_all_stores(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            InMemoryStore::new(memory_capacity),
            InMemoryGoalStore::new(DEFAULT_GOAL_HISTORY_CAPACITY),
            InMemoryLearningStore::new(),
        )
    }
}

#[allow(private_bounds)]
impl<S: MemoryStorePort + RuntimeStableMemoryPort>
    Runtime<S, InMemoryGoalStore, InMemoryLearningStore>
{
    pub fn with_store(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
    ) -> Self {
        Self::with_stores(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            InMemoryGoalStore::new(DEFAULT_GOAL_HISTORY_CAPACITY),
        )
    }
}

#[allow(private_bounds)]
impl<S: MemoryStorePort + RuntimeStableMemoryPort, G: GoalStorePort>
    Runtime<S, G, InMemoryLearningStore, PlaceholderL6ModelPort>
{
    pub fn with_stores(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
        goal_store: G,
    ) -> Self {
        Self::with_all_stores(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            goal_store,
            InMemoryLearningStore::new(),
        )
    }
}

#[allow(private_bounds)]
impl<S: MemoryStorePort + RuntimeStableMemoryPort, G: GoalStorePort, L: LearningStorePort>
    Runtime<S, G, L, PlaceholderL6ModelPort>
{
    pub fn with_all_stores(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
        goal_store: G,
        learning_store: L,
    ) -> Self {
        let restored_growth = memory_store.runtime_growth_registry().clone();
        let restored_identity = memory_store.runtime_identity_registry().clone();
        let restored_narratives = memory_store.runtime_identity_narratives().clone();
        let restored_migrations = memory_store.runtime_identity_migrations().clone();
        Self::new_with_projections(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            goal_store,
            learning_store,
            restored_growth,
            restored_identity,
            restored_narratives,
            restored_migrations,
        )
    }
}

impl<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort>
    Runtime<S, G, L, PlaceholderL6ModelPort>
{
    pub(crate) fn new_with_growth(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
        goal_store: G,
        learning_store: L,
        growth: GrowthRegistry,
    ) -> Self {
        Self::new_with_projections(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            goal_store,
            learning_store,
            growth,
            IdentityOwnershipRegistry::new(),
            IdentityNarrativeChain::new(),
            IdentityMigrationLedger::new(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_with_projections(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
        goal_store: G,
        learning_store: L,
        growth: GrowthRegistry,
        identity: IdentityOwnershipRegistry,
        identity_narratives: IdentityNarrativeChain,
        identity_migrations: IdentityMigrationLedger,
    ) -> Self {
        let (publisher, subscriber) = bounded_channel(bus_capacity);
        Runtime {
            clock: LogicalClock::new(),
            publisher,
            subscriber,
            somatic: SomaticState::default(),
            neural: NeuralPlane::new(),
            endocrine: EndocrineState::default(),
            motivation: MotivationState::default(),
            memory: MemoryHistory::new(memory_capacity),
            memory_store,
            goals: GoalLedger::new(DEFAULT_GOAL_CAPACITY, DEFAULT_GOAL_HISTORY_CAPACITY),
            goal_store,
            learning: LearningLedger::new(),
            learning_store,
            sandbox: None,
            attention: AttentionManager::default(),
            decision_engine: DecisionEngine::default(),
            committed_goal_id: None,
            next_decision_review_ns: 0,
            last_decision_code: 0,
            decision_nodes: 0,
            decision_truncated: false,
            last_decision_explored: false,
            audit: AuditRing::new(audit_capacity),
            action_gate: ActionGate,
            world: WorldBoundary::new(bus_capacity),
            adapter: None,
            stats: RuntimeStats::default(),
            progress_witness_generation: 0,
            next_action_id: 1,
            scheduler: MultiRateScheduler::default(),
            last_learning_progress_bp: 0,
            self_model: SelfModel::new(),
            other_model: OtherModel::new(),
            other_recovery: OtherRecoveryReport::default(),
            identity_scope_jump: IdentityScopeJump::default(),
            social_mirror: SocialMirrorModel::new(),
            l6_model: PlaceholderL6ModelPort::new(),
            l6: L6RuntimeCoordinator::new(),
            promotion_event_seqs: BTreeMap::new(),
            language: LanguageRuntimeSession::new(),
            growth,
            identity,
            identity_narratives,
            identity_migrations,
        }
    }
}

impl<S: MemoryStorePort>
    Runtime<S, InMemoryGoalStore, InMemoryLearningStore, PlaceholderL6ModelPort>
{
    pub fn with_plain_store(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
    ) -> Self {
        Runtime::new_with_growth(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            InMemoryGoalStore::new(DEFAULT_GOAL_HISTORY_CAPACITY),
            InMemoryLearningStore::new(),
            GrowthRegistry::new(),
        )
    }
}

impl<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort, M: L6ModelPort>
    Runtime<S, G, L, M>
{
    pub fn with_l6_model<M2: L6ModelPort>(self, l6_model: M2) -> Runtime<S, G, L, M2> {
        let Runtime {
            clock,
            publisher,
            subscriber,
            somatic,
            neural,
            endocrine,
            motivation,
            memory,
            memory_store,
            goals,
            goal_store,
            learning,
            learning_store,
            sandbox,
            attention,
            decision_engine,
            committed_goal_id,
            next_decision_review_ns,
            last_decision_code,
            decision_nodes,
            decision_truncated,
            last_decision_explored,
            audit,
            action_gate,
            world,
            progress_witness_generation,
            stats,
            next_action_id,
            scheduler,
            last_learning_progress_bp,
            self_model,
            other_model,
            other_recovery,
            identity_scope_jump,
            social_mirror,
            l6_model: _,
            l6,
            promotion_event_seqs,
            language,
            growth,
            identity,
            identity_narratives,
            identity_migrations,
            adapter,
        } = self;
        Runtime {
            clock,
            publisher,
            subscriber,
            somatic,
            neural,
            endocrine,
            motivation,
            memory,
            memory_store,
            goals,
            goal_store,
            learning,
            learning_store,
            sandbox,
            attention,
            decision_engine,
            committed_goal_id,
            next_decision_review_ns,
            last_decision_code,
            decision_nodes,
            decision_truncated,
            last_decision_explored,
            audit,
            action_gate,
            world,
            progress_witness_generation,
            stats,
            next_action_id,
            scheduler,
            last_learning_progress_bp,
            self_model,
            other_model,
            other_recovery,
            identity_scope_jump,
            social_mirror,
            l6_model,
            l6,
            promotion_event_seqs,
            language,
            growth,
            identity,
            identity_narratives,
            identity_migrations,
            adapter,
        }
    }

    pub fn with_sandbox(mut self, sandbox: DeterministicSandbox) -> Self {
        // 配置时即把 sandbox 四区绝对水位镜像到内存驱动，保证首次 decide 前就看到初始水位；
        // 持久化在首次行动/注入时经账本提交完成。
        let mut drives = self.goals.drives();
        Self::apply_sandbox_mirror(&mut drives, &sandbox);
        *self.goals.drives_mut() = drives;
        self.sandbox = Some(sandbox);
        self
    }

    /// 以 sandbox 四区为权威源镜像驱动：Threat/Uncertainty/Maintenance 取对应区域绝对水位，
    /// Energy = 10_000 - Resource；Commitment 保持不变。
    fn apply_sandbox_mirror(drives: &mut DriveState, sandbox: &DeterministicSandbox) {
        let _ = drives.set(
            DriveKind::Threat,
            sandbox.zone(SandboxZoneKind::Threat).level_bp,
        );
        let _ = drives.set(
            DriveKind::Uncertainty,
            sandbox.zone(SandboxZoneKind::Uncertainty).level_bp,
        );
        let _ = drives.set(
            DriveKind::Maintenance,
            sandbox.zone(SandboxZoneKind::Maintenance).level_bp,
        );
        let energy = 10_000u16.saturating_sub(sandbox.zone(SandboxZoneKind::Resource).level_bp);
        let _ = drives.set(DriveKind::Energy, energy);
    }

    pub fn with_attention_config(mut self, config: AttentionConfig) -> Self {
        self.attention = AttentionManager::new(config);
        self
    }

    pub fn with_decision_policy(mut self, policy: DecisionPolicy) -> Self {
        self.decision_engine = DecisionEngine::new(policy);
        self
    }

    pub fn decision_engine(&self) -> &DecisionEngine {
        &self.decision_engine
    }

    pub fn sandbox(&self) -> Option<&DeterministicSandbox> {
        self.sandbox.as_ref()
    }

    pub fn sandbox_mut(&mut self) -> Option<&mut DeterministicSandbox> {
        self.sandbox.as_mut()
    }

    pub fn learning(&self) -> &LearningLedger {
        &self.learning
    }

    pub fn growth_registry(&self) -> &GrowthRegistry {
        &self.growth
    }

    /// Read-only view of the identity ownership registry. Callers cannot write
    /// through this handle; every identity write goes through the crate-private
    /// narrow gate below.
    pub fn identity_registry(&self) -> &IdentityOwnershipRegistry {
        &self.identity
    }

    /// Read-only view of the numeric autobiography version chain.
    pub fn identity_narratives(&self) -> &IdentityNarrativeChain {
        &self.identity_narratives
    }

    /// Read-only view of the model migration review ledger.
    pub fn identity_migrations(&self) -> &IdentityMigrationLedger {
        &self.identity_migrations
    }

    pub fn self_model_snapshot(&self) -> SelfModelSnapshot {
        self.self_model.snapshot()
    }

    pub fn query_self_model(&mut self, query_key: u64) -> SelfModelSnapshot {
        let snapshot = self.self_model.snapshot();
        let event = self.clock.make_event(
            MODULE_SELF,
            MODULE_AUDIT,
            KIND_SELF_MODEL_QUERIED,
            Payload::new(
                query_key,
                snapshot.revision_version,
                snapshot.active_goal_ids.len() as u64,
                snapshot.experience_refs.len() as u64,
            ),
        );
        self.audit.push(event);
        snapshot
    }

    pub fn other_model_snapshot(&self) -> OtherModelSnapshot {
        self.other_model.snapshot()
    }

    /// M44.3：最近一次关系恢复差异只读报告。纯数值与封闭原因码，不含自然语言原文。
    pub fn other_recovery_report(&self) -> &OtherRecoveryReport {
        &self.other_recovery
    }

    /// M44.4：最近一次身份 scope 跳变只读报告。纯数值与封闭原因码，不含自然语言原文。
    pub fn identity_scope_jump_report(&self) -> &IdentityScopeJump {
        &self.identity_scope_jump
    }

    /// M44.4：按当前交互对象作用域化的关系引用。只有传入「当前 tick 确有该他者事件」的
    /// `relation_key` 时才返回引用；`None`（无当前他者事件）或未知 key 一律返回 `None`
    /// （中性）。不再提供「全局最近他者」，避免历史他者影响与当前对象无关的决策。
    pub fn scoped_other_relationship(
        &self,
        current_other_relation_key: Option<u64>,
    ) -> Option<OtherRelationshipRef> {
        current_other_relation_key
            .and_then(|relation_key| self.other_model.relationship_ref(relation_key))
    }

    pub fn query_other_model(&mut self, query_key: u64) -> OtherModelSnapshot {
        let snapshot = self.other_model.snapshot();
        let event = self.clock.make_event(
            MODULE_OTHER,
            MODULE_AUDIT,
            KIND_OTHER_MODEL_QUERIED,
            Payload::new(
                query_key,
                snapshot.revision_version,
                snapshot.identities.len() as u64,
                snapshot.hypotheses.len() as u64,
            ),
        );
        self.audit.push(event);
        snapshot
    }

    pub fn record_other_counter(
        &mut self,
        observer_id: u16,
        content_token: u64,
        parent_event_id: u32,
    ) -> bool {
        let role = WorldObserverRole::Other.code();
        let evidence_event = self.clock.make_event(
            MODULE_OTHER,
            MODULE_AUDIT,
            KIND_OTHER_MODEL_UPDATED,
            Payload::new(content_token, observer_id as u64, parent_event_id as u64, 0),
        );
        let accepted = self.other_model.record_counter(
            observer_id,
            role,
            u64::from(evidence_event.id),
            parent_event_id,
            evidence_event.time_ns,
            content_token,
            0,
        );
        if accepted {
            let snapshot = self.other_model.snapshot();
            let mut update = self.clock.make_event(
                MODULE_OTHER,
                MODULE_AUDIT,
                KIND_OTHER_MODEL_UPDATED,
                Payload::new(
                    snapshot.revision_version,
                    observer_id as u64,
                    snapshot.identities.len() as u64,
                    snapshot.recent_evidence.len() as u64,
                ),
            );
            if parent_event_id != 0 {
                update = update.with_parent(parent_event_id);
            }
            self.audit.push(update);
            return true;
        }
        self.record_other_fault(
            u64::from(evidence_event.id),
            observer_id as u64,
            parent_event_id,
        );
        false
    }

    pub fn social_mirror_snapshot(&self) -> SocialMirrorSnapshot {
        self.social_mirror.snapshot()
    }

    pub fn query_social_mirror(&mut self, query_key: u64) -> SocialMirrorSnapshot {
        let snapshot = self.social_mirror.snapshot();
        let event = self.clock.make_event(
            MODULE_SELF,
            MODULE_AUDIT,
            KIND_SELF_MIRROR_QUERIED,
            Payload::new(
                query_key,
                u64::from(snapshot.active_count),
                u64::from(snapshot.held_count),
                u64::from(snapshot.conflict_count),
            ),
        );
        self.audit.push(event);
        snapshot
    }

    pub fn record_social_mirror(
        &mut self,
        observer_id: u16,
        area_code: u16,
        target_ref_key: u64,
        content_token: u64,
        direction_bp: i16,
        evidence_id: u64,
        parent_event_id: u32,
    ) -> bool {
        let relation_key =
            (u64::from(observer_id) << 16) | u64::from(WorldObserverRole::Other.code());
        let Some(relationship) = self.other_model.relationship_ref(relation_key) else {
            self.social_mirror
                .note_fault(MirrorFaultReason::MissingRelationship);
            self.record_social_mirror_fault(
                evidence_id,
                observer_id,
                parent_event_id,
                MirrorFaultReason::MissingRelationship,
            );
            return false;
        };
        let other_snapshot = self.other_model.snapshot();
        let fact_continuity = self
            .self_model
            .snapshot()
            .continuity_version
            .max(other_snapshot.continuity_version);
        let recorded = self.social_mirror.record_proposition(
            observer_id,
            area_code,
            target_ref_key,
            content_token,
            direction_bp,
            evidence_id,
            parent_event_id,
            self.clock.now_ns(),
            fact_continuity,
            &other_snapshot,
            relationship,
        );
        if let Err(reason) = recorded {
            self.record_social_mirror_fault(evidence_id, observer_id, parent_event_id, reason);
            return false;
        }
        if recorded.is_ok() {
            let reason_code = self
                .social_mirror
                .snapshot()
                .propositions
                .iter()
                .find(|proposition| {
                    proposition.area_code == area_code
                        && proposition.target_ref_key == target_ref_key
                })
                .map_or(0, |proposition| proposition.reason_code);
            self.push_social_mirror_update(
                relation_key,
                area_code,
                reason_code,
                evidence_id,
                parent_event_id,
            );
            return true;
        }
        false
    }

    pub fn rollback_social_mirror(
        &mut self,
        target_proposition_id: u64,
        evidence_id: u64,
        parent_event_id: u32,
    ) -> bool {
        let fact_continuity = self
            .self_model
            .snapshot()
            .continuity_version
            .max(self.other_model.snapshot().continuity_version);
        let rolled_back = self.social_mirror.rollback_proposition(
            target_proposition_id,
            evidence_id,
            parent_event_id,
            self.clock.now_ns(),
            fact_continuity,
        );
        if let Err(reason) = rolled_back {
            self.record_social_mirror_fault(evidence_id, 0, parent_event_id, reason);
            return false;
        }
        if rolled_back.is_ok() {
            let snapshot = self.social_mirror.snapshot();
            let Some(proposition) = snapshot.recent_revisions.iter().rev().find(|proposition| {
                proposition.reason_code == MirrorReasonCode::Rollback.code()
                    && proposition.evidence_id == evidence_id
                    && proposition.parent_event_id == parent_event_id
            }) else {
                self.record_social_mirror_fault(
                    evidence_id,
                    0,
                    parent_event_id,
                    MirrorFaultReason::UnknownProposition,
                );
                return false;
            };
            let relation_key = proposition.source.relation_key;
            let area_code = proposition.area_code;
            let reason_code = proposition.reason_code;
            self.push_social_mirror_update(
                relation_key,
                area_code,
                reason_code,
                evidence_id,
                parent_event_id,
            );
            return true;
        }
        false
    }

    /// Restores the learning ledger from the durable store. Returns the
    /// number of recovered entries.
    pub fn restore_learning(&mut self) -> Result<usize, PortError> {
        let snapshot = match self.learning_store.load_learning() {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Ok(0),
            Err(error) => {
                self.stats.learning_store_failures += 1;
                self.record_learning_fault(error, 0);
                return Err(error);
            }
        };
        match self.learning.restore(snapshot) {
            Ok(entries) => {
                let event = self.clock.make_event(
                    MODULE_LEARNING,
                    MODULE_AUDIT,
                    KIND_LEARNING_UPDATED,
                    Payload::new(entries as u64, self.learning.last_outcome_id(), 0, 0),
                );
                self.audit.push(event);
                Ok(entries)
            }
            Err(_) => {
                self.stats.learning_store_failures += 1;
                let error = PortError::Corrupted;
                self.record_learning_fault(error, 0);
                Err(error)
            }
        }
    }

    /// Injects a bounded zone event into the sandbox and audits it. Returns the
    /// sandbox evidence token, or `0` when no sandbox is configured or the durable
    /// ledger commit fails (the sandbox candidate is rolled back and nothing advances).
    pub fn inject_sandbox_event(&mut self, kind: SandboxEventKind, amount_bp: u16) -> u64 {
        let Some(original) = self.sandbox else {
            return 0;
        };
        let mut candidate = original;
        let evidence = candidate.inject_event(kind, amount_bp, self.clock.now_ns());
        self.commit_sandbox_zone_event(candidate, kind, amount_bp, evidence, false)
    }

    fn recover_sandbox_resource_during_sleep(&mut self) -> u64 {
        let Some(original) = self.sandbox else {
            return 0;
        };
        let mut candidate = original;
        let evidence = candidate.recover_resource_during_sleep(self.clock.now_ns());
        self.commit_sandbox_zone_event(
            candidate,
            SandboxEventKind::Resource,
            SANDBOX_SLEEP_RESOURCE_RECOVERY_BP,
            evidence,
            true,
        )
    }

    fn commit_sandbox_zone_event(
        &mut self,
        candidate: DeterministicSandbox,
        kind: SandboxEventKind,
        amount_bp: u16,
        evidence: u64,
        internal_recovery: bool,
    ) -> u64 {
        // 副本账本按新沙箱水位镜像，一次 `replace_goal_snapshot` 原子提交；失败时真实
        // 账本与 sandbox 候选都不落地，记 goal store fault 并返回 0。
        let mut staged = self.goals.clone();
        let mut mirrored = staged.drives();
        Self::apply_sandbox_mirror(&mut mirrored, &candidate);
        *staged.drives_mut() = mirrored;
        let snapshot = staged.snapshot();
        if let Err(error) = self.goal_store.replace_goal_snapshot(&snapshot) {
            self.stats.goal_store_failures += 1;
            self.stats.drive_update_failures += 1;
            self.record_goal_fault(error, 0, kind.code() as u64);
            return 0;
        }
        self.goals = staged;
        self.stats.drive_updates += 1;
        *self.sandbox.as_mut().expect("sandbox present") = candidate;

        let event = self.clock.make_event(
            MODULE_SANDBOX,
            MODULE_NEURAL,
            KIND_SANDBOX_EVENT,
            Payload::new(
                kind.code() as u64,
                amount_bp as u64,
                evidence,
                internal_recovery as u64,
            ),
        );
        self.audit.push(event);
        evidence
    }

    pub fn publisher(&self) -> Publisher {
        self.publisher.clone()
    }

    pub fn clock(&self) -> &LogicalClock {
        &self.clock
    }

    pub fn audit(&self) -> &AuditRing {
        &self.audit
    }

    pub fn neural_plane(&self) -> &NeuralPlane {
        &self.neural
    }

    pub fn neural_plane_mut(&mut self) -> &mut NeuralPlane {
        &mut self.neural
    }

    pub fn subscribe_neural(&mut self, kind: u16) -> Result<u32, PortError> {
        self.neural.subscribe(kind)
    }

    pub fn publish_neural(
        &mut self,
        signal: NeuralSignal,
    ) -> Result<NeuralDeliveryReport, PortError> {
        let report = self.neural.publish(signal)?;
        for fault in &report.faults {
            let event = self.clock.make_event(
                MODULE_NEURAL,
                MODULE_AUDIT,
                KIND_NEURAL_HANDLER_FAULT,
                Payload::new(
                    u64::from(fault.subscriber_id),
                    u64::from(fault.event_kind),
                    fault.reason as u64,
                    u64::from(signal.source),
                ),
            );
            self.audit.push(event);
        }
        Ok(report)
    }

    pub fn outputs(&self) -> impl Iterator<Item = &Event> {
        self.world.outputs()
    }

    pub fn drain_outputs(&mut self) -> impl Iterator<Item = Event> {
        self.world.drain_outputs().into_iter()
    }

    pub fn output_capacity(&self) -> usize {
        self.world.output_capacity()
    }

    /// M46：挂载外部适配器并授予允许产生外部效果的动作种类。
    ///
    /// 不挂载时（默认）行为与 M45 完全一致：动作事件不携带权限位、不产生适配器审计事件。
    pub fn attach_world_adapter(&mut self, adapter: Box<dyn WorldAdapter>, grant: ActionGrant) {
        self.adapter = Some(AdapterSlot::new(adapter, grant));
    }

    pub fn has_world_adapter(&self) -> bool {
        self.adapter.is_some()
    }

    pub fn adapter_counters(&self) -> Option<AdapterCounters> {
        self.adapter.as_ref().map(AdapterSlot::counters)
    }

    /// M46 感知侧：取一帧外部感知，校验通过才注入内部世界队列。
    ///
    /// 校验失败、适配器报错或内部边界拒绝都只计数与审计，不触碰内部账本、
    /// 不消耗事件 ID（外部观测时间戳只写进审计 payload）。
    pub fn pump_adapter(&mut self) -> AdapterPumpReport {
        let mut report = AdapterPumpReport::default();
        let perceived = match self.adapter.as_mut() {
            Some(slot) => slot.perceive(),
            None => return report,
        };
        let percept = match perceived {
            Ok(Some(percept)) => percept,
            Ok(None) => return report,
            Err(error) => {
                report.faults = 1;
                self.record_adapter_fault(1, u64::from(error.code()), 0);
                return report;
            }
        };
        let request = match validate_percept(&percept) {
            Ok(request) => request,
            Err(rejection) => {
                report.rejected = 1;
                if let Some(slot) = self.adapter.as_mut() {
                    slot.note_percept_rejected();
                }
                self.record_adapter_fault(1, u64::from(rejection.code()), percept.observed_ns);
                return report;
            }
        };
        match self.world.inject(&mut self.clock, request) {
            Ok(event) => {
                report.accepted = 1;
                if let Some(slot) = self.adapter.as_mut() {
                    slot.note_percept_accepted();
                }
                let audit = self.clock.make_event(
                    MODULE_WORLD,
                    MODULE_AUDIT,
                    KIND_ADAPTER_PERCEPT,
                    Payload::new(percept.observed_ns, percept.content, u64::from(event.id), 0),
                );
                self.audit.push(audit);
            }
            Err(error) => {
                report.boundary_rejections = 1;
                if let Some(slot) = self.adapter.as_mut() {
                    slot.note_boundary_rejection();
                }
                let code = if error == PortError::Capacity {
                    101
                } else {
                    102
                };
                self.record_adapter_fault(1, code, percept.observed_ns);
            }
        }
        report
    }

    /// 动作是否被部署侧授予外部效果（无适配器时恒为 `Internal`）。
    fn external_permission_for(&self, kind_code: u16) -> ActionPermission {
        match &self.adapter {
            Some(slot) if slot.grants(kind_code) => ActionPermission::External,
            _ => ActionPermission::Internal,
        }
    }

    /// M46 外部闸门：动作声明外部效果时，先过三闸并转发给适配器。
    ///
    /// 失败一律返回 `false`，调用方据此**不执行内部提交**（不跑沙箱、不写学习样本、
    /// 不推进目标）。无适配器时只拒绝伪造的外部权限声明。
    fn authorize_external_action(&mut self, event: Event) -> bool {
        let word0 = event.payload.word(0);
        let candidate_id = u64::from(decode_candidate_id(word0));
        match decode_action_permission(word0) {
            Some(ActionPermission::Internal) => return true,
            Some(ActionPermission::External) => {}
            None => {
                self.stats.sandbox_action_failures += 1;
                self.record_adapter_fault(2, 1, candidate_id);
                return false;
            }
        }
        let gate = self.action_gate;
        let forwarded = match self.adapter.as_mut() {
            Some(slot) => Some(slot.authorize_and_forward(&event, gate)),
            None => None,
        };
        match forwarded {
            Some(Ok(receipt)) => {
                let audit = self.clock.make_event(
                    MODULE_ACTION,
                    MODULE_AUDIT,
                    KIND_ADAPTER_ACTION,
                    Payload::new(
                        word0,
                        receipt.evidence,
                        event.payload.word(2),
                        u64::from(receipt.delivered),
                    ),
                );
                self.audit.push(audit);
                true
            }
            Some(Err(denial)) => {
                self.stats.sandbox_action_failures += 1;
                self.record_adapter_fault(
                    2,
                    u64::from(denial.code()),
                    (u64::from(denial.detail()) << 32) | candidate_id,
                );
                false
            }
            None => {
                self.stats.sandbox_action_failures += 1;
                self.record_adapter_fault(2, 2, candidate_id);
                false
            }
        }
    }

    /// 适配器故障/拒绝审计：`direction` 1 = 感知、2 = 行动。
    fn record_adapter_fault(&mut self, direction: u64, code: u64, detail: u64) {
        let event = self.clock.make_event(
            MODULE_WORLD,
            MODULE_AUDIT,
            KIND_ADAPTER_FAULT,
            Payload::new(direction, code, detail, 0),
        );
        self.audit.push(event);
    }

    pub fn stats(&self) -> RuntimeStats {
        self.stats
    }

    pub fn l6_model_status(&self) -> L6ModelStatus {
        self.l6_model.status()
    }

    /// M48.1 read-only counters of the deferred out-of-process ledger.
    pub fn l6_outbound_stats(&self) -> L6OutboundStats {
        self.l6.outbound_stats()
    }

    /// M48.1 number of requests currently outstanding out-of-process.
    pub fn l6_outbound_pending_len(&self) -> usize {
        self.l6.outbound_ledger().pending_len()
    }

    /// M48.1 settled disposition of one out-of-process request id, if the
    /// bounded terminal ring still remembers it. Read-only observability.
    pub fn l6_outbound_terminal_disposition(
        &self,
        request_id: u64,
    ) -> Option<L6OutboundDisposition> {
        self.l6
            .outbound_ledger()
            .terminal_disposition_of(request_id)
    }

    /// M48.1 session handshake: the host process declares the nonce that
    /// scopes its request ids. Ids already issued keep their original value.
    ///
    /// M48.2 keeps this low-level setter for tests and low-level hosts. A real
    /// host must go through [`Runtime::begin_l6_outbound_session`], which also
    /// checks the protocol version, the model version and outstanding requests.
    pub fn set_l6_outbound_session_nonce(&mut self, session_nonce: u64) {
        self.l6
            .outbound_ledger_mut()
            .set_session_nonce(session_nonce);
    }

    /// M48.2 audited session handshake. Fixed order: protocol version, nonce,
    /// model version, outstanding requests. Only `Accepted` binds the nonce
    /// and the expected model version; every refusal is an observation and
    /// leaves the ledger untouched apart from its rejection counter.
    pub fn begin_l6_outbound_session(
        &mut self,
        protocol_version: u16,
        model_version: u64,
        session_nonce: u64,
    ) -> L6OutboundSessionOutcome {
        self.l6
            .outbound_begin_session(protocol_version, model_version, session_nonce)
    }

    /// M48.2 expected model version bound by the last accepted handshake.
    /// `0` means unbound, and issuance falls back to the port's own version.
    pub fn l6_outbound_session_model_version(&self) -> u64 {
        self.l6.outbound_session_model_version()
    }

    /// M48.2 read-only host health derived from the ledger counters. Calling
    /// it changes nothing and drives no circuit.
    pub fn l6_outbound_host_health(&self) -> L6OutboundHostHealth {
        self.l6.outbound_host_health()
    }

    /// M48.5 declare how many requests the out-of-process host can serve at
    /// once. The value is clamped to `[1, L6_MAX_PENDING_REQUESTS]` and is
    /// returned clamped, so a declaration can only narrow issuance and can
    /// never widen it past the frozen M48.1 bound.
    ///
    /// A host that serves one request at a time — the usual case for a local
    /// model — must declare `1`. Leaving it undeclared keeps the frozen M48.1
    /// behaviour and is reported as undeclared, which is not a safe state for
    /// a real host.
    pub fn set_l6_outbound_host_concurrency(&mut self, concurrency: usize) -> usize {
        self.l6.outbound_set_host_concurrency(concurrency)
    }

    /// M48.5 what the host declared, or `None` when nothing was declared.
    pub fn l6_outbound_host_concurrency(&self) -> Option<usize> {
        self.l6.outbound_host_concurrency()
    }

    /// M48.5 effective pending bound: the frozen constant unless the host
    /// declared a smaller concurrency.
    pub fn l6_outbound_pending_cap(&self) -> usize {
        self.l6.outbound_pending_cap()
    }

    /// M48.5 declare a ceiling on cumulative issued requests for this volatile
    /// ledger. Once the ceiling is reached, issuance stops and only the
    /// `budget_rejections` counter moves: no request is created, `submit` is
    /// not called, no decision changes and nothing is retried.
    ///
    /// The ledger is volatile, so this is a per-process session budget. Token
    /// level cost control belongs to the host, which is the only side that
    /// knows what a request costs.
    pub fn set_l6_outbound_max_issued_requests(&mut self, ceiling: u64) -> u64 {
        self.l6.outbound_set_max_issued_requests(ceiling)
    }

    /// M48.5 the declared ceiling, or `None` when nothing was declared.
    pub fn l6_outbound_max_issued_requests(&self) -> Option<u64> {
        self.l6.outbound_max_issued_requests()
    }

    /// M48.4.0 active host probe. The port is injected by the caller, exactly
    /// like a lane invocation: the runtime never owns an out-of-process handle.
    ///
    /// A probe only answers whether the host answers right now. It moves
    /// nothing but its own counters: no pending budget, no terminal record, no
    /// envelope, no audit event, no stable state, no circuit, no health state
    /// and no issuance. Without a bound session the host is never called and
    /// the outcome is `NotBound`.
    pub fn probe_l6_outbound_host(
        &mut self,
        port: &mut dyn L6OutboundModelPort,
        now_tick: u64,
    ) -> L6OutboundPingOutcome {
        self.l6.outbound_probe_host(port, now_tick)
    }

    pub fn l6_stats(&self) -> L6RuntimeStats {
        self.l6.stats()
    }

    pub fn l6_circuit_state(&self) -> L6CircuitState {
        self.l6.circuit_state()
    }

    pub fn l6_proposal_queue(&self) -> &crate::l6_proposal::BoundedL6ProposalQueue {
        self.l6.queue()
    }
}

#[allow(private_bounds, dead_code)]
impl<
        S: MemoryStorePort + RuntimeStableMemoryPort,
        G: GoalStorePort,
        L: LearningStorePort,
        M: L6ModelPort,
    > Runtime<S, G, L, M>
{
    fn commit_growth<T>(
        &mut self,
        mutate: impl FnOnce(&mut GrowthRegistry) -> Result<T, GrowthRegistryError>,
    ) -> Result<T, GrowthRegistryError> {
        let snapshot = self.growth.clone();
        let result = mutate(&mut self.growth);
        match result {
            Ok(value) => match self
                .memory_store
                .replace_runtime_growth_registry(&self.growth)
            {
                Ok(()) => Ok(value),
                Err(_) => {
                    self.growth = snapshot;
                    Err(GrowthRegistryError::PersistenceFailed)
                }
            },
            Err(error) => Err(error),
        }
    }

    pub(crate) fn register_growth_candidate(
        &mut self,
        request: CapabilityRegistrationRequest,
    ) -> Result<GrowthCapabilityEntry, GrowthRegistryError> {
        self.commit_growth(|growth| growth.register_capability(request))
    }

    /// Authoritative identity write gate. The registry, the narrative chain and
    /// the migration ledger move as one projection: a domain error or a storage
    /// failure restores the whole snapshot, so a rejected write can never leave
    /// a half-applied identity state behind.
    fn commit_identity<T>(
        &mut self,
        mutate: impl FnOnce(
            &mut IdentityOwnershipRegistry,
            &mut IdentityNarrativeChain,
            &mut IdentityMigrationLedger,
        ) -> Result<T, IdentityRegistryError>,
    ) -> Result<T, IdentityRegistryError> {
        let snapshot = (
            self.identity.clone(),
            self.identity_narratives.clone(),
            self.identity_migrations.clone(),
        );
        let result = mutate(
            &mut self.identity,
            &mut self.identity_narratives,
            &mut self.identity_migrations,
        );
        match result {
            Ok(value) => match self.memory_store.replace_runtime_identity_projection(
                &self.identity,
                &self.identity_narratives,
                &self.identity_migrations,
            ) {
                Ok(()) => Ok(value),
                Err(_) => {
                    self.identity = snapshot.0;
                    self.identity_narratives = snapshot.1;
                    self.identity_migrations = snapshot.2;
                    Err(IdentityRegistryError::PersistenceFailed)
                }
            },
            Err(error) => {
                self.identity = snapshot.0;
                self.identity_narratives = snapshot.1;
                self.identity_migrations = snapshot.2;
                Err(error)
            }
        }
    }

    pub(crate) fn register_identity_value(
        &mut self,
        request: IdentityValueRegistrationRequest,
    ) -> Result<IdentityValueRecord, IdentityRegistryError> {
        self.commit_identity(|registry, _, _| registry.register_value(request))
    }

    pub(crate) fn apply_identity_transition(
        &mut self,
        request: IdentityTransitionRequest,
    ) -> Result<IdentityOwnershipEvent, IdentityRegistryError> {
        self.commit_identity(|registry, _, _| registry.apply_transition(request))
    }

    pub(crate) fn open_identity_conflict(
        &mut self,
        request: IdentityConflictOpenRequest,
    ) -> Result<IdentityConflict, IdentityRegistryError> {
        self.commit_identity(|registry, _, _| registry.open_conflict(request))
    }

    pub(crate) fn resolve_identity_conflict(
        &mut self,
        request: IdentityConflictResolveRequest,
    ) -> Result<IdentityConflict, IdentityRegistryError> {
        self.commit_identity(|registry, _, _| registry.resolve_conflict(request))
    }

    pub(crate) fn append_identity_narrative(
        &mut self,
        request: IdentityNarrativeRequest,
    ) -> Result<IdentityNarrativeVersion, IdentityRegistryError> {
        self.commit_identity(|registry, narratives, _| narratives.append(registry, request))
    }

    pub(crate) fn open_identity_migration_review(
        &mut self,
        request: ModelMigrationReviewRequest,
    ) -> Result<ModelMigrationReview, IdentityRegistryError> {
        self.commit_identity(|registry, narratives, migrations| {
            migrations.open_review(registry, narratives, request)
        })
    }

    pub(crate) fn resolve_identity_migration_review(
        &mut self,
        request: ModelMigrationResolveRequest,
    ) -> Result<ModelMigrationReview, IdentityRegistryError> {
        self.commit_identity(|registry, _, migrations| migrations.resolve_review(registry, request))
    }

    pub(crate) fn add_growth_observation(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        request: GrowthObservationRequest,
    ) -> Result<GrowthObservationSample, GrowthRegistryError> {
        self.commit_growth(|growth| growth.add_observation(domain, capability_token, request))
    }

    pub(crate) fn collect_growth_evidence(
        &mut self,
        event_seq: u64,
        evidence_refs: Vec<u64>,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.collect_evidence(event_seq, evidence_refs, at_ns))
    }

    pub(crate) fn begin_growth_validation(
        &mut self,
        event_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.begin_validation(event_seq, at_ns))
    }

    pub(crate) fn accept_growth_correction(
        &mut self,
        event_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.accept_correction(event_seq, at_ns))
    }

    pub(crate) fn propose_growth_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        request: GrowthCorrectionProposalRequest,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.propose_correction(domain, capability_token, request))
    }

    pub(crate) fn counter_growth_correction(
        &mut self,
        event_seq: u64,
        evidence_refs: Vec<u64>,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.counter_correction(event_seq, evidence_refs, at_ns))
    }

    pub(crate) fn rollback_growth_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        base_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| {
            growth.rollback_correction(domain, capability_token, base_seq, at_ns)
        })
    }

    pub(crate) fn hold_growth_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.hold_correction(domain, capability_token, at_ns))
    }

    pub(crate) fn reject_growth_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.reject_correction(domain, capability_token, at_ns))
    }

    pub(crate) fn expire_growth_entry(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.commit_growth(|growth| growth.expire_entry(domain, capability_token, at_ns))
    }

    pub fn memory_provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.memory_store.runtime_provenance_events()
    }

    pub fn growth_view(&self) -> GrowthRuntimeView {
        let learning_snapshot = self.learning.snapshot();
        let procedural: Vec<&MemoryRecord> = self
            .memory
            .replay(0)
            .filter(|record| record.kind == MemoryKind::Procedural)
            .collect();
        let other_snapshot = self.other_model.snapshot();
        let social_snapshot = self.social_mirror.snapshot();
        let provenance_events = self.memory_provenance_events();

        let mut evidence_refs = Vec::new();
        let mut push_ref =
            |source_code: u16, ref_id: u64, parent_event_id: u32, evidence_id: u64| {
                if evidence_refs.len() < MAX_GROWTH_VIEW_EVIDENCE_REFS {
                    evidence_refs.push(GrowthEvidenceRef {
                        source_code,
                        ref_id,
                        parent_event_id,
                        evidence_id,
                    });
                }
            };

        for entry in &learning_snapshot.entries {
            push_ref(GROWTH_VIEW_LEARNING_REF, u64::from(entry.key), 0, 0);
        }
        for record in &procedural {
            push_ref(
                GROWTH_VIEW_PROCEDURAL_MEMORY_REF,
                u64::from(record.id),
                record.parent_event_id,
                record.evidence_id,
            );
        }
        for identity in &other_snapshot.identities {
            push_ref(
                GROWTH_VIEW_OTHER_REF,
                identity.relation_key,
                identity.last_parent_event_id,
                identity.last_evidence_id,
            );
        }
        for proposition in &social_snapshot.propositions {
            push_ref(
                GROWTH_VIEW_SOCIAL_REF,
                proposition.proposition_id,
                proposition.parent_event_id,
                proposition.evidence_id,
            );
        }
        for event in &provenance_events {
            push_ref(
                GROWTH_VIEW_PROVENANCE_REF,
                event.target_id,
                event.parent_event_id,
                event.primary_evidence_id,
            );
        }

        GrowthRuntimeView {
            registry_len: self.growth.len(),
            registry_event_len: self.growth.event_len(),
            registry_sample_len: self.growth.sample_len(),
            learning_entries: learning_snapshot.entries.len(),
            procedural_memory_records: procedural.len(),
            other_identities: other_snapshot.identities.len(),
            social_propositions: social_snapshot.propositions.len(),
            provenance_events: provenance_events.len(),
            evidence_refs,
        }
    }

    pub fn stable_provenance_hygiene_report(&self) -> StableProvenanceHygieneReport {
        let events = self.memory_store.runtime_provenance_events();
        let mut report = StableProvenanceHygieneReport::from_events(&events);
        let queue = self.l6.queue();
        let mut queue_hygiene = StableProvenanceQueueHygiene {
            capacity: crate::l6_proposal::L6_MAX_PROPOSALS as u64,
            terminal_audit_capacity: crate::l6_proposal::L6_MAX_TERMINAL_AUDIT as u64,
            current_len: queue.len() as u64,
            active_len: queue.active_len() as u64,
            terminal_len: queue.len().saturating_sub(queue.active_len()) as u64,
            ..StableProvenanceQueueHygiene::default()
        };
        for envelope in queue.iter_ordered() {
            match envelope.disposition {
                L6ProposalDisposition::Pending => queue_hygiene.pending += 1,
                L6ProposalDisposition::Held => queue_hygiene.held += 1,
                L6ProposalDisposition::Rejected => queue_hygiene.rejected += 1,
                L6ProposalDisposition::Expired => queue_hygiene.expired += 1,
                L6ProposalDisposition::Countered => queue_hygiene.countered += 1,
                L6ProposalDisposition::RolledBack => queue_hygiene.rolled_back += 1,
                L6ProposalDisposition::Accepted => queue_hygiene.accepted += 1,
            }
        }

        let snapshot = self.learning.snapshot();
        let mut learning_hygiene = StableProvenanceLearningHygiene {
            entries: snapshot.entries.len() as u64,
            updates: snapshot.updates_count,
            duplicates: self.stats.learning_duplicates,
            ..StableProvenanceLearningHygiene::default()
        };
        for entry in &snapshot.entries {
            learning_hygiene.attempts = learning_hygiene
                .attempts
                .saturating_add(u64::from(entry.attempts));
            learning_hygiene.fast_error_sum_bp = learning_hygiene
                .fast_error_sum_bp
                .saturating_add(u64::from(entry.fast_error_bp));
            learning_hygiene.fast_error_sample_count =
                learning_hygiene.fast_error_sample_count.saturating_add(1);
            learning_hygiene.slow_error_sum_bp = learning_hygiene
                .slow_error_sum_bp
                .saturating_add(u64::from(entry.slow_error_bp));
            learning_hygiene.slow_error_sample_count =
                learning_hygiene.slow_error_sample_count.saturating_add(1);
        }

        let stored_memory_ids: std::collections::BTreeSet<u32> =
            self.memory.replay(0).map(|record| record.id).collect();
        for event in &events {
            if event.disposition == StableProvenanceDisposition::Accepted
                && event.target_kind == StableTargetKind::Memory
                && u32::try_from(event.target_id)
                    .map(|id| !stored_memory_ids.contains(&id))
                    .unwrap_or(true)
            {
                report.orphan_journal_events = report.orphan_journal_events.saturating_add(1);
            }
        }
        let rollback_tombstones = self.memory.rollback_tombstones().count() as u64;
        report.apply_runtime_observations(
            queue_hygiene,
            learning_hygiene,
            self.stats.memory_restore_failures,
            rollback_tombstones,
        );
        report
    }

    pub fn promote_memory_proposal(
        &mut self,
        envelope_id: u64,
        now_ns: u64,
    ) -> Result<MemoryPromotionReceipt, RuntimeMemoryPromotionError> {
        self.promote_memory_envelope(envelope_id, now_ns, MemoryPromotionOrigin::InProcess)
    }

    /// M48.2 promotion entry for a candidate produced by an admitted
    /// out-of-process response.
    ///
    /// Every gate of the synchronous path still applies, in the same order,
    /// except one: the candidate no longer has to match the *current* state.
    /// In its place the issued fingerprint must still be verifiable in the
    /// bounded ledger, and the promotion records both fingerprints as audit
    /// evidence. Nothing else is relaxed.
    pub fn promote_outbound_memory_proposal(
        &mut self,
        envelope_id: u64,
        now_ns: u64,
    ) -> Result<MemoryPromotionReceipt, RuntimeMemoryPromotionError> {
        let envelope = self
            .l6
            .queue()
            .get(envelope_id)
            .cloned()
            .ok_or(RuntimeMemoryPromotionError::UnknownEnvelope)?;
        if envelope.source != L6ProposalSourceCategory::OutOfProcessAdapter {
            return Err(RuntimeMemoryPromotionError::NotOutboundEnvelope);
        }
        let request_id = self
            .l6
            .outbound_request_of_envelope(envelope_id)
            .ok_or(RuntimeMemoryPromotionError::OutboundLinkMissing)?;
        let record = self
            .l6
            .outbound_terminal_record(request_id)
            .ok_or(RuntimeMemoryPromotionError::OutboundRecordUnavailable)?;
        if record.disposition != L6OutboundDisposition::Admitted {
            return Err(RuntimeMemoryPromotionError::OutboundRecordNotAdmitted);
        }
        if record.snapshot_fingerprint != envelope.input_snapshot_fingerprint {
            return Err(RuntimeMemoryPromotionError::OutboundFingerprintMismatch);
        }
        self.promote_memory_envelope(
            envelope_id,
            now_ns,
            MemoryPromotionOrigin::OutOfProcess {
                request_id,
                issued_fingerprint: record.snapshot_fingerprint,
            },
        )
    }

    fn promote_memory_envelope(
        &mut self,
        envelope_id: u64,
        now_ns: u64,
        origin: MemoryPromotionOrigin,
    ) -> Result<MemoryPromotionReceipt, RuntimeMemoryPromotionError> {
        let envelope = self
            .l6
            .queue()
            .get(envelope_id)
            .cloned()
            .ok_or(RuntimeMemoryPromotionError::UnknownEnvelope)?;
        let (kind, content_token, strength_bp, relation_key) = Self::memory_payload(&envelope)?;
        match origin {
            MemoryPromotionOrigin::InProcess => self.validate_memory_envelope(&envelope, now_ns)?,
            MemoryPromotionOrigin::OutOfProcess { .. } => {
                self.validate_memory_envelope_with_freshness(&envelope, now_ns, false)?
            }
        }
        // M48.2 evidence is captured before anything is written, so it is the
        // state at the moment the promotion was decided and can be recomputed
        // independently by an auditor.
        let outbound_evidence = match origin {
            MemoryPromotionOrigin::InProcess => None,
            MemoryPromotionOrigin::OutOfProcess {
                request_id,
                issued_fingerprint,
            } => Some((
                request_id,
                issued_fingerprint,
                self.current_l6_snapshot_fingerprint(now_ns),
            )),
        };
        if envelope.disposition != L6ProposalDisposition::Pending {
            return Err(RuntimeMemoryPromotionError::AlreadyTerminal);
        }
        if self.memory.contains_content(content_token) {
            let event = self.record_memory_terminal_event(
                &envelope,
                kind,
                StableProvenanceDisposition::Rejected,
                StableGateReason::DuplicateExperience,
                envelope.evidence_refs.clone(),
                0,
                0,
            )?;
            self.l6
                .reject_memory_for_runtime(envelope_id)
                .map_err(Self::map_proposal_error)?;
            self.promotion_event_seqs.insert(envelope_id, event.seq);
            self.record_promotion_audit(
                &envelope,
                event.disposition,
                event.reason_code,
                event.target_id,
            );
            return Err(RuntimeMemoryPromotionError::DuplicateExperience);
        }

        let request = MemoryWriteRequest {
            time_ns: now_ns,
            kind,
            content: content_token,
            strength_bp,
            evidence_id: envelope.evidence_refs[0],
            parent_event_id: envelope.parent_event_id,
            relation_key,
        };
        let record = self
            .memory
            .write(request)
            .map_err(RuntimeMemoryPromotionError::MemoryWriteRejected)?;
        let mut event = self.build_provenance_event(
            &envelope,
            kind,
            StableProvenanceDisposition::Accepted,
            StableGateReason::None,
            envelope.evidence_refs.clone(),
            StableCorrectionChannel::RuntimeNative,
        );
        event.created_at_ns = now_ns;
        event.target_kind = StableTargetKind::Memory;
        event.target_id = u64::from(record.id);
        let stored = match self
            .memory_store
            .record_runtime_memory_event(Some(record), event)
        {
            Ok(event) => event,
            Err(error) => {
                self.memory.mark_rolled_back(record.id);
                return Err(RuntimeMemoryPromotionError::Port(error));
            }
        };
        self.l6
            .accept_memory_for_runtime(envelope_id)
            .map_err(Self::map_proposal_error)?;
        self.promotion_event_seqs.insert(envelope_id, stored.seq);
        self.stats.memory_writes = self.stats.memory_writes.saturating_add(1);
        self.record_promotion_audit(
            &envelope,
            stored.disposition,
            stored.reason_code,
            stored.target_id,
        );
        if let Some((request_id, issued_fingerprint, promotion_fingerprint)) = outbound_evidence {
            self.record_outbound_promotion_audit(
                envelope_id,
                request_id,
                issued_fingerprint,
                promotion_fingerprint,
            );
        }
        self.rebuild_self_model();
        self.rebuild_other_model();
        self.rebuild_social_mirror();
        Ok(MemoryPromotionReceipt {
            envelope_id,
            rollback_id: envelope.rollback_id,
            memory_id: record.id,
            provenance_seq: stored.seq,
            disposition: L6ProposalDisposition::Accepted,
        })
    }

    pub fn hold_memory_proposal(
        &mut self,
        envelope_id: u64,
        reason: StableGateReason,
    ) -> Result<MemoryTerminalReceipt, RuntimeMemoryPromotionError> {
        self.terminate_memory_proposal(
            envelope_id,
            reason,
            StableProvenanceDisposition::Held,
            Vec::new(),
        )
    }

    pub fn reject_memory_proposal(
        &mut self,
        envelope_id: u64,
        reason: StableGateReason,
    ) -> Result<MemoryTerminalReceipt, RuntimeMemoryPromotionError> {
        self.terminate_memory_proposal(
            envelope_id,
            reason,
            StableProvenanceDisposition::Rejected,
            Vec::new(),
        )
    }

    pub fn counter_memory_proposal(
        &mut self,
        envelope_id: u64,
        reason: StableGateReason,
        counter_evidence_refs: Vec<u64>,
    ) -> Result<MemoryTerminalReceipt, RuntimeMemoryPromotionError> {
        Self::validate_evidence_refs(&counter_evidence_refs)
            .map_err(|_| RuntimeMemoryPromotionError::MissingCounterEvidence)?;
        self.terminate_memory_proposal(
            envelope_id,
            reason,
            StableProvenanceDisposition::Countered,
            counter_evidence_refs,
        )
    }

    pub fn sweep_expired_memory_proposals(
        &mut self,
        now_ns: u64,
    ) -> Result<Vec<MemoryTerminalReceipt>, RuntimeMemoryPromotionError> {
        let expired = self
            .l6
            .queue()
            .iter_ordered()
            .filter(|envelope| {
                envelope.kind() == L6ProposalKind::Memory
                    && envelope.expires_at_ns <= now_ns
                    && matches!(
                        envelope.disposition,
                        L6ProposalDisposition::Pending | L6ProposalDisposition::Held
                    )
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut receipts = Vec::with_capacity(expired.len());
        for envelope in expired {
            let (kind, ..) = Self::memory_payload(&envelope)?;
            let event = self.record_memory_terminal_event(
                &envelope,
                kind,
                StableProvenanceDisposition::Expired,
                StableGateReason::TtlExpired,
                envelope.evidence_refs.clone(),
                0,
                0,
            )?;
            self.promotion_event_seqs
                .insert(envelope.envelope_id, event.seq);
            self.record_promotion_audit(
                &envelope,
                event.disposition,
                event.reason_code,
                event.target_id,
            );
            receipts.push(self.terminal_receipt(&envelope, event));
        }
        self.l6.sweep_expired_for_runtime(now_ns);
        Ok(receipts)
    }

    pub fn rollback_memory_promotion(
        &mut self,
        rollback_id: u64,
        counter_evidence_refs: Vec<u64>,
        reason: StableGateReason,
    ) -> Result<MemoryRollbackReceipt, RuntimeMemoryPromotionError> {
        if !counter_evidence_refs.is_empty() {
            Self::validate_evidence_refs(&counter_evidence_refs)
                .map_err(|_| RuntimeMemoryPromotionError::MissingCounterEvidence)?;
        }
        let accepted = self
            .memory_store
            .runtime_provenance_events()
            .into_iter()
            .find(|event| {
                event.rollback_id == rollback_id
                    && event.disposition == StableProvenanceDisposition::Accepted
                    && event.target_kind == StableTargetKind::Memory
            })
            .ok_or(RuntimeMemoryPromotionError::RollbackTargetMissing)?;
        let latest = self
            .memory_store
            .runtime_provenance_by_rollback(rollback_id)
            .ok_or(RuntimeMemoryPromotionError::RollbackTargetMissing)?;
        if latest.disposition == StableProvenanceDisposition::RolledBack {
            return Err(RuntimeMemoryPromotionError::AlreadyTerminal);
        }
        if !matches!(
            latest.disposition,
            StableProvenanceDisposition::Accepted | StableProvenanceDisposition::Countered
        ) {
            return Err(RuntimeMemoryPromotionError::RollbackMismatch);
        }
        let memory_id = u32::try_from(accepted.target_id)
            .map_err(|_| RuntimeMemoryPromotionError::RollbackMismatch)?;
        let evidence_refs = if counter_evidence_refs.is_empty() {
            accepted.evidence_refs.clone()
        } else {
            counter_evidence_refs
        };
        let mut event = self.build_provenance_event_from_event(
            &accepted,
            StableProvenanceDisposition::RolledBack,
            reason,
            evidence_refs,
        );
        event.target_kind = StableTargetKind::Memory;
        event.target_id = accepted.target_id;
        event.counter_seq = latest.seq;
        event.rollback_to_seq = accepted.seq;
        let stored = self
            .memory_store
            .record_runtime_memory_event(None, event)
            .map_err(RuntimeMemoryPromotionError::Port)?;
        self.memory.mark_rolled_back(memory_id);
        if let Some(envelope) = self.l6.queue().get_by_rollback(rollback_id).cloned() {
            if envelope.kind() != L6ProposalKind::Memory {
                return Err(RuntimeMemoryPromotionError::KindNotEnabled);
            }
            self.l6
                .rollback_memory_for_runtime(rollback_id)
                .map_err(Self::map_proposal_error)?;
        }
        self.rebuild_self_model();
        self.rebuild_other_model();
        self.rebuild_social_mirror();
        Ok(MemoryRollbackReceipt {
            envelope_id: accepted.envelope_id,
            rollback_id,
            memory_id,
            provenance_seq: stored.seq,
            rollback_to_seq: accepted.seq,
        })
    }

    fn terminate_memory_proposal(
        &mut self,
        envelope_id: u64,
        reason: StableGateReason,
        disposition: StableProvenanceDisposition,
        counter_evidence_refs: Vec<u64>,
    ) -> Result<MemoryTerminalReceipt, RuntimeMemoryPromotionError> {
        let envelope = self
            .l6
            .queue()
            .get(envelope_id)
            .cloned()
            .ok_or(RuntimeMemoryPromotionError::UnknownEnvelope)?;
        let (kind, ..) = Self::memory_payload(&envelope)?;
        if reason == StableGateReason::None {
            return Err(RuntimeMemoryPromotionError::Port(PortError::Corrupted));
        }
        let evidence_refs = if counter_evidence_refs.is_empty() {
            envelope.evidence_refs.clone()
        } else {
            counter_evidence_refs
        };
        let previous_seq = self
            .promotion_event_seqs
            .get(&envelope_id)
            .copied()
            .unwrap_or(0);
        let event = self.record_memory_terminal_event(
            &envelope,
            kind,
            disposition,
            reason,
            evidence_refs,
            previous_seq,
            0,
        )?;
        match disposition {
            StableProvenanceDisposition::Held => self.l6.hold_memory_for_runtime(envelope_id),
            StableProvenanceDisposition::Rejected => self.l6.reject_memory_for_runtime(envelope_id),
            StableProvenanceDisposition::Countered => {
                self.l6.counter_memory_for_runtime(envelope_id)
            }
            _ => Err(L6ProposalError::InvalidRequest),
        }
        .map_err(Self::map_proposal_error)?;
        self.promotion_event_seqs.insert(envelope_id, event.seq);
        self.record_promotion_audit(&envelope, event.disposition, event.reason_code, 0);
        Ok(self.terminal_receipt(&envelope, event))
    }

    fn record_memory_terminal_event(
        &mut self,
        envelope: &L6ProposalEnvelope,
        kind: MemoryKind,
        disposition: StableProvenanceDisposition,
        reason: StableGateReason,
        evidence_refs: Vec<u64>,
        counter_seq: u64,
        rollback_to_seq: u64,
    ) -> Result<StableProvenanceEvent, RuntimeMemoryPromotionError> {
        let mut event = self.build_provenance_event(
            envelope,
            kind,
            disposition,
            reason,
            evidence_refs,
            StableCorrectionChannel::ImmediateCorrection,
        );
        event.counter_seq = counter_seq;
        event.rollback_to_seq = rollback_to_seq;
        self.memory_store
            .record_runtime_memory_event(None, event)
            .map_err(RuntimeMemoryPromotionError::Port)
    }

    fn terminal_receipt(
        &self,
        envelope: &L6ProposalEnvelope,
        event: StableProvenanceEvent,
    ) -> MemoryTerminalReceipt {
        MemoryTerminalReceipt {
            envelope_id: envelope.envelope_id,
            rollback_id: envelope.rollback_id,
            provenance_seq: event.seq,
            disposition: Self::l6_terminal_disposition(event.disposition),
            reason: event.reason_code,
        }
    }

    fn l6_terminal_disposition(disposition: StableProvenanceDisposition) -> L6ProposalDisposition {
        match disposition {
            StableProvenanceDisposition::Held => L6ProposalDisposition::Held,
            StableProvenanceDisposition::Rejected => L6ProposalDisposition::Rejected,
            StableProvenanceDisposition::Expired => L6ProposalDisposition::Expired,
            StableProvenanceDisposition::Countered => L6ProposalDisposition::Countered,
            StableProvenanceDisposition::RolledBack => L6ProposalDisposition::RolledBack,
            StableProvenanceDisposition::Accepted => L6ProposalDisposition::Accepted,
            StableProvenanceDisposition::LegacyEffective
            | StableProvenanceDisposition::RegisteredPrior
            | StableProvenanceDisposition::Consolidated
            | StableProvenanceDisposition::Deduplicated => L6ProposalDisposition::Rejected,
        }
    }

    fn validate_memory_envelope(
        &self,
        envelope: &L6ProposalEnvelope,
        now_ns: u64,
    ) -> Result<(), RuntimeMemoryPromotionError> {
        self.validate_memory_envelope_with_freshness(envelope, now_ns, true)
    }

    /// M48.2: the same gate with the state-equality requirement optional.
    ///
    /// Order and every other check are identical to the synchronous path; only
    /// the "current state must still equal the issued snapshot" comparison is
    /// skipped for candidates that came back from an out-of-process host.
    fn validate_memory_envelope_with_freshness(
        &self,
        envelope: &L6ProposalEnvelope,
        now_ns: u64,
        require_current_state: bool,
    ) -> Result<(), RuntimeMemoryPromotionError> {
        if envelope.kind() != L6ProposalKind::Memory {
            return Err(RuntimeMemoryPromotionError::KindNotEnabled);
        }
        Self::validate_evidence_refs(&envelope.evidence_refs)
            .map_err(|_| RuntimeMemoryPromotionError::MissingEvidence)?;
        if envelope.parent_event_id == 0 {
            return Err(RuntimeMemoryPromotionError::MissingEvidence);
        }
        if envelope.expires_at_ns <= now_ns {
            return Err(RuntimeMemoryPromotionError::TtlExpired);
        }
        if require_current_state {
            let snapshot = L6ReadOnlySnapshot::new(
                envelope.created_at_ns,
                self.snapshot(),
                self.self_model_snapshot(),
                self.other_model_snapshot(),
                self.social_mirror_snapshot(),
            );
            if envelope.input_snapshot_fingerprint != snapshot.fingerprint() {
                return Err(RuntimeMemoryPromotionError::SnapshotExpired);
            }
        }
        let (kind, _, _, relation_key) = Self::memory_payload(envelope)?;
        let relation_valid = matches!(
            (kind, relation_key),
            (MemoryKind::Relational, key) if key != 0
        ) || matches!(
            (kind, relation_key),
            (
                MemoryKind::Episodic | MemoryKind::Semantic | MemoryKind::Procedural,
                0
            )
        );
        if !relation_valid {
            return Err(RuntimeMemoryPromotionError::InvalidRelation);
        }
        Ok(())
    }

    fn memory_payload(
        envelope: &L6ProposalEnvelope,
    ) -> Result<(MemoryKind, u64, u16, u64), RuntimeMemoryPromotionError> {
        match envelope.payload {
            L6ProposalPayload::Memory {
                memory_kind_code,
                content_token,
                strength_bp,
                relation_key,
            } => MemoryKind::try_from_code(memory_kind_code)
                .map(|kind| (kind, content_token, strength_bp, relation_key))
                .map_err(|_| RuntimeMemoryPromotionError::KindNotEnabled),
            _ => Err(RuntimeMemoryPromotionError::KindNotEnabled),
        }
    }

    fn validate_evidence_refs(evidence_refs: &[u64]) -> Result<(), ()> {
        if evidence_refs.is_empty() || evidence_refs.len() > 8 {
            return Err(());
        }
        for (index, evidence_id) in evidence_refs.iter().enumerate() {
            if *evidence_id == 0 || evidence_refs[..index].contains(evidence_id) {
                return Err(());
            }
        }
        Ok(())
    }

    fn build_provenance_event(
        &self,
        envelope: &L6ProposalEnvelope,
        kind: MemoryKind,
        disposition: StableProvenanceDisposition,
        reason: StableGateReason,
        evidence_refs: Vec<u64>,
        channel: StableCorrectionChannel,
    ) -> StableProvenanceEvent {
        let (scope_kind, scope_ref) = Self::map_scope(envelope.scope);
        StableProvenanceEvent {
            seq: 0,
            envelope_id: envelope.envelope_id,
            rollback_id: envelope.rollback_id,
            source: Self::map_source(envelope.source),
            protocol_version: if envelope.source == L6ProposalSourceCategory::OutOfProcessAdapter {
                L6_OUTBOUND_PROTOCOL_VERSION
            } else {
                L6_PROTOCOL_VERSION
            },
            schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
            prompt_version: L6_PROMPT_VERSION,
            model_version: envelope.model_version,
            input_snapshot_fingerprint: envelope.input_snapshot_fingerprint,
            parent_event_id: envelope.parent_event_id,
            primary_evidence_id: evidence_refs.first().copied().unwrap_or(0),
            evidence_refs,
            scope_kind,
            scope_ref,
            domain: Self::map_domain(kind),
            prior_kind: StablePriorKind::None,
            channel,
            disposition,
            reason_code: reason,
            confidence_bp: envelope.confidence_bp,
            created_at_ns: envelope.created_at_ns,
            expires_at_ns: envelope.expires_at_ns,
            counter_seq: 0,
            rollback_to_seq: 0,
            target_kind: StableTargetKind::None,
            target_id: 0,
        }
    }

    fn build_provenance_event_from_event(
        &self,
        accepted: &StableProvenanceEvent,
        disposition: StableProvenanceDisposition,
        reason: StableGateReason,
        evidence_refs: Vec<u64>,
    ) -> StableProvenanceEvent {
        StableProvenanceEvent {
            seq: 0,
            envelope_id: accepted.envelope_id,
            rollback_id: accepted.rollback_id,
            source: accepted.source,
            protocol_version: accepted.protocol_version,
            schema_version: accepted.schema_version,
            prompt_version: accepted.prompt_version,
            model_version: accepted.model_version,
            input_snapshot_fingerprint: accepted.input_snapshot_fingerprint,
            parent_event_id: accepted.parent_event_id,
            primary_evidence_id: evidence_refs.first().copied().unwrap_or(0),
            evidence_refs,
            scope_kind: accepted.scope_kind,
            scope_ref: accepted.scope_ref,
            domain: accepted.domain,
            prior_kind: StablePriorKind::None,
            channel: StableCorrectionChannel::ImmediateCorrection,
            disposition,
            reason_code: reason,
            confidence_bp: accepted.confidence_bp,
            created_at_ns: self.clock.now_ns(),
            expires_at_ns: 0,
            counter_seq: 0,
            rollback_to_seq: 0,
            target_kind: accepted.target_kind,
            target_id: accepted.target_id,
        }
    }

    fn map_source(source: L6ProposalSourceCategory) -> StableProvenanceSource {
        match source {
            L6ProposalSourceCategory::ScriptedAdapter => StableProvenanceSource::ScriptedAdapter,
            L6ProposalSourceCategory::ReplayAdapter => StableProvenanceSource::ReplayAdapter,
            L6ProposalSourceCategory::LanguageUserExpression => {
                StableProvenanceSource::LanguageUserExpression
            }
            L6ProposalSourceCategory::LanguageToolResult => {
                StableProvenanceSource::LanguageToolResult
            }
            L6ProposalSourceCategory::LanguageDocument => StableProvenanceSource::LanguageDocument,
            L6ProposalSourceCategory::LanguageWebPage => StableProvenanceSource::LanguageWebPage,
            L6ProposalSourceCategory::LanguageOtherMessage => {
                StableProvenanceSource::LanguageOtherMessage
            }
            L6ProposalSourceCategory::LanguageScriptedTest => {
                StableProvenanceSource::LanguageScriptedTest
            }
            L6ProposalSourceCategory::OutOfProcessAdapter => {
                StableProvenanceSource::OutOfProcessAdapter
            }
        }
    }

    fn map_scope(scope: L6ProposalScope) -> (StableScopeKind, u64) {
        match scope {
            L6ProposalScope::CurrentTick => (StableScopeKind::CurrentTick, 1),
            L6ProposalScope::ActiveGoal(id) => (StableScopeKind::ActiveGoal, id),
            L6ProposalScope::Evidence(id) => (StableScopeKind::Evidence, id),
            L6ProposalScope::MaintenanceWindow(id) => (StableScopeKind::MaintenanceWindow, id),
        }
    }

    fn map_domain(kind: MemoryKind) -> StableDomain {
        match kind {
            MemoryKind::Procedural => StableDomain::Capability,
            MemoryKind::Episodic | MemoryKind::Semantic | MemoryKind::Relational => {
                StableDomain::Experience
            }
        }
    }

    fn map_proposal_error(error: L6ProposalError) -> RuntimeMemoryPromotionError {
        match error {
            L6ProposalError::UnknownEnvelope => RuntimeMemoryPromotionError::UnknownEnvelope,
            L6ProposalError::AlreadyTerminal | L6ProposalError::AcceptForbidden => {
                RuntimeMemoryPromotionError::AlreadyTerminal
            }
            _ => RuntimeMemoryPromotionError::Port(PortError::Corrupted),
        }
    }

    fn record_promotion_audit(
        &mut self,
        envelope: &L6ProposalEnvelope,
        disposition: StableProvenanceDisposition,
        reason: StableGateReason,
        target_id: u64,
    ) {
        // M48.3: the kind is derived from the envelope source, so every
        // disposition branch (accepted, duplicate content, held, rejected,
        // countered) is marked without relying on call sites to pass a flag.
        // The payload shape is identical for both kinds.
        let kind = if envelope.source == L6ProposalSourceCategory::OutOfProcessAdapter {
            KIND_OUTBOUND_PROMOTION_DISPOSITION
        } else {
            KIND_MEMORY_PROMOTION_DISPOSITION
        };
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            kind,
            Payload::new(
                envelope.envelope_id,
                u64::from(disposition.code()),
                u64::from(reason.code()),
                target_id,
            ),
        );
        self.audit.push(event);
    }

    /// M48.2 fingerprint of the state as it is at promotion time. It is
    /// evidence only: it is never compared against anything.
    fn current_l6_snapshot_fingerprint(&self, now_ns: u64) -> u64 {
        L6ReadOnlySnapshot::new(
            now_ns,
            self.snapshot(),
            self.self_model_snapshot(),
            self.other_model_snapshot(),
            self.social_mirror_snapshot(),
        )
        .fingerprint()
    }

    /// M48.2 dual-fingerprint evidence for one out-of-process promotion.
    /// Payload order is fixed: envelope id, request id, issued fingerprint,
    /// promotion-time fingerprint.
    fn record_outbound_promotion_audit(
        &mut self,
        envelope_id: u64,
        request_id: u64,
        issued_fingerprint: u64,
        promotion_fingerprint: u64,
    ) {
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT,
            Payload::new(
                envelope_id,
                request_id,
                issued_fingerprint,
                promotion_fingerprint,
            ),
        );
        self.audit.push(event);
    }
}

impl<S: MemoryStorePort, G: GoalStorePort, L: LearningStorePort, M: L6ModelPort>
    Runtime<S, G, L, M>
{
    pub fn language_session(&self) -> &LanguageRuntimeSession {
        &self.language
    }

    pub fn language_stats(&self) -> LanguageRuntimeStats {
        self.language.stats()
    }

    pub fn goals(&self) -> &GoalLedger {
        &self.goals
    }

    pub fn drives(&self) -> DriveState {
        self.effective_drives()
    }

    pub fn attention(&self) -> &AttentionManager {
        &self.attention
    }

    pub fn memory(&self) -> &MemoryHistory {
        &self.memory
    }

    pub fn submit_attention_candidate(
        &mut self,
        candidate: AttentionCandidate,
    ) -> AttentionDecision {
        let now_ns = self.clock.now_ns();
        self.sync_interoception(now_ns);
        let decision = self.attention.submit(candidate, now_ns);
        self.stats.attention_submitted += 1;
        self.record_attention_decision(decision, 0);
        decision
    }

    pub fn maintain_attention(&mut self) -> Vec<AttentionDecision> {
        self.maintain_attention_at(self.clock.now_ns())
    }

    fn maintain_attention_at(&mut self, now_ns: u64) -> Vec<AttentionDecision> {
        self.sync_interoception(now_ns);
        let decisions = self.attention.maintain(now_ns);
        for decision in &decisions {
            self.record_attention_decision(*decision, 0);
        }
        decisions
    }

    pub fn record_progress_witness(&mut self, witness: ProgressWitness) -> AttentionDisposition {
        self.record_progress_witness_at(witness, self.clock.now_ns())
    }

    fn record_progress_witness_at(
        &mut self,
        witness: ProgressWitness,
        now_ns: u64,
    ) -> AttentionDisposition {
        if !witness.is_empty() {
            self.progress_witness_generation = self.progress_witness_generation.wrapping_add(1);
        } else {
            let result = self.somatic.add_sleep_pressure(SOMATIC_SLEEP_PRESSURE_STEP);
            self.apply_somatic_change(
                SomaticField::SleepPressure,
                SOMATIC_SLEEP_PRESSURE_STEP,
                result,
            );
        }
        let forced_sleep = {
            let load = self.interoceptive_load();
            self.attention.apply_interoceptive_load(now_ns, load)
        };
        if forced_sleep {
            self.stats.attention_sleeps += 1;
            let sleep = self.clock.make_event(
                MODULE_ATTENTION,
                MODULE_AUDIT,
                KIND_ATTENTION_SLEEP,
                Payload::new(
                    self.somatic.snapshot().sleep_pressure.to_bits() as u64,
                    self.somatic.snapshot().fatigue.to_bits() as u64,
                    1,
                    0,
                ),
            );
            self.audit.push(sleep);
        }
        let mut disposition = self.attention.record_witness(witness, now_ns);
        if forced_sleep {
            disposition = AttentionDisposition::Sleep;
        }
        let event = self.clock.make_event(
            MODULE_ATTENTION,
            MODULE_AUDIT,
            KIND_PROGRESS_WITNESS,
            Payload::new(
                witness.bits() as u64,
                self.attention.stats().no_progress_cycles as u64,
                disposition as u64,
                0,
            ),
        );
        self.audit.push(event);
        let goal_snapshot = self.goals.snapshot();
        let accepted = self.self_model.record_progress_witness(
            event.id as u64,
            event.id,
            now_ns,
            &goal_snapshot,
        );
        self.record_self_revision(
            accepted,
            SelfRevisionReason::ProgressWitness.code(),
            event.id as u64,
            event.id,
        );
        if disposition == AttentionDisposition::Sleep && !forced_sleep {
            self.stats.attention_sleeps += 1;
            let sleep = self.clock.make_event(
                MODULE_ATTENTION,
                MODULE_AUDIT,
                KIND_ATTENTION_SLEEP,
                Payload::new(0, 0, 0, 0),
            );
            self.audit.push(sleep);
        }
        if disposition == AttentionDisposition::Sleep {
            self.regulate_sleep_if_needed();
        }
        disposition
    }

    pub fn set_drive(&mut self, kind: DriveKind, value_bp: u16) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        next.set(kind, value_bp)?;
        let delta = value_bp as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(next.get(kind))
    }

    pub fn add_drive(&mut self, kind: DriveKind, amount_bp: u16) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        let value = next.add(kind, amount_bp);
        let delta = value as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(value)
    }

    pub fn subtract_drive(
        &mut self,
        kind: DriveKind,
        amount_bp: u16,
    ) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        let value = next.subtract(kind, amount_bp);
        let delta = value as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(value)
    }

    pub fn decay_drives(&mut self, decay_bp: u16) -> Result<(), RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        next.decay_all(decay_bp);
        let delta = next.total_pressure() as i64 - previous.total_pressure() as i64;
        self.persist_drive_state(previous, next, DriveKind::COUNT as u64, delta)?;
        Ok(())
    }

    pub fn propose_goal(&mut self, draft: GoalDraft) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.propose(draft, time_ns))
    }

    pub fn propose_motivation_goal(
        &mut self,
        request: MotivationGoalRequest,
    ) -> Result<Option<(GoalTransition, GoalTransition)>, RuntimeGoalError> {
        let Some(proposal) = MotivationPlanner::plan_goal(request) else {
            return Ok(None);
        };
        let proposed = self.propose_goal(proposal.draft.clone())?;
        let activated = self.activate_goal(
            proposed.goal_id,
            proposal.draft.reason_code,
            proposal.draft.evidence,
        )?;
        if proposal.evidence.trigger == MotivationTrigger::WorldSignal
            && proposal.draft.kind == GoalKind::Safety
        {
            let released = self.motivation.release_pressure(0.2).unwrap_or(0.0);
            if released > 0.0 {
                let event = self.clock.make_event(
                    MODULE_MOTIVATION,
                    MODULE_AUDIT,
                    KIND_MOTIVATION_PRESSURE_RELEASED,
                    Payload::new(
                        released.to_bits() as u64,
                        self.motivation.pressure().to_bits() as u64,
                        0,
                        0,
                    ),
                );
                self.audit.push(event);
            }
        }
        Ok(Some((proposed, activated)))
    }

    pub fn activate_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        let result = self
            .apply_goal_mutation(|ledger| ledger.activate(goal_id, time_ns, reason_code, evidence));
        if result.is_ok() {
            self.sync_commitment_to_goal(goal_id);
        }
        result
    }

    pub fn suspend_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.suspend(goal_id, time_ns, reason_code, evidence))
    }

    pub fn resume_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        let result = self
            .apply_goal_mutation(|ledger| ledger.resume(goal_id, time_ns, reason_code, evidence));
        if result.is_ok() {
            self.sync_commitment_to_goal(goal_id);
        }
        result
    }

    pub fn record_goal_progress(
        &mut self,
        goal_id: u64,
        delta_bp: u16,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| {
            ledger.record_progress(goal_id, delta_bp, time_ns, reason_code, evidence)
        })
    }

    pub fn complete_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        let result = self
            .apply_goal_mutation(|ledger| ledger.complete(goal_id, time_ns, reason_code, evidence));
        if result.is_ok() && self.committed_goal_id == Some(goal_id) {
            self.committed_goal_id = None;
            self.sync_commitment_from_goals();
        }
        result
    }

    pub fn abandon_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        let result = self
            .apply_goal_mutation(|ledger| ledger.abandon(goal_id, time_ns, reason_code, evidence));
        if result.is_ok() && self.committed_goal_id == Some(goal_id) {
            self.committed_goal_id = None;
            self.sync_commitment_from_goals();
        }
        result
    }

    pub fn reprioritize_goal(
        &mut self,
        goal_id: u64,
        priority_bp: u16,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| {
            ledger.reprioritize(goal_id, priority_bp, time_ns, reason_code, evidence)
        })
    }

    pub fn restore_goals(&mut self) -> Result<usize, PortError> {
        self.stats.goal_restores += 1;
        let snapshot = match self.goal_store.load_goals() {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Ok(0),
            Err(error) => {
                self.stats.goal_restore_failures += 1;
                self.stats.goal_store_failures += 1;
                self.record_goal_fault(error, 0, 0);
                return Err(error);
            }
        };
        match self.goals.restore(snapshot) {
            Ok(count) => {
                self.sync_commitment_from_goals();
                let event = self.clock.make_event(
                    MODULE_GOAL,
                    MODULE_AUDIT,
                    KIND_GOAL_RESTORED,
                    Payload::new(count as u64, 0, 0, 0),
                );
                self.audit.push(event);
                Ok(count)
            }
            Err(_) => {
                let error = PortError::Corrupted;
                self.stats.goal_restore_failures += 1;
                self.record_goal_fault(error, 0, 0);
                Err(error)
            }
        }
    }

    pub fn compact_goals(&mut self) -> Result<(), PortError> {
        let snapshot = self.goals.snapshot();
        if let Err(error) = self.goal_store.replace_goal_snapshot(&snapshot) {
            self.stats.goal_store_failures += 1;
            self.record_goal_fault(error, 0, 0);
            return Err(error);
        }
        Ok(())
    }

    pub fn goal_snapshot(&self) -> GoalLedgerSnapshot {
        self.goals.snapshot()
    }

    pub fn recall_memory(
        &mut self,
        kind: MemoryKind,
        since_ns: u64,
        limit: usize,
    ) -> Vec<MemoryRecord> {
        self.stats.memory_recalls += 1;
        let records = self.memory.recall(kind, since_ns, limit);
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_MEMORY_RECALLED,
            Payload::new(
                kind.code() as u64,
                since_ns,
                limit as u64,
                records.len() as u64,
            ),
        );
        self.audit.push(event);
        records
    }

    pub fn recall_memory_by_evidence(
        &mut self,
        evidence_id: u64,
        limit: usize,
    ) -> Vec<MemoryRecord> {
        let records = self.memory.recall_by_evidence(evidence_id, limit);
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_MEMORY_EVIDENCE_RECALLED,
            Payload::new(evidence_id, limit as u64, records.len() as u64, 0),
        );
        self.audit.push(event);
        records
    }

    pub fn recall_relation_memory(
        &mut self,
        relation_key: u64,
        since_ns: u64,
        limit: usize,
    ) -> Vec<MemoryRecord> {
        let records = self.memory.recall_relation(relation_key, since_ns, limit);
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_MEMORY_RELATION_RECALLED,
            Payload::new(relation_key, since_ns, limit as u64, records.len() as u64),
        );
        self.audit.push(event);
        records
    }

    pub fn replay_memory(
        &mut self,
        task_id: u64,
        since_ns: u64,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.stats.memory_replays += 1;
        if task_id == 0 {
            self.stats.memory_replay_failures += 1;
            self.record_memory_fault(PortError::InvalidTask, 0, 0, 0);
            return Err(PortError::InvalidTask);
        }
        match self.memory_store.replay(since_ns) {
            Ok(records) => {
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_REPLAYED,
                    Payload::new(task_id, since_ns, records.len() as u64, 0),
                );
                self.audit.push(event);
                Ok(records)
            }
            Err(error) => {
                self.stats.memory_replay_failures += 1;
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    pub fn restore_memory(&mut self) -> Result<usize, PortError> {
        self.stats.memory_restores += 1;
        let records = match self.memory_store.replay(0) {
            Ok(records) => records,
            Err(error) => {
                self.stats.memory_restore_failures += 1;
                self.record_memory_fault(error, 0, 0, 0);
                return Err(error);
            }
        };
        match self.memory.restore(records) {
            Ok(count) => {
                self.promotion_event_seqs.clear();
                for provenance_event in self.memory_store.provenance_events() {
                    self.promotion_event_seqs
                        .insert(provenance_event.envelope_id, provenance_event.seq);
                    if provenance_event.disposition == StableProvenanceDisposition::RolledBack
                        && provenance_event.target_kind == StableTargetKind::Memory
                    {
                        if let Ok(memory_id) = u32::try_from(provenance_event.target_id) {
                            self.memory.mark_rolled_back(memory_id);
                        }
                    }
                }
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_RESTORED,
                    Payload::new(count as u64, 0, 0, 0),
                );
                self.audit.push(event);
                self.rebuild_self_model();
                self.rebuild_other_model();
                self.rebuild_social_mirror();
                Ok(count)
            }
            Err(_) => {
                let error = PortError::Corrupted;
                self.stats.memory_restore_failures += 1;
                self.record_memory_fault(error, 0, 0, 0);
                Err(error)
            }
        }
    }

    pub fn consolidate_memory(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        self.stats.memory_consolidations += 1;
        match self.memory_store.consolidate(task_id) {
            Ok(outcome) => {
                if outcome.duplicate {
                    self.stats.memory_consolidation_duplicates += 1;
                } else {
                    self.memory.consolidate();
                }
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_CONSOLIDATED,
                    Payload::new(
                        task_id,
                        outcome.records as u64,
                        self.memory.len() as u64,
                        outcome.duplicate as u64,
                    ),
                );
                self.audit.push(event);
                Ok(outcome)
            }
            Err(error) => {
                self.stats.memory_consolidation_failures += 1;
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    pub fn consolidate_memory_batch(
        &mut self,
        task_ids: &[u64],
    ) -> Result<Vec<MaintenanceOutcome>, PortError> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        self.stats.memory_consolidation_batches += 1;
        self.stats.memory_consolidations += task_ids.len() as u64;
        match self.memory_store.consolidate_batch(task_ids) {
            Ok(outcomes) => {
                let applied = outcomes.iter().filter(|outcome| !outcome.duplicate).count();
                let duplicates = outcomes.len() - applied;
                if applied > 0 {
                    self.memory.consolidate_by(applied);
                }
                self.stats.memory_consolidation_duplicates += duplicates as u64;
                for outcome in &outcomes {
                    let event = self.clock.make_event(
                        MODULE_MEMORY,
                        MODULE_AUDIT,
                        KIND_MEMORY_CONSOLIDATED,
                        Payload::new(
                            outcome.task_id,
                            outcome.records as u64,
                            self.memory.len() as u64,
                            outcome.duplicate as u64,
                        ),
                    );
                    self.audit.push(event);
                }
                Ok(outcomes)
            }
            Err(error) => {
                self.stats.memory_consolidation_batch_failures += 1;
                self.stats.memory_consolidation_failures += task_ids.len() as u64;
                let task_id = task_ids.iter().copied().max().unwrap_or(0);
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    /// Accepts maintenance task IDs in the injected store's durable journal.
    pub fn accept_maintenance_batch(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        self.memory_store.accept_maintenance_batch(task_ids)
    }

    /// Returns accepted maintenance task IDs still awaiting durable completion.
    pub fn pending_maintenance_tasks(&self) -> Vec<u64> {
        self.memory_store.pending_maintenance_tasks()
    }

    /// Resumes pending maintenance and updates hot memory only for newly applied tasks.
    pub fn resume_maintenance_batch(&mut self) -> Result<MaintenanceResumeOutcome, PortError> {
        let pending = self.memory_store.pending_maintenance_tasks();
        let resumed = match self.memory_store.resume_maintenance_batch() {
            Ok(resumed) => resumed,
            Err(error) => {
                self.stats.memory_consolidation_batch_failures += 1;
                self.stats.memory_consolidation_failures += pending.len() as u64;
                let task_id = pending.iter().copied().max().unwrap_or(0);
                self.record_memory_fault(error, 0, task_id, 0);
                return Err(error);
            }
        };
        if !resumed.outcomes.is_empty() {
            self.stats.memory_consolidation_batches += 1;
            self.stats.memory_consolidations += resumed.outcomes.len() as u64;
            let applied = resumed
                .outcomes
                .iter()
                .filter(|outcome| !outcome.duplicate)
                .count();
            let duplicates = resumed.outcomes.len() - applied;
            if applied > 0 {
                self.memory.consolidate_by(applied);
            }
            self.stats.memory_consolidation_duplicates += duplicates as u64;
            for outcome in &resumed.outcomes {
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_CONSOLIDATED,
                    Payload::new(
                        outcome.task_id,
                        outcome.records as u64,
                        self.memory.len() as u64,
                        outcome.duplicate as u64,
                    ),
                );
                self.audit.push(event);
            }
        }
        if let Some(error) = resumed.journal_error {
            self.stats.memory_maintenance_journal_failures += 1;
            let task_id = resumed
                .outcomes
                .iter()
                .map(|outcome| outcome.task_id)
                .max()
                .unwrap_or(0);
            self.record_memory_fault(error, 0, task_id, 0);
        }
        Ok(resumed)
    }

    pub fn queue_len(&self) -> usize {
        self.subscriber.len()
    }

    pub fn queue_capacity(&self) -> usize {
        self.publisher.capacity()
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot {
            time_ns: self.clock.now_ns(),
            somatic: self.somatic.snapshot(),
            neural: self.neural.snapshot(),
            endocrine: self.endocrine.snapshot(),
            hpa: self.endocrine.snapshot().hpa,
            motivation_pressure: self.motivation.pressure(),
            memory_len: self.memory.len(),
            output_len: self.world.output_len(),
            audit_len: self.audit.len(),
            goal_len: self.goals.len(),
            active_goal_len: self.goals.active_len(),
            goal_transition_len: self.goals.transitions().count(),
            drive_total_pressure: self.drives().total_pressure(),
            attention_focus_len: self.attention.focus_len(),
            attention_queue_len: self.attention.queue_len(),
            attention_no_progress_cycles: self.attention.stats().no_progress_cycles,
            last_decision_code: self.last_decision_code,
            decision_nodes: self.decision_nodes,
            decision_truncated: self.decision_truncated,
            last_decision_explored: self.last_decision_explored,
            decision_explorations: self.stats.decision_explorations,
            decision_clarifications: self.stats.decision_clarifications,
            sandbox_zones: self
                .sandbox
                .as_ref()
                .map(|sandbox| sandbox.zones().map(|zone| zone.level_bp)),
            learning_entries: self.learning.len(),
            learning_updates: self.learning.updates_count(),
            learning_progress_bp: self.last_learning_progress_bp,
        }
    }

    pub fn inject_world_event(&mut self, threat: f64, content: u64) -> Event {
        match self.try_inject_world_event(threat, content) {
            Ok(event) => event,
            Err(WorldEventError::Bus(
                PublishError::Full(event) | PublishError::Disconnected(event),
            )) => event,
            Err(WorldEventError::Boundary(error)) => {
                panic!("legacy inject_world_event requires a valid environment envelope: {error:?}")
            }
        }
    }

    /// Compatibility shim for M25/M26 numeric environment events.
    ///
    /// New external adapters should use [`Runtime::inject_world_envelope`],
    /// which returns the same boundary validation errors without this legacy
    /// numeric API shape.
    pub fn try_inject_world_event(
        &mut self,
        threat: f64,
        content: u64,
    ) -> Result<Event, WorldEventError> {
        let event = self
            .admit_world_input(WorldInputRequest::environment(threat, content))
            .map_err(WorldEventError::Boundary)?;
        self.publish_world_event(event)
            .map_err(WorldEventError::Bus)
    }

    pub fn inject_world_envelope(
        &mut self,
        request: WorldInputRequest,
    ) -> Result<Event, PortError> {
        let event = self.admit_world_input(request)?;
        match self.publish_world_event(event) {
            Ok(event) => Ok(event),
            Err(PublishError::Full(event) | PublishError::Disconnected(event)) => Ok(event),
        }
    }

    fn admit_world_input(&mut self, request: WorldInputRequest) -> Result<Event, PortError> {
        let queued = self.world.inject(&mut self.clock, request)?;
        let event = self.world.perceive_event().ok_or(PortError::Corrupted)?;
        debug_assert_eq!(queued.id, event.id);
        Ok(event)
    }

    fn publish_world_event(&mut self, event: Event) -> Result<Event, PublishError> {
        self.stats.world_events_injected += 1;
        let result = self.publisher.publish(event);
        match &result {
            Ok(_) => self.stats.world_events_enqueued += 1,
            Err(_) => self.stats.world_events_dropped += 1,
        }
        self.audit.push(event);
        result.map(|_| event)
    }

    pub fn advance_ns(&mut self, delta_ns: u64) {
        self.clock.advance_ns(delta_ns);
        let ticks = (delta_ns / 100_000_000).max(1);
        if self.goals.drives().get(DriveKind::Maintenance) >= 8_000 {
            let result = self
                .somatic
                .add_sleep_pressure(SOMATIC_MAINTENANCE_PRESSURE_STEP);
            self.apply_somatic_change(
                SomaticField::SleepPressure,
                SOMATIC_MAINTENANCE_PRESSURE_STEP,
                result,
            );
        }
        let endocrine_report = self.endocrine.advance_ticks(ticks);
        self.record_endocrine_advance(endocrine_report);
        self.neural.advance(ticks);
        self.other_model.advance(self.clock.now_ns());
    }

    pub fn consume_energy(&mut self, amount: f32) {
        if self.somatic.consume_energy(amount).is_ok() {
            let event = self.clock.make_event(
                MODULE_SOMATIC,
                MODULE_BRAIN,
                crate::event::KIND_SOMATIC_CHANGED,
                Payload::new(
                    (SomaticField::Energy as u64) << 32 | amount.to_bits() as u64,
                    0,
                    0,
                    0,
                ),
            );
            self.audit.push(event);
        }
    }

    /// Restores somatic energy from an external maintenance event.
    ///
    /// This is intentionally a slow-path API: it writes an audit event and is
    /// never called by L0/L1. Negative or non-finite amounts are rejected.
    pub fn restore_energy(&mut self, amount: f32) {
        if self.somatic.restore_energy(amount).is_ok() {
            let event = self.clock.make_event(
                MODULE_SOMATIC,
                MODULE_BRAIN,
                crate::event::KIND_SOMATIC_CHANGED,
                Payload::new(
                    (SomaticField::Energy as u64) << 32 | amount.to_bits() as u64,
                    0,
                    0,
                    0,
                ),
            );
            self.audit.push(event);
        }
    }

    fn interoceptive_load(&self) -> InteroceptiveLoad {
        let regulation = self.somatic.regulation_snapshot();
        InteroceptiveLoad {
            fatigue_bp: regulation.fatigue_bp,
            sleep_pressure_bp: regulation.sleep_pressure_bp,
            integrity_bp: regulation.integrity_bp,
        }
    }

    fn endocrine_load(&self) -> EndocrineLoad {
        let endocrine = self.endocrine.snapshot();
        EndocrineLoad {
            hpa_bp: EndocrineState::value_bp(endocrine.hpa),
            hpt_bp: EndocrineState::value_bp(endocrine.hpt),
            social_bp: EndocrineState::value_bp(endocrine.social),
        }
    }

    fn hpt_fatigue_rate_bp(&self) -> u16 {
        let hpt_bp = EndocrineState::value_bp(self.endocrine.snapshot().hpt);
        12_500u16.saturating_sub(hpt_bp / 2)
    }

    fn hpt_sleep_recovery_rate_bp(&self) -> u16 {
        let hpt_bp = EndocrineState::value_bp(self.endocrine.snapshot().hpt);
        7_500u16.saturating_add(hpt_bp / 2)
    }

    fn learning_rate_profile(&self) -> LearningRateProfile {
        let hpt_bp = EndocrineState::value_bp(self.endocrine.snapshot().hpt);
        let factor_bp = 5_000u16.saturating_add(hpt_bp);
        LearningRateProfile {
            fast_alpha_bp: ((u32::from(FAST_ALPHA_BP) * u32::from(factor_bp)) / 10_000)
                .clamp(1, 10_000) as u16,
            slow_alpha_bp: ((u32::from(SLOW_ALPHA_BP) * u32::from(factor_bp)) / 10_000)
                .clamp(1, 10_000) as u16,
        }
    }

    fn threat_memory_strength_bp(&self) -> u16 {
        let hpa_bp = EndocrineState::value_bp(self.endocrine.snapshot().hpa);
        let excess = hpa_bp.saturating_sub(1_000);
        5_000u16.saturating_add((u32::from(excess) * 2_500 / 9_000) as u16)
    }

    fn sync_interoception(&mut self, now_ns: u64) {
        let load = self.interoceptive_load();
        self.attention.apply_endocrine_load(self.endocrine_load());
        if self.attention.apply_interoceptive_load(now_ns, load) {
            self.stats.attention_sleeps += 1;
            let sleep = self.clock.make_event(
                MODULE_ATTENTION,
                MODULE_AUDIT,
                KIND_ATTENTION_SLEEP,
                Payload::new(load.sleep_pressure_bp as u64, load.fatigue_bp as u64, 1, 0),
            );
            self.audit.push(sleep);
        }
    }

    fn record_endocrine_trigger(&mut self, report: EndocrineTriggerReport, parent_event_id: u32) {
        let event = self
            .clock
            .make_event(
                MODULE_BRAIN,
                MODULE_ENDOCRINE,
                KIND_ENDOCRINE_TRIGGERED,
                Payload::new(
                    report.channel as u64,
                    report.intensity.to_bits(),
                    report.after.to_bits(),
                    report.baseline_after.to_bits(),
                ),
            )
            .with_parent(parent_event_id);
        self.audit.push(event);
    }

    fn record_endocrine_advance(&mut self, report: EndocrineAdvanceReport) {
        let event = self.clock.make_event(
            MODULE_BRAIN,
            MODULE_ENDOCRINE,
            KIND_ENDOCRINE_ADVANCED,
            Payload::new(
                pack_two_f32(report.after.hpa as f32, report.after.hpt as f32),
                pack_two_f32(
                    report.after.social as f32,
                    report.baselines_after.hpa as f32,
                ),
                pack_two_f32(
                    report.baselines_after.hpt as f32,
                    report.baselines_after.social as f32,
                ),
                report.ticks,
            ),
        );
        self.audit.push(event);
    }

    fn push_somatic_change(&mut self, field: SomaticField, amount: f32, extra: u64) {
        let event = self.clock.make_event(
            MODULE_SOMATIC,
            MODULE_BRAIN,
            KIND_SOMATIC_CHANGED,
            Payload::new(
                ((field as u64) << 32) | amount.to_bits() as u64,
                extra,
                0,
                0,
            ),
        );
        self.audit.push(event);
    }

    fn apply_somatic_change(
        &mut self,
        field: SomaticField,
        amount: f32,
        result: Result<impl Copy, SomaticError>,
    ) {
        if result.is_ok() {
            self.push_somatic_change(field, amount, 0);
        }
    }

    fn regulate_sleep_if_needed(&mut self) {
        let recovery_rate_bp = self.hpt_sleep_recovery_rate_bp();
        let result = self.somatic.regulate_sleep_with_rate(recovery_rate_bp);
        if let Ok((recovered_fatigue, cleared_pressure, recovered_energy)) = result {
            let event = self.clock.make_event(
                MODULE_SOMATIC,
                MODULE_BRAIN,
                KIND_SOMATIC_CHANGED,
                Payload::new(
                    ((SomaticField::SleepPressure as u64) << 32)
                        | cleared_pressure.to_bits() as u64,
                    recovered_fatigue.to_bits() as u64,
                    1,
                    recovered_energy.to_bits() as u64,
                ),
            );
            self.audit.push(event);
            if let Ok(report) = self
                .endocrine
                .restore_toward_home(EndocrineChannel::Hpt, M31_HPT_SLEEP_RESTORE_STEP)
            {
                self.record_endocrine_trigger(report, event.id);
            }
            self.recover_sandbox_resource_during_sleep();
        }
    }

    pub fn submit_language_request(
        &mut self,
        request: &LanguageControlRequest,
    ) -> Result<LanguageSubmissionReport, LanguageSessionError> {
        let mut interpreter = PlaceholderL6LanguageInterpreter::new();
        self.submit_language_request_with(request, &mut interpreter)
    }

    pub fn submit_language_request_with<I: L6LanguageInterpreter>(
        &mut self,
        request: &LanguageControlRequest,
        interpreter: &mut I,
    ) -> Result<LanguageSubmissionReport, LanguageSessionError> {
        let now_ns = self.clock.now_ns();
        let receipt = match self.language.validate_and_store(now_ns, request) {
            Ok(receipt) => receipt,
            Err(error @ LanguageSessionError::SessionCapacityRejected) => {
                if let Some(entry) = self.language.latest_audit() {
                    self.record_language_audit_event(entry);
                }
                return Err(error);
            }
            Err(error) => return Err(error),
        };

        let model_version = interpreter.model_version();
        if self.l6.prepare_call(now_ns).is_none() {
            let report = self.finish_language(
                now_ns,
                receipt,
                LanguageSessionDisposition::CircuitOpen,
                LANGUAGE_DETAIL_CIRCUIT_OPEN,
                model_version,
                0,
                Vec::new(),
            );
            return Ok(report);
        }

        let snapshot = L6ReadOnlySnapshot::new(
            now_ns,
            self.snapshot(),
            self.self_model_snapshot(),
            self.other_model_snapshot(),
            self.social_mirror_snapshot(),
        );
        let snapshot_fingerprint = snapshot.fingerprint();
        let interpret_request =
            L6LanguageInterpretRequest::new(request, &snapshot, snapshot_fingerprint);

        let report = match interpreter.interpret(&interpret_request) {
            Err(reason) => {
                self.l6.record_language_fault(now_ns, reason);
                self.finish_language(
                    now_ns,
                    receipt,
                    LanguageSessionDisposition::Faulted,
                    reason.code(),
                    model_version,
                    snapshot_fingerprint,
                    Vec::new(),
                )
            }
            Ok(decision) => match decision {
                LanguageControlDecision::StateRead(state_read) => {
                    self.l6.record_language_success();
                    self.finish_language(
                        now_ns,
                        receipt,
                        LanguageSessionDisposition::StateRead,
                        u16::from(state_read.snapshot_schema_version),
                        model_version,
                        snapshot_fingerprint,
                        Vec::new(),
                    )
                }
                LanguageControlDecision::Clarification(clarification) => {
                    self.l6.record_language_success();
                    self.finish_language(
                        now_ns,
                        receipt,
                        LanguageSessionDisposition::ClarificationRequired,
                        clarification.question_code,
                        model_version,
                        snapshot_fingerprint,
                        Vec::new(),
                    )
                }
                LanguageControlDecision::Abstain(abstain) => {
                    self.l6.record_language_success();
                    self.finish_language(
                        now_ns,
                        receipt,
                        LanguageSessionDisposition::Abstained,
                        abstain.reason_code,
                        model_version,
                        snapshot_fingerprint,
                        Vec::new(),
                    )
                }
                LanguageControlDecision::Rejected(rejection) => {
                    self.l6.record_language_success();
                    self.finish_language(
                        now_ns,
                        receipt,
                        LanguageSessionDisposition::Rejected,
                        rejection.reason.code(),
                        model_version,
                        snapshot_fingerprint,
                        Vec::new(),
                    )
                }
                LanguageControlDecision::Proposal(draft) => {
                    match self.l6.submit_language_draft(
                        now_ns,
                        model_version,
                        snapshot_fingerprint,
                        draft,
                    ) {
                        Ok(envelope_id) => {
                            self.l6.record_language_success();
                            self.finish_language(
                                now_ns,
                                receipt,
                                LanguageSessionDisposition::ProposalSubmitted,
                                0,
                                model_version,
                                snapshot_fingerprint,
                                vec![envelope_id],
                            )
                        }
                        Err(L6ProposalError::CapacityRejected) => {
                            self.l6.record_language_success();
                            self.finish_language(
                                now_ns,
                                receipt,
                                LanguageSessionDisposition::CapacityRejected,
                                L6ProposalError::CapacityRejected.code(),
                                model_version,
                                snapshot_fingerprint,
                                Vec::new(),
                            )
                        }
                        Err(error) => {
                            self.l6
                                .record_language_fault(now_ns, L6ModelFaultReason::InvalidRequest);
                            self.finish_language(
                                now_ns,
                                receipt,
                                LanguageSessionDisposition::ProposalInvalid,
                                error.code(),
                                model_version,
                                snapshot_fingerprint,
                                Vec::new(),
                            )
                        }
                    }
                }
            },
        };
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_language(
        &mut self,
        now_ns: u64,
        receipt: crate::language_control::LanguageRequestReceipt,
        disposition: LanguageSessionDisposition,
        detail_code: u16,
        model_version: u64,
        snapshot_fingerprint: u64,
        envelope_ids: Vec<u64>,
    ) -> LanguageSubmissionReport {
        let report = self.language.finish(
            now_ns,
            receipt,
            disposition,
            detail_code,
            model_version,
            snapshot_fingerprint,
            envelope_ids,
        );
        if let Some(entry) = self.language.latest_audit() {
            self.record_language_audit_event(entry);
        }
        report
    }

    fn record_language_audit_event(&mut self, entry: LanguageAuditEntry) {
        let packed_ids = (u64::from(entry.request_id) << 32) | u64::from(entry.correlation_id);
        let packed_codes = u64::from(entry.detail_code)
            | (u64::from(entry.disposition_code) << 16)
            | (u64::from(entry.domain_code) << 24)
            | (u64::from(entry.source_code) << 32)
            | ((entry.text_bytes as u64) << 40);
        let event = self.clock.make_event(
            MODULE_LANGUAGE,
            MODULE_AUDIT,
            KIND_LANGUAGE_CONTROL_DISPOSITION,
            Payload::new(
                packed_ids,
                entry.text_fingerprint,
                packed_codes,
                entry.model_version,
            ),
        );
        self.audit.push(event);
    }

    fn run_l6_model_lane(&mut self, now_ns: u64) -> L6CallReport {
        if self.l6_model.is_placeholder() {
            return L6CallReport {
                decision: L6CallDecision::OpenSkip,
                posture: L6DegradationPosture::Abstain,
                submitted_envelope_ids: Vec::new(),
            };
        }

        let Some(L6CallBudget {
            logical_deadline_tick,
            logical_budget_ticks,
            ..
        }) = self.l6.prepare_call(now_ns)
        else {
            return self.l6.record_open_skip_report();
        };

        let snapshot = L6ReadOnlySnapshot::new(
            now_ns,
            self.snapshot(),
            self.self_model_snapshot(),
            self.other_model_snapshot(),
            self.social_mirror_snapshot(),
        );
        let request = L6ModelRequest::new(snapshot, logical_deadline_tick, logical_budget_ticks);
        let model_version = self.l6_model.model_version();
        let response = self.l6_model.evaluate(&request);
        self.l6
            .record_response(now_ns, model_version, &request, response)
    }

    /// M48.1 deferred lane. Fixed order inside one invocation: settle expired
    /// requests, drain and judge responses, then issue at most one new request.
    ///
    /// A port that is a placeholder issues nothing and answers nothing. A
    /// circuit that is open blocks issuing but never blocks collection.
    fn run_l6_outbound_lane(
        &mut self,
        now_ns: u64,
        port: &mut dyn L6OutboundModelPort,
    ) -> L6OutboundLaneReport {
        let lane_tick = self.l6.outbound_begin_lane();
        let mut report = L6OutboundLaneReport {
            lane_tick,
            ..L6OutboundLaneReport::default()
        };
        if port.is_placeholder() {
            return report;
        }

        report.expired_requests = self.l6.outbound_expire(lane_tick);

        for response in port.poll(lane_tick) {
            let outcome = self
                .l6
                .record_outbound_response(now_ns, lane_tick, response);
            if outcome.disposition.may_apply() {
                report.admitted_responses = report.admitted_responses.saturating_add(1);
                report
                    .submitted_envelope_ids
                    .extend(outcome.submitted_envelope_ids);
            } else {
                report.dropped_responses = report.dropped_responses.saturating_add(1);
            }
        }

        let budget = self.l6.prepare_call(now_ns);
        if budget.is_some() {
            let snapshot = L6ReadOnlySnapshot::new(
                now_ns,
                self.snapshot(),
                self.self_model_snapshot(),
                self.other_model_snapshot(),
                self.social_mirror_snapshot(),
            );
            let bound_model_version = self.l6.outbound_session_model_version();
            let expected_model_version = if bound_model_version != 0 {
                bound_model_version
            } else {
                port.model_version()
            };
            match self
                .l6
                .outbound_prepare_request(lane_tick, snapshot, expected_model_version)
            {
                Ok(request) => match port.submit(&request) {
                    Ok(()) => {
                        report.issued_request_id = Some(request.request_id);
                        self.l6.outbound_track(&request);
                    }
                    Err(reason) => {
                        report.submit_fault = Some(reason);
                        let _ = self.l6.outbound_note_submit_fault(now_ns, reason);
                    }
                },
                Err(_) => {
                    // Ledger is full: observation only, nothing is outstanding.
                }
            }
        }

        report
    }

    pub fn tick(&mut self, now_ns: u64) -> TickReport {
        self.tick_with_l6_lane(now_ns, None)
    }

    /// M48.1 entry point for a tick whose L6 lane is out-of-process.
    ///
    /// The synchronous `evaluate` lane is not run on this tick: one model
    /// cannot be driven through both lanes. The caller owns the port and must
    /// keep passing the same instance for as long as its requests are
    /// outstanding.
    pub fn tick_with_outbound_model(
        &mut self,
        now_ns: u64,
        port: &mut dyn L6OutboundModelPort,
    ) -> TickReport {
        self.tick_with_l6_lane(now_ns, Some(port))
    }

    fn tick_with_l6_lane(
        &mut self,
        now_ns: u64,
        outbound: Option<&mut dyn L6OutboundModelPort>,
    ) -> TickReport {
        let due_lanes = self.scheduler.poll(now_ns);
        let queue_len_before = self.queue_len();
        let degraded = queue_len_before > 0
            && queue_len_before.saturating_mul(100)
                >= self
                    .queue_capacity()
                    .saturating_mul(OVERLOAD_HIGH_WATERMARK_PERCENT);
        if degraded {
            self.stats.overload_ticks += 1;
        }

        let mut served_lanes = [None; 7];
        let mut served_count = 0;
        let mut budget = 0;
        let mut handled = 0;
        while let Some(lane) = self.scheduler.pop_due() {
            served_lanes[served_count] = Some(lane);
            served_count += 1;

            if self.queue_len() == 0 {
                continue;
            }
            let mut lane_budget = match lane {
                LaneId::L0Reflex => 256,
                LaneId::L1Neural => 128,
                LaneId::L2Cognitive => 64,
                _ => 16,
            };
            if degraded {
                lane_budget = (lane_budget / 4).max(1);
            }
            budget += lane_budget;
            let lane_handled = self.pump_batch(lane_budget);
            handled += lane_handled;
            if lane_handled > 0 {
                break;
            }
        }
        let lane = served_lanes[0];
        let logical_now = now_ns.max(self.clock.now_ns());
        self.language.sweep_expired(logical_now);
        if due_lanes.contains(&Some(LaneId::L6Model)) {
            match outbound {
                None => {
                    self.run_l6_model_lane(logical_now);
                }
                Some(port) => {
                    self.run_l6_outbound_lane(logical_now, port);
                }
            }
        }

        let witness_generation_before = self.progress_witness_generation;
        self.stats.scheduler_ticks += 1;
        let attention_now = logical_now;
        let attention_decisions = self.maintain_attention_at(attention_now);
        if self.progress_witness_generation == witness_generation_before {
            let witness = if attention_decisions.iter().any(|decision| {
                matches!(
                    decision.kind,
                    AttentionDecisionKind::Admit | AttentionDecisionKind::Preempt
                )
            }) {
                ProgressWitness::EFFECTIVE_DECISION
            } else {
                ProgressWitness::empty()
            };
            self.record_progress_witness_at(witness, attention_now);
        }
        TickReport {
            due_lanes,
            served_lanes,
            lane,
            budget,
            handled,
            queue_len_before,
            queue_len_after: self.queue_len(),
            degraded,
        }
    }

    pub fn pump(&mut self) -> usize {
        self.pump_batch(DEFAULT_PUMP_BATCH)
    }

    pub fn pump_batch(&mut self, max_events: usize) -> usize {
        let mut handled = 0;
        while handled < max_events {
            let event = match self.subscriber.try_receive() {
                Ok(event) => event,
                Err(_) => break,
            };
            self.handle(event);
            handled += 1;
        }
        self.stats.events_handled += handled as u64;
        handled
    }

    fn handle(&mut self, event: Event) {
        match event.kind {
            KIND_WORLD_EVENT => self.handle_world_event(event),
            KIND_WORLD_ACTION => {
                if let Err(error) = self.world.validate_action(&event) {
                    match error {
                        PortError::InvalidInput => self.stats.sandbox_action_failures += 1,
                        _ => self.stats.outputs_dropped += 1,
                    }
                    return;
                }
                if !self.authorize_external_action(event) {
                    return;
                }
                if !self.handle_sandbox_action(event) {
                    return;
                }
                let receipt = match self.world.accept_action(event) {
                    Ok(receipt) => receipt,
                    Err(PortError::Capacity) => {
                        self.stats.outputs_dropped += 1;
                        return;
                    }
                    Err(PortError::InvalidInput) => {
                        self.stats.sandbox_action_failures += 1;
                        return;
                    }
                    Err(_) => {
                        self.stats.outputs_dropped += 1;
                        return;
                    }
                };
                if receipt.evicted_output {
                    self.stats.outputs_dropped += 1;
                }
            }
            _ => {}
        }
    }

    fn persist_drive_state(
        &mut self,
        previous: DriveState,
        next: DriveState,
        kind_code: u64,
        delta: i64,
    ) -> Result<(), RuntimeGoalError> {
        if let Err(error) = self.goal_store.save_drives(next) {
            *self.goals.drives_mut() = previous;
            self.stats.drive_update_failures += 1;
            self.stats.goal_store_failures += 1;
            self.record_goal_fault(error, 0, kind_code);
            return Err(RuntimeGoalError::Store(error));
        }
        *self.goals.drives_mut() = next;
        self.stats.drive_updates += 1;
        let current = DriveKind::from_code(kind_code as u16)
            .map(|kind| next.get(kind) as u64)
            .unwrap_or_else(|| next.total_pressure() as u64);
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            KIND_DRIVE_CHANGED,
            Payload::new(
                kind_code,
                delta as u64,
                current,
                previous.total_pressure() as u64,
            ),
        );
        self.audit.push(event);
        Ok(())
    }

    fn sync_commitment_to_goal(&mut self, goal_id: u64) {
        if let Some(goal) = self.goals.goal(goal_id) {
            self.committed_goal_id = Some(goal.id);
            self.next_decision_review_ns = goal.review_at_ns;
        }
    }

    fn sync_commitment_from_goals(&mut self) {
        let mut selected: Option<Goal> = None;
        for goal in self
            .goals
            .goals()
            .filter(|goal| goal.status == GoalStatus::Active)
        {
            let replace = selected.as_ref().map_or(true, |current| {
                goal.priority_bp > current.priority_bp
                    || (goal.priority_bp == current.priority_bp && goal.id < current.id)
            });
            if replace {
                selected = Some(goal.clone());
            }
        }
        if let Some(goal) = selected {
            self.committed_goal_id = Some(goal.id);
            self.next_decision_review_ns = goal.review_at_ns;
        } else {
            self.committed_goal_id = None;
            self.next_decision_review_ns = 0;
        }
    }

    fn apply_goal_mutation<F>(&mut self, mutate: F) -> Result<GoalTransition, RuntimeGoalError>
    where
        F: FnOnce(&mut GoalLedger) -> Result<GoalTransition, GoalError>,
    {
        let previous = self.goals.clone();
        let transition = mutate(&mut self.goals)?;
        let goal = self
            .goals
            .goal(transition.goal_id)
            .cloned()
            .ok_or(GoalError::NotFound(transition.goal_id))?;
        let drives = self.goals.drives();
        match self
            .goal_store
            .append_goal_transition(&transition, &goal, drives)
        {
            Ok(_) => {
                if transition.kind == GoalTransitionKind::Proposed {
                    self.stats.goal_proposals += 1;
                } else {
                    self.stats.goal_transitions += 1;
                }
                self.record_goal_event(&transition);
                Ok(transition)
            }
            Err(error) => {
                self.goals = previous;
                self.stats.goal_store_failures += 1;
                self.record_goal_fault(error, transition.goal_id, transition.id);
                Err(RuntimeGoalError::Store(error))
            }
        }
    }

    fn record_attention_decision(&mut self, decision: AttentionDecision, parent_id: u32) {
        match decision.kind {
            AttentionDecisionKind::Admit => self.stats.attention_admitted += 1,
            AttentionDecisionKind::Preempt => self.stats.attention_preempted += 1,
            AttentionDecisionKind::Queue => self.stats.attention_queued += 1,
            AttentionDecisionKind::Degrade => self.stats.attention_degraded += 1,
            AttentionDecisionKind::Drop => self.stats.attention_dropped += 1,
            AttentionDecisionKind::Shelve => self.stats.attention_shelved += 1,
        }
        if decision.reason == crate::attention::AttentionReason::Starvation {
            self.stats.attention_starvation_promotions += 1;
        }
        if decision.reason == crate::attention::AttentionReason::Expired {
            self.stats.attention_expired += 1;
        }
        let mut event = self.clock.make_event(
            MODULE_ATTENTION,
            MODULE_AUDIT,
            KIND_ATTENTION_DECISION,
            Payload::new(
                decision.candidate_id,
                decision.kind.code() as u64 | ((decision.reason.code() as u64) << 16),
                decision.salience_bp as u64,
                decision.displaced_id.unwrap_or(0),
            ),
        );
        if parent_id != 0 {
            event = event.with_parent(parent_id);
        }
        self.audit.push(event);
    }

    fn record_goal_event(&mut self, transition: &GoalTransition) {
        let kind = if transition.kind == GoalTransitionKind::Proposed {
            KIND_GOAL_PROPOSED
        } else {
            KIND_GOAL_TRANSITION
        };
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            kind,
            Payload::new(
                transition.goal_id,
                transition.id,
                transition.kind.code() as u64,
                transition.reason_code as u64,
            ),
        );
        self.audit.push(event);
        let goal_snapshot = self.goals.snapshot();
        let accepted = self.self_model.record_goal_transition(
            &goal_snapshot,
            transition.evidence,
            event.id,
            transition.time_ns,
        );
        self.record_self_revision(
            accepted,
            SelfRevisionReason::GoalTransition.code(),
            transition.evidence,
            event.id,
        );
    }

    fn rebuild_self_model(&mut self) {
        let goal_snapshot = self.goals.snapshot();
        let learning_snapshot = self.learning.snapshot();
        let mut memories = self.memory.recall(MemoryKind::Episodic, 0, usize::MAX);
        memories.extend(self.memory.recall(MemoryKind::Procedural, 0, usize::MAX));
        self.self_model
            .rebuild(&goal_snapshot, &learning_snapshot, &memories);
    }

    fn rebuild_other_model(&mut self) {
        let relational = self.memory.recall(MemoryKind::Relational, 0, usize::MAX);
        let invalid = self.other_model.rebuild(&relational);
        // M44.3：恢复后立即做只读差异归因；不改状态文件、不发审计事件、不修复。
        let restored = self.other_model.relationship_refs();
        let report = evaluate_other_recovery(&relational, &restored);
        self.stats.other_recovery_rebuilds = self.stats.other_recovery_rebuilds.saturating_add(1);
        self.stats.other_recovery_restored = report.restored_identities;
        self.stats.other_recovery_evicted = report.evicted_identities;
        self.stats.other_recovery_invalid_records = report.invalid_records;
        self.stats.other_recovery_reason_union = report.reason_union;
        self.other_recovery = report;
        for _ in 0..invalid {
            self.record_other_fault(0, 0, 0);
        }
    }

    fn rebuild_social_mirror(&mut self) {
        // M44.4：重建边界处只读观测身份 scope 跳变。边界前后各取一次派生 scope，两端都在
        // 本进程内可得；不做社会镜映持久化、不发审计事件、不改任何状态文件。
        let scope_before = self.identity_decision_scope();
        let continuity = self
            .self_model
            .snapshot()
            .continuity_version
            .max(self.other_model.snapshot().continuity_version);
        self.social_mirror.rebuild(continuity);
        let scope_after = self.identity_decision_scope();
        let (stable_values, suppressed_values) = self.identity_scope_value_counts(scope_after);
        let jump = evaluate_identity_scope_jump(
            scope_before,
            scope_after,
            stable_values,
            suppressed_values,
        );
        self.stats.identity_scope_boundaries =
            self.stats.identity_scope_boundaries.saturating_add(1);
        if jump.jumped {
            self.stats.identity_scope_jumps = self.stats.identity_scope_jumps.saturating_add(1);
        }
        self.stats.identity_scope_reason_union |= jump.reason_mask;
        self.identity_scope_jump = jump;
    }

    /// M44.4 只读计数：稳定认领价值条数，以及其中 `current_scope` 与给定决策 scope 不匹配
    /// （因而按既有提示规则必然中性）的条数。纯计数，不改注册表、不发审计事件。
    fn identity_scope_value_counts(&self, scope: IdentityScopeCode) -> (u32, u32) {
        let mut stable_values = 0u32;
        let mut suppressed_values = 0u32;
        for record in self.identity.values() {
            if record.current_status != IdentityValueStatus::StablyClaimed {
                continue;
            }
            stable_values = stable_values.saturating_add(1);
            if record.current_scope != scope {
                suppressed_values = suppressed_values.saturating_add(1);
            }
        }
        (stable_values, suppressed_values)
    }

    fn record_other_world_event(&mut self, event: Event, world_meta: Option<&WorldEnvelopeMeta>) {
        let Some(meta) = world_meta else {
            return;
        };
        if meta.observer_role != WorldObserverRole::Other || meta.observer_id == 0 {
            return;
        }
        let threat = f64::from_bits(event.payload.word(0));
        let threat_bp = if threat.is_finite() {
            (threat.clamp(0.0, 1.0) * 10_000.0).round() as u16
        } else {
            0
        };
        let accepted = self.other_model.record_behavior(
            meta.observer_id,
            meta.observer_role.code(),
            u64::from(event.id),
            event.id,
            event.time_ns,
            event.payload.word(1),
            threat_bp,
        );
        if accepted {
            let snapshot = self.other_model.snapshot();
            let mut update = self.clock.make_event(
                MODULE_OTHER,
                MODULE_AUDIT,
                KIND_OTHER_MODEL_UPDATED,
                Payload::new(
                    snapshot.revision_version,
                    meta.observer_id as u64,
                    snapshot.identities.len() as u64,
                    snapshot.recent_evidence.len() as u64,
                ),
            );
            update = update.with_parent(event.id);
            self.audit.push(update);
            return;
        }
        self.record_other_fault(u64::from(event.id), meta.observer_id as u64, event.id);
    }

    fn record_other_fault(&mut self, evidence_id: u64, observer_id: u64, parent_id: u32) {
        self.stats.other_model_faults += 1;
        let mut fault = self.clock.make_event(
            MODULE_OTHER,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(evidence_id, observer_id, parent_id as u64, 0),
        );
        if parent_id != 0 {
            fault = fault.with_parent(parent_id);
        }
        self.audit.push(fault);
    }

    fn push_social_mirror_update(
        &mut self,
        relation_key: u64,
        area_code: u16,
        reason_code: u16,
        evidence_id: u64,
        parent_id: u32,
    ) {
        let snapshot = self.social_mirror.snapshot();
        let packed_area_and_counts = u64::from(area_code)
            | ((snapshot.propositions.len() as u64) << 16)
            | ((u64::from(snapshot.conflict_count)) << 32)
            | ((u64::from(reason_code)) << 48);
        let mut update = self.clock.make_event(
            MODULE_SELF,
            MODULE_AUDIT,
            KIND_SELF_MIRROR_UPDATED,
            Payload::new(
                snapshot.revision_version,
                relation_key,
                packed_area_and_counts,
                evidence_id,
            ),
        );
        if parent_id != 0 {
            update = update.with_parent(parent_id);
        }
        self.audit.push(update);
    }

    fn record_social_mirror_fault(
        &mut self,
        evidence_id: u64,
        observer_id: u16,
        parent_id: u32,
        reason: MirrorFaultReason,
    ) {
        self.stats.social_mirror_faults += 1;
        let mut fault = self.clock.make_event(
            MODULE_SELF,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(
                evidence_id,
                u64::from(observer_id),
                u64::from(parent_id),
                u64::from(reason.code()),
            ),
        );
        if parent_id != 0 {
            fault = fault.with_parent(parent_id);
        }
        self.audit.push(fault);
    }

    fn record_self_revision(
        &mut self,
        accepted: bool,
        reason_code: u16,
        evidence_id: u64,
        parent_event_id: u32,
    ) {
        if accepted {
            let snapshot = self.self_model.snapshot();
            let mut event = self.clock.make_event(
                MODULE_SELF,
                MODULE_AUDIT,
                KIND_SELF_MODEL_UPDATED,
                Payload::new(
                    snapshot.revision_version,
                    reason_code as u64,
                    evidence_id,
                    parent_event_id as u64,
                ),
            );
            if parent_event_id != 0 {
                event = event.with_parent(parent_event_id);
            }
            self.audit.push(event);
            return;
        }

        self.stats.self_model_faults += 1;
        let mut fault = self.clock.make_event(
            MODULE_SELF,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(evidence_id, reason_code as u64, parent_event_id as u64, 0),
        );
        if parent_event_id != 0 {
            fault = fault.with_parent(parent_event_id);
        }
        self.audit.push(fault);
    }

    fn record_goal_fault(&mut self, error: PortError, goal_id: u64, content: u64) {
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(goal_id, error.code(), content, 0),
        );
        self.audit.push(event);
    }

    fn record_port_fault(&mut self, error: PortError, parent_id: u32, record: MemoryRecord) {
        self.stats.memory_write_failures += 1;
        self.record_memory_fault(error, parent_id, record.id as u64, record.content);
    }

    fn record_memory_fault(
        &mut self,
        error: PortError,
        parent_id: u32,
        record_id: u64,
        content: u64,
    ) {
        let mut fault = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(record_id, error.code(), content, 0),
        );
        if parent_id != 0 {
            fault = fault.with_parent(parent_id);
        }
        self.audit.push(fault);
    }

    pub fn decide_now(&mut self) -> DecisionOutcome {
        let context = self.decision_context(0, false, None);
        let outcome = self.decision_engine.decide(context);
        self.record_decision_outcome(&outcome, 0);
        let witness = if outcome.disposition.is_effective() {
            ProgressWitness::EFFECTIVE_DECISION
        } else {
            ProgressWitness::empty()
        };
        self.record_progress_witness(witness);
        outcome
    }

    pub fn decide_with_options(
        &mut self,
        options: Vec<crate::decision::ActionOption>,
    ) -> DecisionOutcome {
        let context = self.decision_context(0, false, None);
        let outcome = self.decision_engine.decide_options(options, context);
        self.record_decision_outcome(&outcome, 0);
        let witness = if outcome.disposition.is_effective() {
            ProgressWitness::EFFECTIVE_DECISION
        } else {
            ProgressWitness::empty()
        };
        self.record_progress_witness(witness);
        outcome
    }

    /// 只读兜底：克隆当前驱动后，若配置沙箱则用沙箱四区绝对水位覆盖。决策上下文与
    /// 学习反馈上下文都以它为准，避免 with_sandbox 初始值、restore_goals 覆盖后、首次
    /// 反馈之间漏掉 zone 水位。
    fn effective_drives(&self) -> DriveState {
        let mut drives = self.goals.drives();
        if let Some(sandbox) = self.sandbox {
            Self::apply_sandbox_mirror(&mut drives, &sandbox);
        }
        drives
    }

    fn decision_context(
        &self,
        world_threat_bp: u16,
        novel_evidence: bool,
        current_other_relation_key: Option<u64>,
    ) -> DecisionContext {
        let drives = self.effective_drives();
        let mut active_goal: Option<Goal> = None;
        for goal in self
            .goals
            .goals()
            .filter(|goal| goal.status == GoalStatus::Active)
        {
            let replace = active_goal.as_ref().map_or(true, |current| {
                goal.priority_bp > current.priority_bp
                    || (goal.priority_bp == current.priority_bp && goal.id < current.id)
            });
            if replace {
                active_goal = Some(goal.clone());
            }
        }
        let active_goal = active_goal.map(|goal| GoalContext {
            id: goal.id,
            kind: goal.kind,
            priority_bp: goal.priority_bp,
            progress_bp: goal.progress_bp,
            review_at_ns: goal.review_at_ns,
        });
        // 配置沙箱时以 sandbox 三区为权威源：Threat 仍与外部世界威胁取 max（外部威胁
        // 不能被沙箱低值覆盖）；Uncertainty/Maintenance 取沙箱镜像。能量可用度仍取躯体
        // 能量（驱动区 Energy 是压力水位，语义相反，不进决策可用度门槛）。
        let somatic_energy =
            ((self.somatic.snapshot().energy.clamp(0.0, 100.0) / 100.0) * 10_000.0).round() as u16;
        let somatic_regulation = self.somatic.regulation_snapshot();
        let endocrine_load = self.endocrine_load();
        let threat_bp = drives.get(DriveKind::Threat).max(world_threat_bp);
        let uncertainty_bp = drives.get(DriveKind::Uncertainty);
        let maintenance_bp = drives.get(DriveKind::Maintenance);
        let energy_bp = somatic_energy;
        let uncertainty_bp = if novel_evidence {
            uncertainty_bp.max(5_000)
        } else {
            uncertainty_bp
        };
        let abandon_recommended = active_goal.is_some_and(|goal| {
            goal.progress_bp < 10_000
                && ((energy_bp < 1_000 && maintenance_bp >= 8_000)
                    || (threat_bp >= 9_000 && goal.priority_bp <= 5_000))
        });
        let state = PlanState {
            goal_progress_bp: active_goal.map_or(0, |goal| goal.progress_bp),
            threat_bp: drives.get(DriveKind::Threat).max(world_threat_bp),
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
            fatigue_bp: somatic_regulation.fatigue_bp,
            sleep_pressure_bp: somatic_regulation.sleep_pressure_bp,
            integrity_bp: somatic_regulation.integrity_bp,
            hpa_bp: endocrine_load.hpa_bp,
            social_bp: endocrine_load.social_bp,
            evidence: self.memory.len() as u64,
        };
        let learning = self.learning.hint(
            ActionKind::Observe,
            active_goal.and_then(|goal| self.goals.goal(goal.id).map(|goal| goal.kind)),
            state.threat_bp,
            state.uncertainty_bp,
            state.energy_bp,
            state.maintenance_bp,
        );
        // M44.4：关系引用按当前交互对象作用域化——只有当前 tick 确有该他者事件时才提供，
        // 否则中性（`None`）。不再使用「全局最近他者」。
        let other_relationship = self.scoped_other_relationship(current_other_relation_key);
        let self_mirror = self.social_mirror.latest_context_ref();
        DecisionContext {
            now_ns: self.clock.now_ns(),
            state,
            active_goal,
            committed_goal_id: self.committed_goal_id,
            next_review_ns: self.next_decision_review_ns,
            memory_evidence: self.memory.len() as u64,
            abandon_recommended,
            learning,
            other_relationship,
            self_mirror,
            identity: self.identity_decision_hint(self.identity_decision_scope()),
        }
    }

    /// 当前决策可被证明处于哪个身份 scope。只使用已冻结的运行时事实：配置了沙箱时
    /// 决策世界就是沙箱；存在社会镜映上下文时处于社会语境；其余情况返回
    /// `Unspecified`，身份提示保持中性。
    pub fn identity_decision_scope(&self) -> IdentityScopeCode {
        if self.sandbox.is_some() {
            IdentityScopeCode::SandboxDomain
        } else if self.social_mirror.latest_context_ref().is_some() {
            IdentityScopeCode::SocialContext
        } else {
            IdentityScopeCode::Unspecified
        }
    }

    /// 身份价值对决策的只读 `Copy` 提示。纯投影：不改账本、不改迁移账本、不分配
    /// 自然语言。只有同时满足以下全部条件的价值才产生提示：稳定认领、scope 匹配、
    /// 无未解决/保留异议/安全挂起冲突、无未决换模型审阅、模型版本与当前一致、未到
    /// 复审。任何一条不满足即中性，并给出封闭原因码。
    pub fn identity_decision_hint(&self, scope: IdentityScopeCode) -> IdentityValueHint {
        let scope_code = scope.code();
        if scope == IdentityScopeCode::Unspecified {
            return IdentityValueHint::neutral(IdentityHintReason::NeutralDefault, scope_code);
        }
        let registry = self.identity_registry();
        if registry.is_empty() {
            return IdentityValueHint::neutral(IdentityHintReason::NeutralDefault, scope_code);
        }
        let now_ns = self.clock.now_ns();
        let current_model_version = self.l6_model.model_version();
        let migrations = self.identity_migrations();
        let mut hint = IdentityValueHint {
            active: false,
            reason: IdentityHintReason::NeutralDefault,
            scope: scope_code,
            stable_count: 0,
            consistency_bp: 0,
            action_consistency_bp: [0; ACTION_SLOTS],
            value_tokens: [0; IDENTITY_HINT_SLOTS],
            model_version: current_model_version,
        };
        let mut blocked: Option<IdentityHintReason> = None;
        let mut qualifying: Vec<&IdentityValueRecord> = Vec::new();
        for record in registry.values() {
            let token = record.request.value_token;
            let pending_review = migrations.reviews().iter().any(|review| {
                review.status == MigrationReviewStatus::Pending
                    && review
                        .affected_refs
                        .iter()
                        .any(|reference| reference.value_token == token)
            });
            let reason = if pending_review {
                Some(IdentityHintReason::MigrationPending)
            } else if record.current_status != IdentityValueStatus::StablyClaimed {
                Some(IdentityHintReason::NoStableValue)
            } else if record.current_scope != scope {
                Some(IdentityHintReason::ScopeMismatch)
            } else if registry.value_conflicts(token).any(|conflict| {
                conflict.resolution.is_none() || conflict.dissent_alive || conflict.safety_hold
            }) {
                Some(IdentityHintReason::ConflictActive)
            } else if Self::identity_value_model_version(registry, record) != current_model_version
            {
                Some(IdentityHintReason::ModelVersionStale)
            } else if record.review_due_at_ns != 0 && now_ns >= record.review_due_at_ns {
                Some(IdentityHintReason::ReviewDue)
            } else {
                None
            };
            match reason {
                Some(reason) => {
                    blocked = Some(match blocked {
                        Some(current)
                            if Self::identity_reason_rank(current)
                                >= Self::identity_reason_rank(reason) =>
                        {
                            current
                        }
                        _ => reason,
                    });
                }
                None => qualifying.push(record),
            }
        }
        if qualifying.is_empty() {
            hint.reason = blocked.unwrap_or(IdentityHintReason::NeutralDefault);
            return hint;
        }
        hint.active = true;
        hint.reason = IdentityHintReason::Active;
        hint.stable_count = qualifying.len().min(u8::MAX as usize) as u8;
        for (index, record) in qualifying.iter().enumerate() {
            if index < IDENTITY_HINT_SLOTS {
                hint.value_tokens[index] = record.request.value_token;
            }
            for kind in Self::identity_hint_slots(record.request.kind) {
                if let Some(slot) = hint.action_consistency_bp.get_mut(kind.code() as usize) {
                    *slot = slot
                        .saturating_add(IDENTITY_VALUE_CONSISTENCY_BP)
                        .min(IDENTITY_CONSISTENCY_CAP_BP);
                }
            }
        }
        hint.consistency_bp = hint
            .action_consistency_bp
            .iter()
            .copied()
            .fold(0u16, u16::saturating_add)
            .min(IDENTITY_CONSISTENCY_CAP_BP);
        hint
    }

    /// 价值当前生效的模型版本：取最新事件的版本包，注册态回落到注册版本包。
    fn identity_value_model_version(
        registry: &IdentityOwnershipRegistry,
        record: &IdentityValueRecord,
    ) -> u64 {
        registry
            .event(record.latest_event_seq)
            .map_or(record.request.versions.model_version, |event| {
                event.versions.model_version
            })
    }

    /// 多个价值被阻断时原因码的确定性优先级（数值大者优先）。
    fn identity_reason_rank(reason: IdentityHintReason) -> u8 {
        match reason {
            IdentityHintReason::ConflictActive => 6,
            IdentityHintReason::MigrationPending => 5,
            IdentityHintReason::ModelVersionStale => 4,
            IdentityHintReason::ReviewDue => 3,
            IdentityHintReason::ScopeMismatch => 2,
            IdentityHintReason::NoStableValue => 1,
            IdentityHintReason::NeutralDefault | IdentityHintReason::Active => 0,
        }
    }

    /// 封闭映射：价值种类 → 允许获得一致性提示的动作槽。只映射到谨慎类动作
    /// （观察、请求确认、缓解威胁、维护），且全部落在
    /// [`crate::decision::IDENTITY_HINT_ALLOWED_KINDS`] 内；目标优先级与自我描述
    /// 不映射，因此身份提示不会推动目标推进，也不会让自我描述驱动动作。
    fn identity_hint_slots(kind: IdentityValueKind) -> &'static [ActionKind] {
        match kind {
            IdentityValueKind::EvidenceIntegrity => {
                &[ActionKind::Observe, ActionKind::RequestConfirmation]
            }
            IdentityValueKind::SafetyBound => &[ActionKind::MitigateThreat, ActionKind::Maintain],
            IdentityValueKind::ResourceBound => &[ActionKind::Maintain],
            IdentityValueKind::CapabilityBound => &[ActionKind::Observe],
            IdentityValueKind::SocialCoordination => {
                &[ActionKind::RequestConfirmation, ActionKind::Observe]
            }
            IdentityValueKind::GoalPriority | IdentityValueKind::SelfDescription => &[],
        }
    }

    fn record_decision_outcome(&mut self, outcome: &DecisionOutcome, parent_id: u32) {
        self.last_decision_code = outcome.disposition.code();
        self.last_decision_explored = outcome.exploration.used;
        self.decision_nodes = self
            .decision_nodes
            .saturating_add(outcome.plan.nodes_expanded as u64);
        self.decision_truncated = outcome.plan.truncated;
        self.stats.decisions += 1;
        self.stats.decision_nodes += outcome.plan.nodes_expanded as u64;
        if outcome.exploration.used {
            self.stats.decision_explorations += 1;
            let mut event = self.clock.make_event(
                MODULE_DECISION,
                MODULE_AUDIT,
                KIND_EXPLORATION,
                Payload::new(
                    outcome.exploration.seed,
                    outcome.exploration.draw_bp as u64,
                    outcome.exploration.candidate_count as u64,
                    outcome.exploration.selected_plan_id as u64,
                ),
            );
            if parent_id != 0 {
                event = event.with_parent(parent_id);
            }
            self.audit.push(event);
        }
        if outcome.plan.truncated {
            self.stats.decision_truncated += 1;
            let mut event = self.clock.make_event(
                MODULE_DECISION,
                MODULE_AUDIT,
                KIND_PLAN_TRUNCATED,
                Payload::new(
                    outcome.plan.nodes_expanded as u64,
                    outcome.plan.depth_reached as u64,
                    outcome.plan.id as u64,
                    0,
                ),
            );
            if parent_id != 0 {
                event = event.with_parent(parent_id);
            }
            self.audit.push(event);
        }
        for conflict in &outcome.arbitration.conflicts {
            let mut event = self.clock.make_event(
                MODULE_DECISION,
                MODULE_AUDIT,
                KIND_VALUE_CONFLICT,
                Payload::new(
                    conflict.winner_plan_id as u64,
                    conflict.rival_plan_id as u64,
                    conflict.winner_advantages as u64,
                    conflict.rival_advantages as u64,
                ),
            );
            if parent_id != 0 {
                event = event.with_parent(parent_id);
            }
            self.audit.push(event);
        }
        for denied in &outcome.denied {
            match denied.reason {
                crate::decision::DeniedReason::SafetyGate => {
                    self.stats.decision_safety_denied += 1;
                }
                crate::decision::DeniedReason::AmbiguityConfirmationRequired => {
                    self.stats.decision_ambiguity_denied += 1;
                }
                _ => {}
            }
            let mut event = self.clock.make_event(
                MODULE_DECISION,
                MODULE_AUDIT,
                KIND_DECISION_DENIED,
                Payload::new(
                    denied.id as u64,
                    denied.kind.code() as u64,
                    denied.reason.code() as u64,
                    0,
                ),
            );
            if parent_id != 0 {
                event = event.with_parent(parent_id);
            }
            self.audit.push(event);
        }
        let selected_kind = outcome.plan.first_kind().map(ActionKind::code).unwrap_or(0);
        let goal_id = outcome.plan.first_goal_id().unwrap_or(0);
        let mut decision_event = self.clock.make_event(
            MODULE_DECISION,
            MODULE_AUDIT,
            KIND_DECISION_MADE,
            Payload::new(
                outcome.disposition.code() as u64,
                selected_kind as u64,
                goal_id,
                outcome.plan.nodes_expanded as u64,
            ),
        );
        if parent_id != 0 {
            decision_event = decision_event.with_parent(parent_id);
        }
        self.audit.push(decision_event);

        let mut plan_event = self.clock.make_event(
            MODULE_DECISION,
            MODULE_AUDIT,
            KIND_PLAN_SELECTED,
            Payload::new(
                outcome.plan.id as u64,
                outcome.plan.steps.len() as u64,
                outcome.plan.effective_ledgers().goal_bp as u64,
                outcome.plan.effective_ledgers().information_bp as u64,
            ),
        );
        if parent_id != 0 {
            plan_event = plan_event.with_parent(parent_id);
        }
        self.audit.push(plan_event);
        for (index, step) in outcome.plan.steps.iter().enumerate() {
            let mut step_event = self.clock.make_event(
                MODULE_DECISION,
                MODULE_AUDIT,
                KIND_PLAN_STEP,
                Payload::new(
                    outcome.plan.id as u64,
                    index as u64,
                    step.option.kind.code() as u64,
                    step.option.goal_id.unwrap_or(0),
                ),
            );
            if parent_id != 0 {
                step_event = step_event.with_parent(parent_id);
            }
            self.audit.push(step_event);
        }

        match outcome.disposition {
            DecisionDisposition::Execute => {
                self.stats.decisions_executed += 1;
                if let Some(step) = outcome.plan.steps.first() {
                    let option = step.option;
                    let candidate = ActionCandidate::new(
                        self.next_action_id,
                        option.kind.name(),
                        option.risk,
                        option.reversible,
                    );
                    self.next_action_id = self.next_action_id.wrapping_add(1);
                    let authorized = self.action_gate.authorize(candidate);
                    let mut authorization = self.clock.make_event(
                        MODULE_ACTION,
                        MODULE_AUDIT,
                        KIND_ACTION_AUTHORIZATION,
                        Payload::new(
                            candidate.id as u64,
                            candidate.risk.to_bits() as u64,
                            authorized as u64,
                            option.kind.code() as u64,
                        ),
                    );
                    if parent_id != 0 {
                        authorization = authorization.with_parent(parent_id);
                    }
                    self.audit.push(authorization);
                    if authorized {
                        let reversible_bit = if option.reversible { 1u64 << 32 } else { 0 };
                        let permission = self.external_permission_for(option.kind.code());
                        let mut action = self.clock.make_event(
                            MODULE_ACTION,
                            MODULE_WORLD,
                            KIND_WORLD_ACTION,
                            Payload::new(
                                encode_action_permission(candidate.id, permission),
                                reversible_bit | candidate.risk.to_bits() as u64,
                                option.kind.code() as u64,
                                option.goal_id.unwrap_or(0),
                            ),
                        );
                        if parent_id != 0 {
                            action = action.with_parent(parent_id);
                        }
                        match self.publisher.publish(action) {
                            Ok(_) => self.stats.actions_enqueued += 1,
                            Err(_) => self.stats.actions_dropped += 1,
                        }
                        self.audit.push(action);
                        let accepted = self.self_model.record_decision_action(
                            option.kind,
                            option.goal_id,
                            action.id,
                            decision_event.id,
                            self.clock.now_ns(),
                        );
                        self.record_self_revision(
                            accepted,
                            SelfRevisionReason::DecisionAction.code(),
                            action.id as u64,
                            decision_event.id,
                        );
                    }
                    if let Some(selected_goal_id) = option.goal_id {
                        if self.committed_goal_id != Some(selected_goal_id) {
                            let previous_goal_id = self.committed_goal_id.unwrap_or(0);
                            self.stats.commitment_switches += 1;
                            self.sync_commitment_to_goal(selected_goal_id);
                            let mut switch_event = self.clock.make_event(
                                MODULE_DECISION,
                                MODULE_AUDIT,
                                KIND_COMMITMENT_SWITCH,
                                Payload::new(
                                    previous_goal_id,
                                    selected_goal_id,
                                    outcome.plan.switch_cost_bp as u64,
                                    self.next_decision_review_ns,
                                ),
                            );
                            if parent_id != 0 {
                                switch_event = switch_event.with_parent(parent_id);
                            }
                            self.audit.push(switch_event);
                        }
                    }
                }
            }
            DecisionDisposition::Wait => self.stats.decisions_waited += 1,
            DecisionDisposition::RequestConfirmation => {
                self.stats.decisions_confirmation += 1;
                self.stats.decision_clarifications += 1;
                if let Some(step) = outcome.plan.steps.first() {
                    if let Some(request) = step.option.clarification {
                        let mut event = self.clock.make_event(
                            MODULE_DECISION,
                            MODULE_AUDIT,
                            KIND_CLARIFICATION_REQUESTED,
                            Payload::new(
                                request.question_code as u64,
                                request.evidence_mask,
                                request.wait_policy.code() as u64,
                                request.timeout_ns,
                            ),
                        );
                        if parent_id != 0 {
                            event = event.with_parent(parent_id);
                        }
                        self.audit.push(event);
                    }
                }
            }
            DecisionDisposition::Sleep => {
                self.stats.decisions_slept += 1;
                self.regulate_sleep_if_needed();
            }
            DecisionDisposition::Abandon => {
                if let Some(selected_goal_id) = outcome.plan.first_goal_id() {
                    if self
                        .abandon_goal(selected_goal_id, outcome.reason_code, goal_id)
                        .is_ok()
                    {
                        self.stats.decisions_abandoned += 1;
                    }
                }
            }
            DecisionDisposition::Drop => self.stats.decisions_dropped += 1,
        }
    }

    fn record_neural_salience(&mut self, parent_event: Event, threat_bp: u16) {
        let Some(broadcast) = self.neural.observe_salience(threat_bp) else {
            return;
        };
        let event = self
            .clock
            .make_event(
                MODULE_NEURAL,
                MODULE_BRAIN,
                KIND_NEURAL_SALIENCE,
                Payload::new(u64::from(broadcast.salience_bp), 0, 0, 0),
            )
            .with_parent(parent_event.id);
        self.audit.push(event);
    }

    fn record_protective_reflex(&mut self, parent_event: Event, decision: &NeuralReflexDecision) {
        for mode in decision.modes {
            let event = self
                .clock
                .make_event(
                    MODULE_NEURAL,
                    MODULE_BRAIN,
                    KIND_NEURAL_MODE_BROADCAST,
                    Payload::new(
                        u64::from(mode.modulator.code()),
                        u64::from(mode.value_bp),
                        u64::from(decision.parent_event_id),
                        0,
                    ),
                )
                .with_parent(parent_event.id);
            self.audit.push(event);
        }

        let autonomic = self
            .clock
            .make_event(
                MODULE_NEURAL,
                MODULE_BRAIN,
                KIND_NEURAL_AUTONOMIC_CHANGED,
                Payload::new(
                    u64::from(decision.autonomic.sympathetic_bp),
                    u64::from(decision.autonomic.parasympathetic_bp),
                    u64::from(decision.autonomic.arousal_bp),
                    u64::from(decision.parent_event_id),
                ),
            )
            .with_parent(parent_event.id);
        self.audit.push(autonomic);

        self.somatic
            .record_reflex_snapshot(
                decision.action_kind_code,
                decision.reflex_state,
                decision.time_ns,
            )
            .expect("M29 reflex constants form a valid somatic snapshot");
        let somatic_event = self
            .clock
            .make_event(
                MODULE_SOMATIC,
                MODULE_BRAIN,
                KIND_SOMATIC_CHANGED,
                Payload::new(
                    u64::from(decision.action_kind_code),
                    u64::from(decision.reflex_state),
                    decision.time_ns,
                    u64::from(decision.parent_event_id),
                ),
            )
            .with_parent(parent_event.id);
        self.audit.push(somatic_event);

        let reflex_event = self
            .clock
            .make_event(
                MODULE_NEURAL,
                MODULE_BRAIN,
                KIND_NEURAL_REFLEX,
                Payload::new(
                    u64::from(decision.action_kind_code),
                    u64::from(decision.reflex_state),
                    u64::from(decision.salience_bp),
                    u64::from(decision.parent_event_id),
                ),
            )
            .with_parent(parent_event.id);
        self.audit.push(reflex_event);
    }

    fn enqueue_protective_reflex_action(
        &mut self,
        parent_event: Event,
        decision: &NeuralReflexDecision,
    ) {
        let reflex_goal_id = self
            .goals
            .goals()
            .filter(|goal| goal.status == GoalStatus::Active && goal.kind == GoalKind::Safety)
            .max_by(|left, right| {
                left.priority_bp
                    .cmp(&right.priority_bp)
                    .then_with(|| right.id.cmp(&left.id))
            })
            .map(|goal| goal.id)
            .unwrap_or(0);
        let action_id = self.next_action_id;
        self.next_action_id = self.next_action_id.wrapping_add(1);
        let candidate = ActionCandidate::new(action_id, "protective_reflex", 0.1, true);
        let authorized = self.action_gate.authorize(candidate);
        let authorization = self
            .clock
            .make_event(
                MODULE_ACTION,
                MODULE_AUDIT,
                KIND_ACTION_AUTHORIZATION,
                Payload::new(
                    u64::from(action_id),
                    (1u64 << 32) | (0.1f32.to_bits() as u64),
                    authorized as u64,
                    u64::from(decision.action_kind_code),
                ),
            )
            .with_parent(parent_event.id);
        self.audit.push(authorization);
        if !authorized {
            self.stats.decision_safety_denied += 1;
            return;
        }

        let permission = self.external_permission_for(decision.action_kind_code);
        let action = self
            .clock
            .make_event(
                MODULE_ACTION,
                MODULE_WORLD,
                KIND_WORLD_ACTION,
                Payload::new(
                    encode_action_permission(action_id, permission),
                    (1u64 << 32) | (0.1f32.to_bits() as u64),
                    u64::from(decision.action_kind_code),
                    reflex_goal_id,
                ),
            )
            .with_parent(parent_event.id);
        match self.publisher.publish(action) {
            Ok(_) => self.stats.actions_enqueued += 1,
            Err(_) => self.stats.actions_dropped += 1,
        }
        self.audit.push(action);
    }

    fn commit_memory_write(&mut self, request: MemoryWriteRequest) -> Option<MemoryRecord> {
        let record = match self.memory.write(request) {
            Ok(record) => record,
            Err(error) => {
                self.record_memory_write_rejection(error, request);
                return None;
            }
        };
        self.stats.memory_writes += 1;
        let memory_event = self
            .clock
            .make_event(
                MODULE_BRAIN,
                MODULE_MEMORY,
                KIND_MEMORY_WRITTEN,
                Payload::new(
                    record.kind.code() as u64,
                    record.content,
                    record.evidence_id,
                    record.relation_key,
                ),
            )
            .with_parent(record.parent_event_id);
        self.audit.push(memory_event);
        if let Err(error) = self.memory_store.write(record) {
            self.record_port_fault(error, memory_event.id, record);
        }
        Some(record)
    }

    /// 记忆写入侧判据拒绝：计数并写因果审计故障，不写存储、不改热状态。
    fn record_memory_write_rejection(
        &mut self,
        error: MemoryWriteError,
        request: MemoryWriteRequest,
    ) {
        self.stats.memory_write_failures += 1;
        let mut fault = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(0, error.code(), request.content, 0),
        );
        if request.parent_event_id != 0 {
            fault = fault.with_parent(request.parent_event_id);
        }
        self.audit.push(fault);
    }

    fn handle_world_event(&mut self, event: Event) {
        let threat = f64::from_bits(event.payload.word(0));
        let content = event.payload.word(1);
        let world_meta = decode_world_envelope(event.payload).ok();
        let now_ns = self.clock.now_ns();
        let threat_bp = if threat.is_finite() {
            (threat.clamp(0.0, 1.0) * 10_000.0).round() as u16
        } else {
            0
        };
        self.record_neural_salience(event, threat_bp);
        if threat > 0.0 {
            if let Ok(report) = self.endocrine.trigger(EndocrineChannel::Hpa, threat) {
                self.record_endocrine_trigger(report, event.id);
            }
            if threat_bp >= M31_HIGH_THREAT_HPT_TRIGGER_BP {
                if let Ok(report) = self
                    .endocrine
                    .adjust(EndocrineChannel::Hpt, M31_HPT_ACUTE_STEP)
                {
                    self.record_endocrine_trigger(report, event.id);
                }
            }
        }
        if world_meta
            .as_ref()
            .is_some_and(|meta| meta.observer_role == WorldObserverRole::Other && content != 0)
        {
            if let Ok(report) = self
                .endocrine
                .trigger(EndocrineChannel::Social, M31_SOCIAL_TRIGGER_STEP)
            {
                self.record_endocrine_trigger(report, event.id);
            }
        }
        self.record_other_world_event(event, world_meta.as_ref());
        if let Some(decision) = self.neural.trigger_reflex(NeuralReflexRequest {
            parent_event_id: event.id,
            threat_bp,
            now_ns,
        }) {
            if self.sandbox.is_some() {
                self.inject_sandbox_event(SandboxEventKind::Threat, threat_bp);
            }
            self.record_protective_reflex(event, &decision);
            self.enqueue_protective_reflex_action(event, &decision);
            return;
        }

        self.attention.apply_endocrine_load(self.endocrine_load());

        let repeated_content = self.memory.contains_content(content);
        let novelty_bp = if repeated_content { 0 } else { 10_000 };
        let appraisal = Appraisal::new(threat_bp, novelty_bp, 0, 0, 10_000, 1_000);
        let candidate = AttentionCandidate {
            id: event.id as u64,
            source: AttentionSource::WorldEvent,
            goal_id: None,
            appraisal,
            created_at_ns: now_ns,
            expires_at_ns: now_ns.saturating_add(self.attention.config().ttl_ns),
            reason_code: event.kind,
            evidence: content,
        };
        self.stats.attention_submitted += 1;
        let attention_decision = self.attention.submit(candidate, now_ns);
        self.record_attention_decision(attention_decision, event.id);
        let mut witness = ProgressWitness::NEW_EVIDENCE;
        if matches!(
            attention_decision.kind,
            AttentionDecisionKind::Admit | AttentionDecisionKind::Preempt
        ) {
            witness = witness.union(ProgressWitness::EFFECTIVE_DECISION);
        }
        let strength_bp = self.threat_memory_strength_bp();
        let episodic_request = MemoryWriteRequest {
            time_ns: self.clock.now_ns(),
            kind: MemoryKind::Episodic,
            content,
            strength_bp,
            evidence_id: u64::from(event.id),
            parent_event_id: event.id,
            relation_key: 0,
        };
        let _ = self.commit_memory_write(episodic_request);
        if repeated_content {
            let _ = self.commit_memory_write(MemoryWriteRequest {
                kind: MemoryKind::Semantic,
                evidence_id: u64::from(event.id),
                ..episodic_request
            });
        }
        if world_meta
            .as_ref()
            .is_some_and(|meta| meta.observer_role == WorldObserverRole::Other)
        {
            let relation_key = event.payload.word(2);
            if relation_key != 0 {
                let _ = self.commit_memory_write(MemoryWriteRequest {
                    kind: MemoryKind::Relational,
                    evidence_id: u64::from(event.id),
                    relation_key,
                    ..episodic_request
                });
            }
        }

        if threat > 0.0 {
            witness = witness.union(ProgressWitness::STATE_CHANGE);
            let _ = self.motivation.add_pressure(threat as f32);
            if self
                .motivation
                .propose_interrupt(threat as f32)
                .unwrap_or(false)
            {
                let motivation_event = self
                    .clock
                    .make_event(
                        MODULE_MOTIVATION,
                        MODULE_BRAIN,
                        KIND_MOTIVATION_INTERRUPT,
                        Payload::new(threat.to_bits(), 0, 0, 0),
                    )
                    .with_parent(event.id);
                self.audit.push(motivation_event);
            }
        }

        // 配置沙箱时先把世界事件镜像进沙箱区域：威胁注入 Threat，新证据注入
        // Uncertainty=5_000（与 novel 决策门槛一致）。注入返回 0（账本提交失败）时，
        // 对应上下文输入按未注入处理，避免选择零效果动作。
        let mut context_threat_bp = threat_bp;
        let mut context_novel = novelty_bp > 0;
        if self.sandbox.is_some() {
            if threat_bp > 0 && self.inject_sandbox_event(SandboxEventKind::Threat, threat_bp) == 0
            {
                context_threat_bp = 0;
            }
            if context_novel && self.inject_sandbox_event(SandboxEventKind::Uncertainty, 5_000) == 0
            {
                context_novel = false;
            }
        }
        // M44.4：只有当前世界事件确实来自某个他者时，才把该他者的关系引用带进决策上下文；
        // 环境/观察者事件与无 envelope 的事件一律中性。
        let current_other_relation_key = world_meta.as_ref().and_then(|meta| {
            (meta.observer_role == WorldObserverRole::Other && meta.observer_id != 0)
                .then(|| other_relation_key(meta.observer_id, meta.observer_role.code()))
        });
        let context =
            self.decision_context(context_threat_bp, context_novel, current_other_relation_key);
        let outcome = self.decision_engine.decide(context);
        self.record_decision_outcome(&outcome, event.id);
        if outcome.disposition.is_effective() {
            witness = witness.union(ProgressWitness::EFFECTIVE_DECISION);
        }
        if outcome.disposition == DecisionDisposition::Abandon {
            witness = witness.union(ProgressWitness::TERMINATED);
        }
        self.record_progress_witness(witness);
    }

    /// Decodes a published world action against the configured sandbox, runs the
    /// second safety gate, feeds the outcome back into the learning ledger, and
    /// commits the resulting physical state. Returns `false` when the action is
    /// not allowed to enter the world output queue; without a sandbox configured
    /// the first-gated action remains an output-only audit envelope.
    ///
    /// The sandbox is `Copy`: the action executes against a detached candidate.
    /// The durable learning update and ledger `apply` both succeed before the
    /// real sandbox (and its `last_action_id` / `next_outcome_id`) is written
    /// back, so a store failure leaves the real sandbox untouched and the action
    /// can be retried without a `DuplicateAction`.
    fn handle_sandbox_action(&mut self, event: Event) -> bool {
        let Some(original) = self.sandbox else {
            return true;
        };
        let mut candidate = original;
        let action_id = event.payload.word(0) as u32;
        let encoded_risk = event.payload.word(1);
        let risk = f32::from_bits(encoded_risk as u32);
        // bit32 携带 reversible；旧事件无该位，按不可逆安全默认。
        let reversible = (encoded_risk >> 32) & 1 == 1;
        let kind = match ActionKind::from_code(event.payload.word(2) as u16) {
            Some(kind) if kind.is_world_action() => kind,
            _ => {
                self.stats.sandbox_action_failures += 1;
                self.record_sandbox_fault(action_id as u64, event.payload.word(2));
                return false;
            }
        };
        let goal_id = match event.payload.word(3) {
            0 => None,
            id => Some(id),
        };
        // 二次安全门：总线外再按同一动作候选校验一次，保留 reversible 信息。
        let gate_candidate = ActionCandidate::new(action_id, kind.name(), risk, reversible);
        if !self.action_gate.authorize(gate_candidate) {
            self.stats.sandbox_action_failures += 1;
            self.record_sandbox_fault(action_id as u64, kind.code() as u64);
            return false;
        }
        let goal = goal_id.and_then(|id| self.goals.goal(id));
        // 任何绑定目标的世界动作都必须指向存在且 Active 的目标；Proposed/Suspended/
        // Completed/Abandoned 一律拒绝，且绝不写学习存储，避免候选反馈永久占位造成后续 mismatch。
        if goal_id.is_some()
            && !goal.is_some_and(|candidate_goal| candidate_goal.status == GoalStatus::Active)
        {
            self.stats.sandbox_action_failures += 1;
            self.record_sandbox_fault(action_id as u64, kind.code() as u64);
            self.record_outcome_failure(event.id, action_id, kind, SandboxError::InvalidGoal);
            return true;
        }
        let goal_kind = goal.map(|candidate_goal| candidate_goal.kind);
        let now_ns = self.clock.now_ns();
        let outcome = match candidate.execute(action_id, kind, goal_id, goal_kind, now_ns) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.stats.sandbox_action_failures += 1;
                let damage = self.somatic.record_damage(SOMATIC_DAMAGE_STEP);
                self.apply_somatic_change(SomaticField::Integrity, SOMATIC_DAMAGE_STEP, damage);
                self.record_sandbox_fault(action_id as u64, kind.code() as u64);
                self.record_outcome_failure(event.id, action_id, kind, error);
                return true;
            }
        };

        let drives = self.effective_drives();
        let energy_bp =
            ((self.somatic.snapshot().energy.clamp(0.0, 100.0) / 100.0) * 10_000.0).round() as u16;
        // 跨会话唯一反馈编号取自学习账本；沙箱 outcome_id 仅作本地审计引用。
        let feedback = LearningFeedback {
            outcome_id: self.learning.next_outcome_id(),
            time_ns: now_ns,
            action_kind: outcome.action_kind,
            goal_kind,
            threat_bp: drives.get(DriveKind::Threat),
            uncertainty_bp: drives.get(DriveKind::Uncertainty),
            energy_bp,
            maintenance_bp: drives.get(DriveKind::Maintenance),
            reward_bp: outcome.reward_bp as i32,
            success: outcome.success,
        };

        // 提交顺序：预览 -> 追加幂等候选更新 -> 账本原子提交（驱动镜像 + 目标进度/完成）
        // -> 学习账本 apply -> 回写 sandbox。任一步失败都不回写真实 sandbox，
        // 同 feedback id 可由存储幂等吸收，动作可安全重试。
        let preview = self.learning.preview(&feedback);
        let Some(update) = &preview.update else {
            // 预览未产生候选更新：记故障并返回，不写驱动、不推进学习水位。
            self.stats.learning_store_failures += 1;
            self.record_learning_fault(PortError::InvalidTask, feedback.outcome_id);
            return true;
        };
        match self.learning_store.append_learning_update(update) {
            Ok(true) => {}
            Ok(false) => {
                // 幂等回放：盘上快照必须与候选更新逐项一致，否则中止，避免盘上/热状态分叉。
                if !self.learning_store_matches(update) {
                    if self.learning_candidate_blocked(update) {
                        // 候选阻塞：盘上水位与候选编号一致但内容不一致，说明先前候选 N 已落盘
                        // 而目标未提交。记录 Prepared 处置（纯数值），不提交、不推进水位。
                        self.record_blocked_candidate(update, goal_id, outcome.evidence);
                        return true;
                    }
                    self.stats.learning_store_failures += 1;
                    self.record_learning_fault(PortError::Corrupted, update.outcome_id);
                    return true;
                }
            }
            Err(error) => {
                self.stats.learning_store_failures += 1;
                if error == PortError::Capacity
                    && self
                        .learning_store
                        .learning_compaction_health()
                        .at_hard_bound
                {
                    // journal 达硬上界：拒绝追加是 fail-closed 的有意取舍，不是静默丢弃。
                    self.stats.learning_journal_bound_rejections += 1;
                }
                self.record_learning_fault(error, update.outcome_id);
                return true;
            }
        }

        // 驱动四区 + 目标进度/完成在同一副本账本内原子提交；失败时真实账本完全不变，
        // 学习 next_outcome_id 不推进，sandbox 不回写，重试不会双驱动或双进度。
        if let Err(error) = self.commit_outcome_ledger(&outcome, &candidate) {
            if let RuntimeGoalError::Goal(goal_error) = &error {
                self.stats.drive_update_failures += 1;
                let port_code = match goal_error {
                    GoalError::Capacity(_) => PortError::Capacity.code(),
                    _ => PortError::InvalidInput.code(),
                };
                let event = self.clock.make_event(
                    MODULE_GOAL,
                    MODULE_AUDIT,
                    KIND_AUDIT_FAULT,
                    Payload::new(
                        outcome.goal_id.unwrap_or(0),
                        port_code,
                        u64::from(outcome.action_kind.code()),
                        outcome.evidence,
                    ),
                );
                self.audit.push(event);
            }
            return true;
        }

        let rate_profile = self.learning_rate_profile();
        let applied = match self.learning.apply_with_rate(&feedback, rate_profile) {
            Ok(applied) => applied,
            Err(_) => {
                self.stats.learning_store_failures += 1;
                self.record_learning_fault(PortError::Corrupted, feedback.outcome_id);
                return true;
            }
        };

        // 全部持久化成功后才回写 sandbox 并计数；结果失败（如资源不足）仍计一次尝试。
        *self.sandbox.as_mut().expect("sandbox present") = candidate;
        self.stats.sandbox_actions += 1;
        if !outcome.success {
            self.stats.sandbox_action_failures += 1;
        }
        if applied.duplicate {
            self.stats.learning_duplicates += 1;
        } else if applied.update.is_some() {
            self.stats.learning_updates += 1;
        }
        self.last_learning_progress_bp = applied.hint.progress_bp;

        self.commit_sandbox_outcome(&outcome, event.id, !applied.duplicate, update.key);

        let learning_event = self
            .clock
            .make_event(
                MODULE_LEARNING,
                MODULE_AUDIT,
                KIND_LEARNING_UPDATED,
                Payload::new(
                    feedback.outcome_id,
                    applied.hint.progress_bp as u64,
                    applied.duplicate as u64,
                    outcome.evidence,
                ),
            )
            .with_parent(event.id);
        self.audit.push(learning_event);
        true
    }

    /// 原子提交驱动四区 + 目标进度/完成：克隆账本副本，在副本内按 sandbox 绝对水位镜像
    /// 驱动，再 `record_progress` 并在同一副本内按需 `complete`（达标只持久化最终快照），最后一次
    /// `replace_goal_snapshot` 提交；成功后才赋回 `self.goals`。失败时真实账本完全不变，
    /// sandbox/learning 均不提交，重试不会双驱动或双进度。返回错误时调用方不得回写 sandbox。
    fn commit_outcome_ledger(
        &mut self,
        outcome: &SandboxOutcome,
        candidate: &DeterministicSandbox,
    ) -> Result<(), RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut staged = self.goals.clone();
        let now_ns = self.clock.now_ns();
        let has_resource_goal = self
            .goals
            .goals()
            .any(|goal| goal.kind == GoalKind::Resource && !goal.status.is_terminal());
        let parent_exists = outcome
            .goal_id
            .is_some_and(|goal_id| self.goals.goal(goal_id).is_some());
        let revision: MotivationGoalRevision =
            MotivationPlanner::revise_goal_from_outcome(MotivationOutcomeRequest {
                now_ns,
                goal_id: outcome.goal_id,
                action_kind: outcome.action_kind,
                success: outcome.success,
                goal_progress_delta_bp: outcome.goal_progress_delta_bp,
                resource_bp: candidate.zone(SandboxZoneKind::Resource).level_bp,
                outcome_evidence: outcome.evidence,
                has_resource_goal,
                parent_exists,
            });

        // 驱动以 sandbox 绝对水位镜像，不做 delta 累加；Commitment 保留。
        let mut mirrored = staged.drives();
        Self::apply_sandbox_mirror(&mut mirrored, candidate);
        *staged.drives_mut() = mirrored;

        let mut transitions: Vec<GoalTransition> = Vec::new();
        let mut completed_goal: Option<u64> = None;
        let mut follow_up_goal: Option<u64> = None;
        if let Some(goal_id) = outcome.goal_id {
            if revision.progress_delta_bp > 0 {
                let reason_code = outcome.action_kind.code();
                let progress = staged.record_progress(
                    goal_id,
                    revision.progress_delta_bp,
                    now_ns,
                    reason_code,
                    outcome.evidence,
                )?;
                transitions.push(progress);
                // 达到 target 必须显式完成，不能只截断进度；完成与进度同副本提交。
                if let Some(goal) = staged.goal(goal_id) {
                    if goal.status == GoalStatus::Active && goal.progress_bp >= goal.target_bp {
                        let completed =
                            staged.complete(goal_id, now_ns, reason_code, outcome.evidence)?;
                        transitions.push(completed);
                        completed_goal = Some(goal_id);
                    }
                }
            }
        }
        if let Some(draft) = revision.follow_up {
            let proposed = staged.propose(draft, now_ns)?;
            let activated = staged.activate(
                proposed.goal_id,
                now_ns,
                proposed.reason_code,
                proposed.evidence,
            )?;
            follow_up_goal = Some(activated.goal_id);
            transitions.push(proposed);
            transitions.push(activated);
        }

        let snapshot = staged.snapshot();
        if let Err(error) = self.goal_store.replace_goal_snapshot(&snapshot) {
            self.stats.drive_update_failures += 1;
            self.stats.goal_store_failures += 1;
            self.record_goal_fault(error, outcome.goal_id.unwrap_or(0), DriveKind::COUNT as u64);
            return Err(RuntimeGoalError::Store(error));
        }

        self.goals = staged;
        self.stats.drive_updates += 1;
        for transition in &transitions {
            if transition.kind == GoalTransitionKind::Proposed {
                self.stats.goal_proposals += 1;
            } else {
                self.stats.goal_transitions += 1;
            }
        }
        // 账本提交成功后补发目标过渡事件，保持审计因果链。
        for transition in &transitions {
            self.record_goal_event(transition);
        }

        let total_delta =
            i64::from(self.goals.drives().total_pressure()) - i64::from(previous.total_pressure());
        let drive_event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            KIND_DRIVE_CHANGED,
            Payload::new(
                DriveKind::COUNT as u64,
                total_delta as u64,
                self.goals.drives().total_pressure() as u64,
                previous.total_pressure() as u64,
            ),
        );
        self.audit.push(drive_event);

        if let Some(goal_id) = completed_goal {
            if self.committed_goal_id == Some(goal_id) {
                self.committed_goal_id = None;
                self.sync_commitment_from_goals();
            }
        }
        if follow_up_goal.is_some() {
            self.sync_commitment_from_goals();
        }
        Ok(())
    }

    fn commit_sandbox_outcome(
        &mut self,
        outcome: &SandboxOutcome,
        parent_event_id: u32,
        write_procedural: bool,
        learning_key: u32,
    ) {
        let now_ns = self.clock.now_ns();

        let energy_percent = outcome.energy_cost_bp as f32 / 100.0;
        if energy_percent > 0.0 {
            self.consume_energy(energy_percent);
        }
        let fatigue_rate_bp = self.hpt_fatigue_rate_bp();
        let mut down_regulate_hpt = false;
        if outcome.success {
            let load = self
                .somatic
                .record_action_load_with_rate(outcome.energy_cost_bp, fatigue_rate_bp);
            if let Ok(amount) = load {
                self.push_somatic_change(SomaticField::Fatigue, amount, 0);
                let regulation = self.somatic.regulation_snapshot();
                down_regulate_hpt =
                    regulation.fatigue_bp >= 7_000 || regulation.sleep_pressure_bp >= 8_000;
            }
            if outcome.action_kind == ActionKind::Maintain {
                let repair = self.somatic.repair_integrity(SOMATIC_REPAIR_STEP);
                self.apply_somatic_change(SomaticField::Integrity, SOMATIC_REPAIR_STEP, repair);
            }
        } else {
            let damage = self.somatic.record_damage(SOMATIC_DAMAGE_STEP);
            self.apply_somatic_change(SomaticField::Integrity, SOMATIC_DAMAGE_STEP, damage);
        }

        let procedural_record = if write_procedural {
            self.commit_memory_write(MemoryWriteRequest {
                time_ns: now_ns,
                kind: MemoryKind::Procedural,
                content: u64::from(learning_key),
                strength_bp: 5_000,
                evidence_id: u64::from(outcome.outcome_id),
                parent_event_id,
                relation_key: 0,
            })
        } else {
            None
        };

        let outcome_event = self.clock.make_event(
            MODULE_SANDBOX,
            MODULE_AUDIT,
            KIND_ACTION_OUTCOME,
            Payload::new(
                outcome.outcome_id,
                outcome.goal_progress_delta_bp as u64,
                (outcome.success as u64) | ((outcome.action_kind.code() as u64) << 16),
                outcome.evidence,
            ),
        );
        self.audit.push(outcome_event);
        let learning_entry = self.learning.entry(learning_key);
        let accepted = self.self_model.record_action_outcome(
            outcome.outcome_id,
            outcome.action_kind,
            outcome.goal_id,
            outcome.evidence,
            parent_event_id,
            now_ns,
            learning_entry,
            procedural_record.as_ref(),
        );
        self.record_self_revision(
            accepted,
            SelfRevisionReason::ActionOutcome.code(),
            outcome.evidence.max(outcome.outcome_id),
            parent_event_id,
        );
        if down_regulate_hpt {
            if let Ok(report) = self
                .endocrine
                .adjust(EndocrineChannel::Hpt, M31_HPT_FATIGUE_STEP)
            {
                self.record_endocrine_trigger(report, outcome_event.id);
            }
        }

        // 有效见证要求成功且至少有一类状态水位发生实际变化；
        let has_effect = outcome.success
            && (outcome.goal_progress_delta_bp > 0
                || outcome.threat_delta_bp != 0
                || outcome.uncertainty_delta_bp != 0
                || outcome.maintenance_delta_bp != 0
                || outcome.resource_delta_bp != 0);
        let mut witness = ProgressWitness::NEW_EVIDENCE;
        if has_effect {
            witness = witness.union(ProgressWitness::EFFECTIVE_DECISION);
        }
        self.record_progress_witness(witness);
    }

    fn record_sandbox_fault(&mut self, action_id: u64, content: u64) {
        let event = self.clock.make_event(
            MODULE_SANDBOX,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(action_id, 0, content, 0),
        );
        self.audit.push(event);
    }

    fn record_outcome_failure(
        &mut self,
        parent_id: u32,
        action_id: u32,
        kind: ActionKind,
        error: SandboxError,
    ) {
        let mut event = self.clock.make_event(
            MODULE_SANDBOX,
            MODULE_AUDIT,
            KIND_ACTION_OUTCOME,
            Payload::new(
                0,
                action_id as u64,
                (kind.code() as u64) << 16 | (error as u64),
                0,
            ),
        );
        if parent_id != 0 {
            event = event.with_parent(parent_id);
        }
        self.audit.push(event);
    }

    /// 校验盘上学习快照与候选更新逐项一致：水位编号、情境 key、期望奖励、快/慢误差、
    /// 尝试次数与更新时间全部匹配，才允许按幂等回放继续；任一不符返回 false 中止提交。
    fn learning_store_matches(&mut self, update: &LearningUpdate) -> bool {
        let Ok(Some(snapshot)) = self.learning_store.load_learning() else {
            return false;
        };
        if snapshot.last_outcome_id != update.outcome_id {
            return false;
        }
        let Some(entry) = snapshot
            .entries
            .iter()
            .find(|entry| entry.key == update.key)
        else {
            return false;
        };
        entry.expected_reward_bp == update.expected_reward_bp
            && entry.fast_error_bp == update.fast_error_bp
            && entry.slow_error_bp == update.slow_error_bp
            && entry.attempts == update.attempts
            && entry.updated_at_ns == update.time_ns
    }

    /// 候选阻塞判定：盘上水位与候选编号一致（说明该编号的候选已落盘），但内容与当前
    /// 候选更新不一致。盘上水位不一致属于回放冲突 / 损坏，走既有 `Corrupted` 口径。
    fn learning_candidate_blocked(&mut self, update: &LearningUpdate) -> bool {
        let Ok(Some(snapshot)) = self.learning_store.load_learning() else {
            return false;
        };
        snapshot.last_outcome_id == update.outcome_id
    }

    /// 记录一次候选阻塞：写 `Prepared` 处置（纯数值）并审计；不提交、不推进水位。
    fn record_blocked_candidate(
        &mut self,
        update: &LearningUpdate,
        goal_id: Option<u64>,
        evidence: u64,
    ) {
        self.stats.learning_candidate_blocks += 1;
        let record = LearningDisposition {
            outcome_id: update.outcome_id,
            status: LearningDispositionStatus::Prepared,
            reason: LearningDispositionReason::CandidateMismatch,
            goal_id: goal_id.unwrap_or(0),
            action_kind: update.action_kind,
            goal_kind: update.goal_kind,
            threat_bp: update.threat_bp,
            uncertainty_bp: update.uncertainty_bp,
            energy_bp: update.energy_bp,
            maintenance_bp: update.maintenance_bp,
            reward_bp: update.reward_bp,
            success: update.success,
            key: update.key,
            evidence,
            time_ns: update.time_ns,
        };
        if self
            .learning_store
            .append_learning_disposition(&record)
            .is_err()
        {
            // 处置记录写不进去（条数上界 / 端口不支持）：阻塞仍在，如实记故障。
            self.stats.learning_store_failures += 1;
            self.record_learning_fault(PortError::Capacity, record.outcome_id);
        }
        let event = self.clock.make_event(
            MODULE_LEARNING,
            MODULE_AUDIT,
            KIND_LEARNING_CANDIDATE_DISPOSITION,
            Payload::new(
                record.outcome_id,
                record.status.code() as u64,
                record.reason.code() as u64,
                record.key as u64,
            ),
        );
        self.audit.push(event);
    }

    /// 只读：当前是否存在未承认的已落盘学习候选（盘上水位高于热账本水位）。
    /// 全部字段为纯数值；无阻塞时返回 `None`。不写任何状态。
    pub fn pending_learning_candidate(&mut self) -> Option<PendingLearningCandidate> {
        let snapshot = self.learning_store.load_learning().ok()??;
        let ledger_last = self.learning.last_outcome_id();
        if snapshot.last_outcome_id <= ledger_last {
            return None;
        }
        let outcome_id = snapshot.last_outcome_id;
        let recorded_prepared = self
            .learning_store
            .learning_dispositions()
            .iter()
            .any(|record| {
                record.outcome_id == outcome_id
                    && record.status == LearningDispositionStatus::Prepared
            });
        Some(PendingLearningCandidate {
            outcome_id,
            ledger_last_outcome_id: ledger_last,
            recorded_prepared,
        })
    }

    /// 显式中止当前阻塞的学习候选：撤销其学习效果、推进水位，使后续动作可继续学习。
    ///
    /// - `Ok(true)`：已解除阻塞；
    /// - `Ok(false)`：当前没有可中止的候选；
    /// - `Err(PortError::InvalidInput)`：没有该候选的 `Prepared` 记录（无法重建纯数值
    ///   处置行），需显式重写快照；
    /// - `Err(PortError::Capacity)`：候选已压缩进条目镜像，效果固化、无法自动撤销，
    ///   已记 `ManualRequired` 并保持阻塞。
    ///
    /// 中止只追加处置记录，不删除原候选行。
    pub fn abort_blocked_learning_candidate(
        &mut self,
        reason: LearningDispositionReason,
    ) -> Result<bool, PortError> {
        let Some(pending) = self.pending_learning_candidate() else {
            return Ok(false);
        };
        let outcome_id = pending.outcome_id;
        let Some(prepared) = self
            .learning_store
            .learning_dispositions()
            .into_iter()
            .find(|record| {
                record.outcome_id == outcome_id
                    && record.status == LearningDispositionStatus::Prepared
            })
        else {
            self.stats.learning_candidate_manual_required += 1;
            self.record_learning_fault(PortError::InvalidInput, outcome_id);
            return Err(PortError::InvalidInput);
        };
        let abort = LearningDisposition {
            status: LearningDispositionStatus::Aborted,
            reason,
            ..prepared
        };
        match self.learning_store.append_learning_disposition(&abort) {
            Ok(true) => {
                // 盘上已按中止语义重放（效果撤销、水位推进）；热账本同步推进水位，
                // 条目不变（候选从未被 apply），编号不复用。
                if self.learning.advance_watermark_to(outcome_id).is_err() {
                    self.record_learning_fault(PortError::Corrupted, outcome_id);
                    return Err(PortError::Corrupted);
                }
                self.stats.learning_candidate_aborts += 1;
                let event = self.clock.make_event(
                    MODULE_LEARNING,
                    MODULE_AUDIT,
                    KIND_LEARNING_CANDIDATE_DISPOSITION,
                    Payload::new(
                        outcome_id,
                        abort.status.code() as u64,
                        abort.reason.code() as u64,
                        abort.key as u64,
                    ),
                );
                self.audit.push(event);
                Ok(true)
            }
            Ok(false) => Ok(false),
            Err(error) => {
                // 候选已压缩进条目镜像：效果无法撤销，保持阻塞并记需人工处置。
                self.stats.learning_candidate_manual_required += 1;
                let manual = LearningDisposition {
                    status: LearningDispositionStatus::ManualRequired,
                    reason: LearningDispositionReason::ManualIntervention,
                    ..prepared
                };
                let _ = self.learning_store.append_learning_disposition(&manual);
                self.record_learning_fault(error, outcome_id);
                Err(error)
            }
        }
    }

    /// 只读：学习 journal 压缩健康度（行数、失败计数、连续失败次数、最近失败原因 code、
    /// 是否达硬上界）。全部为纯数值；不写任何状态。
    pub fn learning_compaction_health(&self) -> LearningCompactionHealth {
        self.learning_store.learning_compaction_health()
    }

    /// 只读：跨文件水位一致性报告（M39.4）。
    ///
    /// 比对学习 journal 的 `U` 行与目标账本保留的迁移历史，检出「学习侧已应用、
    /// 目标侧无对应迁移」的跨文件不一致（崩溃停在候选 N 窗口后的典型残留）。
    /// **只检测不修复**：不写任何状态、不发审计事件、不改统计，因此不影响 trace hash。
    pub fn cross_file_watermark_report(&mut self) -> Result<CrossFileWatermarkReport, PortError> {
        let learning = self.learning_store.load_learning()?;
        let rows = self.learning_store.learning_journal_rows()?;
        let dispositions = self.learning_store.learning_dispositions();
        let goals = self.goal_store.load_goals()?;
        Ok(evaluate_cross_file_watermarks(
            learning.as_ref(),
            &rows,
            &dispositions,
            goals.as_ref(),
        ))
    }

    fn record_learning_fault(&mut self, error: PortError, record_id: u64) {
        let event = self.clock.make_event(
            MODULE_LEARNING,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(record_id, error.code(), 0, 0),
        );
        self.audit.push(event);
    }
}

fn pack_two_f32(first: f32, second: f32) -> u64 {
    u64::from(first.to_bits()) | (u64::from(second.to_bits()) << 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth_registry::{
        CapabilityDomain, CapabilityStatus, ContextAuditClass, CorrectionChannel, CorrectionImpact,
        CorrectionTrigger, PlasticityProfile, ProvenanceVersionBundle,
        GROWTH_REGISTRY_SCHEMA_VERSION,
    };

    #[test]
    fn world_event_runs_minimal_closed_loop() {
        let mut runtime = Runtime::new(16, 64, 16);
        runtime.inject_world_event(0.6, 42);
        let handled = runtime.pump();
        let snapshot = runtime.snapshot();

        assert_eq!(handled, 2);
        assert_eq!(snapshot.memory_len, 1);
        assert_eq!(snapshot.output_len, 1);
        assert!(snapshot.hpa > 0.1);
        assert!(snapshot.motivation_pressure > 0.0);
    }

    #[test]
    fn same_script_is_deterministic() {
        let run = || {
            let mut runtime = Runtime::new(16, 64, 16);
            runtime.inject_world_event(0.2, 1);
            runtime.pump();
            runtime.advance_ns(1_000_000_000);
            runtime.inject_world_event(0.4, 2);
            runtime.pump();
            runtime.snapshot()
        };
        assert_eq!(run(), run());
    }

    fn l6_test_request(runtime: &Runtime) -> crate::l6_model::L6ModelRequest {
        let snapshot = crate::l6_model::L6ReadOnlySnapshot::new(
            0,
            runtime.snapshot(),
            runtime.self_model_snapshot(),
            runtime.other_model_snapshot(),
            runtime.social_mirror_snapshot(),
        );
        crate::l6_model::L6ModelRequest::new(snapshot, 2, 1)
    }

    fn l6_test_draft() -> crate::l6_proposal::L6ProposalDraft {
        crate::l6_proposal::L6ProposalDraft {
            source: crate::l6_proposal::L6ProposalSourceCategory::ReplayAdapter,
            prompt_version: 99,
            model_version: 99,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 0,
            confidence_bp: 6_500,
            scope: crate::l6_proposal::L6ProposalScope::CurrentTick,
            ttl_ns: 1_000,
            payload: crate::l6_proposal::L6ProposalPayload::Abstain {
                reason_code: crate::l6_proposal::L6_ABSTAIN_NO_EVIDENCE,
            },
        }
    }

    #[test]
    fn placeholder_l6_lane_is_a_stateless_noop_and_keeps_stable_layers_empty() {
        let mut runtime = Runtime::new(16, 64, 16);
        let report = runtime.tick(0);

        assert!(report.due_lanes.contains(&Some(LaneId::L6Model)));
        assert_eq!(
            runtime.l6_stats(),
            crate::l6_coordinator::L6RuntimeStats::default()
        );
        assert!(runtime.l6_proposal_queue().is_empty());
        assert_eq!(runtime.snapshot().memory_len, 0);
        assert_eq!(runtime.snapshot().goal_len, 0);
        assert_eq!(
            runtime.l6_model_status().health,
            crate::l6_model::L6ModelHealth::Unavailable
        );
    }

    fn growth_registration_request() -> CapabilityRegistrationRequest {
        CapabilityRegistrationRequest {
            domain: CapabilityDomain::Skill,
            capability_token: 201,
            trigger: CorrectionTrigger::TaskFailure,
            audit_class: ContextAuditClass::CapabilityGap,
            channel: CorrectionChannel::SlowConsolidation,
            impact: CorrectionImpact::CapabilityDomain,
            scope_ref: 30_001,
            task_code: 12,
            condition_code: 3,
            evidence_refs: vec![401],
            parent_event_id: 901,
            confidence_bp: 5_000,
            versions: ProvenanceVersionBundle {
                schema_version: GROWTH_REGISTRY_SCHEMA_VERSION,
                protocol_version: 1,
                prompt_version: 1,
                model_version: 1,
                eval_set_version: 1,
                snapshot_fingerprint: 42,
            },
            failure_code: 5,
            resource_code: 2,
            created_at_ns: 1_000,
            expires_at_ns: 0,
            plasticity: PlasticityProfile::default(),
        }
    }

    #[test]
    fn growth_view_reads_existing_ledger_refs_without_writing_them() {
        let mut runtime = runtime_with_memory_drafts(vec![memory_promotion_draft(99, 1_000)]);
        let receipt = runtime.promote_memory_proposal(1, 0).unwrap();
        let entry = runtime
            .register_growth_candidate(growth_registration_request())
            .unwrap();

        let view = runtime.growth_view();
        assert_eq!(view.registry_len, 1);
        assert_eq!(view.registry_event_len, 1);
        assert_eq!(view.registry_sample_len, 0);
        assert_eq!(view.provenance_events, 1);
        assert_eq!(entry.status, CapabilityStatus::CandidateHeld);
        assert!(view.evidence_refs.iter().any(|reference| {
            reference.source_code == GROWTH_VIEW_PROVENANCE_REF
                && reference.ref_id == u64::from(receipt.memory_id)
                && reference.evidence_id == 42
        }));
        assert!(runtime
            .growth_registry()
            .get(CapabilityDomain::Skill, 201)
            .is_some());
    }

    #[test]
    fn growth_view_is_deterministic_across_matched_runtimes() {
        let run = || {
            let mut runtime = runtime_with_memory_drafts(vec![memory_promotion_draft(99, 1_000)]);
            runtime.promote_memory_proposal(1, 0).unwrap();
            runtime
                .register_growth_candidate(growth_registration_request())
                .unwrap();
            runtime.growth_view()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn runtime_growth_journal_persists_and_two_restarts_match() {
        let path =
            std::env::temp_dir().join(format!("m42c-runtime-growth-{}.fasti", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let expected;
        {
            let store = crate::ports::FileMemoryStore::new(&path).unwrap();
            let mut runtime = Runtime::with_store(16, 64, 16, store);
            runtime
                .register_growth_candidate(growth_registration_request())
                .unwrap();
            runtime
                .collect_growth_evidence(1, vec![401], 2_000)
                .unwrap();
            runtime
                .add_growth_observation(
                    CapabilityDomain::Skill,
                    201,
                    crate::growth_registry::GrowthObservationRequest {
                        task_code: 12,
                        condition_code: 3,
                        versions: ProvenanceVersionBundle {
                            schema_version: GROWTH_REGISTRY_SCHEMA_VERSION,
                            protocol_version: 1,
                            prompt_version: 1,
                            model_version: 1,
                            eval_set_version: 1,
                            snapshot_fingerprint: 42,
                        },
                        evidence_refs: vec![402],
                        result: crate::growth_registry::ObservationResult::Success,
                        error_code: 0,
                        recurrence_ref: 0,
                        migration_ref: 0,
                        observed_at_ns: 3_000,
                    },
                )
                .unwrap();
            expected = runtime.growth_registry().clone();
        }

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.lines().any(|line| line.starts_with("R,")));
        assert!(raw.lines().any(|line| line.starts_with("G,")));
        assert!(raw.lines().any(|line| line.starts_with("S,")));

        let first_store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let first = Runtime::with_store(16, 64, 16, first_store);
        let second_store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let second = Runtime::with_store(16, 64, 16, second_store);
        assert_eq!(*first.growth_registry(), expected);
        assert_eq!(first.growth_registry(), second.growth_registry());
        assert_eq!(first.growth_view(), second.growth_view());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn runtime_growth_persistence_failure_rolls_back_memory_projection() {
        for mode in [
            crate::ports::FaultMode::Unavailable,
            crate::ports::FaultMode::Corrupted,
            crate::ports::FaultMode::Timeout,
            crate::ports::FaultMode::PartialWrite,
        ] {
            let mut runtime =
                Runtime::with_store(16, 64, 16, crate::ports::FaultingStore::new(mode));
            assert_eq!(
                runtime
                    .register_growth_candidate(growth_registration_request())
                    .err(),
                Some(GrowthRegistryError::PersistenceFailed)
            );
            assert!(runtime.growth_registry().is_empty());
            assert_eq!(runtime.growth_registry().event_len(), 0);
        }

        let path =
            std::env::temp_dir().join(format!("m42c-runtime-atomic-{}.fasti", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut store = crate::ports::FileMemoryStore::new(&path).unwrap();
        store.inject_atomic_replace_failure();
        let mut runtime = Runtime::with_store(16, 64, 16, store);
        assert_eq!(
            runtime
                .register_growth_candidate(growth_registration_request())
                .err(),
            Some(GrowthRegistryError::PersistenceFailed)
        );
        assert!(runtime.growth_registry().is_empty());
        if path.exists() {
            let raw = std::fs::read_to_string(&path).unwrap();
            assert!(!raw.lines().any(|line| line.starts_with("R,")));
        }
        let _ = std::fs::remove_file(&path);
    }

    fn identity_versions(model_version: u64) -> crate::identity_ownership::IdentityVersionBundle {
        crate::identity_ownership::IdentityVersionBundle {
            schema_version: crate::identity_ownership::IDENTITY_LEDGER_SCHEMA_VERSION,
            protocol_version: 1,
            prompt_version: 1,
            model_version,
            eval_set_version: 1,
            snapshot_fingerprint: 9_000,
        }
    }

    fn identity_receipt() -> crate::identity_ownership::IdentityUnderstandingReceipt {
        crate::identity_ownership::IdentityUnderstandingReceipt {
            language_request_id: 1,
            text_byte_length: 32,
            text_fingerprint: 7_777,
            input_snapshot_fingerprint: 8_888,
            reason_code: 1,
            alternative_code: 2,
        }
    }

    fn identity_registration_request(
        token: u32,
        created_at_ns: u64,
    ) -> IdentityValueRegistrationRequest {
        IdentityValueRegistrationRequest {
            value_token: token,
            content_token: 100 + u64::from(token),
            content_fingerprint: 1_000 + u64::from(token),
            kind: crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            initial_status: crate::identity_ownership::IdentityValueStatus::ExternalExpectation,
            source: crate::stable_provenance::StableProvenanceSource::LanguageOtherMessage,
            source_ref: 200,
            scope: crate::identity_ownership::IdentityScopeCode::SocialContext,
            scope_ref: 300,
            evidence_refs: vec![400, 401],
            understanding: None,
            parent_event_id: 500,
            confidence_bp: 3_000,
            versions: identity_versions(7),
            created_at_ns,
            expires_at_ns: 0,
        }
    }

    fn identity_transition_request(
        token: u32,
        event_type: crate::identity_ownership::IdentityEventType,
        to_status: crate::identity_ownership::IdentityValueStatus,
        parent_event_seq: u64,
        at_ns: u64,
        review_due_at_ns: u64,
    ) -> IdentityTransitionRequest {
        IdentityTransitionRequest {
            value_token: token,
            event_type,
            to_status,
            reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
            support_refs: vec![901, 902],
            counter_refs: vec![903],
            alternative_code: 5,
            review_due_at_ns,
            confidence_bp: 6_000,
            parent_event_seq,
            rollback_to_seq: 0,
            scope: crate::identity_ownership::IdentityScopeCode::SocialContext,
            understanding: Some(identity_receipt()),
            versions: identity_versions(7),
            at_ns,
        }
    }

    fn claim_identity_to_stable(
        runtime: &mut Runtime<crate::ports::FileMemoryStore>,
        token: u32,
    ) -> u64 {
        runtime
            .register_identity_value(identity_registration_request(token, 1_000))
            .expect("value registered");
        let mut head = 0;
        for (event_type, to_status, offset, due_offset) in [
            (
                crate::identity_ownership::IdentityEventType::InterpretationUpdated,
                crate::identity_ownership::IdentityValueStatus::CandidateValue,
                100,
                0,
            ),
            (
                crate::identity_ownership::IdentityEventType::TentativelyAccepted,
                crate::identity_ownership::IdentityValueStatus::TentativelyAccepted,
                200,
                50_000,
            ),
            (
                crate::identity_ownership::IdentityEventType::StablyClaimed,
                crate::identity_ownership::IdentityValueStatus::StablyClaimed,
                300,
                60_000,
            ),
        ] {
            let due = if due_offset == 0 {
                0
            } else {
                1_000 + due_offset
            };
            let event = runtime
                .apply_identity_transition(identity_transition_request(
                    token,
                    event_type,
                    to_status,
                    head,
                    1_000 + offset,
                    due,
                ))
                .expect("transition applied");
            head = event.seq;
        }
        head
    }

    #[test]
    fn runtime_identity_journal_persists_and_two_restarts_match() {
        let path = std::env::temp_dir().join(format!(
            "m435-runtime-identity-{}.fasti",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let expected;
        {
            let store = crate::ports::FileMemoryStore::new(&path).unwrap();
            let mut runtime = Runtime::with_store(16, 64, 16, store);
            let head = claim_identity_to_stable(&mut runtime, 10);
            runtime
                .append_identity_narrative(IdentityNarrativeRequest {
                    parent_seq: 0,
                    status: crate::identity_narrative::IdentityNarrativeStatus::Accepted,
                    reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
                    content_token: 700,
                    content_fingerprint: 7_000,
                    value_refs: vec![crate::identity_narrative::IdentityNarrativeValueRef {
                        value_token: 10,
                        claim_event_seq: head,
                    }],
                    fact_refs: vec![800, 801],
                    rollback_to_seq: 0,
                    versions: identity_versions(7),
                    at_ns: 1_400,
                })
                .expect("narrative appended");
            runtime
                .open_identity_conflict(IdentityConflictOpenRequest {
                    value_token: 10,
                    kind:
                        crate::identity_ownership::IdentityConflictKind::AlternativeInterpretation,
                    reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
                    support_refs: vec![911],
                    counter_refs: vec![912],
                    versions: identity_versions(7),
                    at_ns: 1_500,
                })
                .expect("conflict opened");
            runtime
                .resolve_identity_conflict(IdentityConflictResolveRequest {
                    conflict_seq: 1,
                    resolution: crate::identity_ownership::IdentityConflictResolution::LimitScope,
                    reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
                    support_refs: vec![913],
                    counter_refs: vec![],
                    versions: identity_versions(7),
                    at_ns: 1_600,
                })
                .expect("conflict resolved");
            runtime
                .open_identity_migration_review(ModelMigrationReviewRequest {
                    from_versions: identity_versions(7),
                    to_versions: identity_versions(8),
                    input_snapshot_fingerprint: 4_242,
                    affected_value_tokens: vec![10],
                    evidence_refs: vec![921],
                    reason: crate::identity_ownership::IdentityReviewReason::ModelMigration,
                    rollback_narrative_seq: 0,
                    at_ns: 1_700,
                })
                .expect("review opened");
            expected = (
                runtime.identity_registry().clone(),
                runtime.identity_narratives().clone(),
                runtime.identity_migrations().clone(),
            );
        }

        let raw = std::fs::read_to_string(&path).unwrap();
        for prefix in ["IV,", "IE,", "IC,", "IN,", "IT,"] {
            assert!(
                raw.lines().any(|line| line.starts_with(prefix)),
                "missing {prefix} row"
            );
        }

        let first_store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let first = Runtime::with_store(16, 64, 16, first_store);
        let second_store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let second = Runtime::with_store(16, 64, 16, second_store);
        assert_eq!(*first.identity_registry(), expected.0);
        assert_eq!(*first.identity_narratives(), expected.1);
        assert_eq!(*first.identity_migrations(), expected.2);
        assert_eq!(first.identity_registry(), second.identity_registry());
        assert_eq!(first.identity_narratives(), second.identity_narratives());
        assert_eq!(first.identity_migrations(), second.identity_migrations());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn runtime_identity_persistence_failure_rolls_back_the_projection() {
        for mode in [
            crate::ports::FaultMode::Unavailable,
            crate::ports::FaultMode::Corrupted,
            crate::ports::FaultMode::Timeout,
            crate::ports::FaultMode::PartialWrite,
        ] {
            let mut runtime =
                Runtime::with_store(16, 64, 16, crate::ports::FaultingStore::new(mode));
            assert_eq!(
                runtime
                    .register_identity_value(identity_registration_request(10, 1_000))
                    .err(),
                Some(IdentityRegistryError::PersistenceFailed)
            );
            assert!(runtime.identity_registry().is_empty());
            assert!(runtime.identity_narratives().is_empty());
            assert!(runtime.identity_migrations().is_empty());
        }

        let path =
            std::env::temp_dir().join(format!("m435-runtime-atomic-{}.fasti", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut store = crate::ports::FileMemoryStore::new(&path).unwrap();
        store.inject_atomic_replace_failure();
        let mut runtime = Runtime::with_store(16, 64, 16, store);
        assert_eq!(
            runtime
                .register_identity_value(identity_registration_request(10, 1_000))
                .err(),
            Some(IdentityRegistryError::PersistenceFailed)
        );
        assert!(runtime.identity_registry().is_empty());
        if path.exists() {
            let raw = std::fs::read_to_string(&path).unwrap();
            assert!(!raw.lines().any(|line| line.starts_with("IV,")));
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn runtime_identity_domain_error_leaves_no_half_state() {
        let path =
            std::env::temp_dir().join(format!("m435-runtime-domain-{}.fasti", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let mut runtime = Runtime::with_store(16, 64, 16, store);
        runtime
            .register_identity_value(identity_registration_request(10, 1_000))
            .expect("value registered");
        let before = runtime.identity_registry().clone();

        // An expectation cannot jump straight to a stable claim.
        assert_eq!(
            runtime
                .apply_identity_transition(identity_transition_request(
                    10,
                    crate::identity_ownership::IdentityEventType::StablyClaimed,
                    crate::identity_ownership::IdentityValueStatus::StablyClaimed,
                    0,
                    1_100,
                    61_000,
                ))
                .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(*runtime.identity_registry(), before);

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.lines().any(|line| line.starts_with("IV,")));
        assert!(!raw.lines().any(|line| line.starts_with("IE,")));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn runtime_with_plain_store_starts_with_an_empty_identity_projection() {
        let runtime = Runtime::with_plain_store(16, 64, 16, crate::ports::InMemoryStore::new(16));
        assert!(runtime.identity_registry().is_empty());
        assert!(runtime.identity_narratives().is_empty());
        assert!(runtime.identity_migrations().is_empty());
    }

    #[test]
    fn scripted_l6_proposals_enter_only_the_in_memory_candidate_queue() {
        let base = Runtime::new(16, 64, 16);
        let request = l6_test_request(&base);
        let response = crate::l6_model::L6ModelResponse::proposals(
            &request,
            1,
            crate::l6_model::L6ModelHealth::Healthy,
            vec![l6_test_draft()],
        );
        let mut runtime =
            base.with_l6_model(crate::l6_model::ScriptedL6ModelPort::scripted(vec![Ok(
                response,
            )]));

        let report = runtime.tick(0);
        assert!(report.due_lanes.contains(&Some(LaneId::L6Model)));
        assert_eq!(runtime.l6_stats().evaluations, 1);
        assert_eq!(runtime.l6_stats().successful_evaluations, 1);
        assert_eq!(runtime.l6_stats().proposals_submitted, 1);
        assert_eq!(runtime.l6_stats().degradation_count, 0);
        assert_eq!(
            runtime.l6_circuit_state(),
            crate::l6_coordinator::L6CircuitState::Closed
        );
        assert_eq!(runtime.l6_proposal_queue().active_len(), 1);
        let envelope = runtime.l6_proposal_queue().get(1).expect("L6 envelope");
        assert_eq!(
            envelope.source,
            crate::l6_proposal::L6ProposalSourceCategory::ScriptedAdapter
        );
        assert_eq!(envelope.model_version, 1);
        assert_eq!(
            envelope.input_snapshot_fingerprint,
            request.snapshot_fingerprint()
        );
        assert_eq!(runtime.snapshot().memory_len, 0);
        assert_eq!(runtime.snapshot().goal_len, 0);
    }

    #[test]
    fn l6_timeout_circuit_uses_logical_cooldown_and_half_open_recovery_without_blocking_ticks() {
        let failures = vec![Err(crate::l6_model::L6ModelFaultReason::Timeout); 3];
        let mut runtime = Runtime::new(16, 64, 16)
            .with_l6_model(crate::l6_model::ScriptedL6ModelPort::scripted(failures));

        for now_ns in [0, 100_000_000, 200_000_000] {
            let report = runtime.tick(now_ns);
            assert!(report.due_lanes.contains(&Some(LaneId::L6Model)));
            assert_eq!(
                runtime.stats().scheduler_ticks,
                u64::from(now_ns / 100_000_000 + 1)
            );
        }
        assert_eq!(
            runtime.l6_circuit_state(),
            crate::l6_coordinator::L6CircuitState::Open
        );
        assert_eq!(runtime.l6_stats().timeouts, 3);
        assert_eq!(runtime.l6_stats().circuit_openings, 1);

        let skipped = runtime.tick(300_000_000);
        assert!(skipped.due_lanes.contains(&Some(LaneId::L6Model)));
        assert_eq!(runtime.l6_stats().evaluations, 3);
        assert_eq!(runtime.l6_stats().open_circuit_skips, 1);

        let recovered = runtime.tick(500_000_000);
        assert!(recovered.due_lanes.contains(&Some(LaneId::L6Model)));
        assert_eq!(
            runtime.l6_circuit_state(),
            crate::l6_coordinator::L6CircuitState::Closed
        );
        assert_eq!(runtime.l6_stats().half_open_probes, 1);
        assert_eq!(runtime.l6_stats().circuit_recoveries, 1);
        assert_eq!(runtime.l6_stats().abstentions, 1);
        assert!(runtime.l6_proposal_queue().is_empty());
    }

    #[test]
    fn tick_uses_l0_budget_and_reports_queue_depth() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let publisher = runtime.publisher();
        for id in 0..300 {
            publisher
                .publish(Event::new(
                    id,
                    0,
                    MODULE_WORLD,
                    MODULE_NEURAL,
                    KIND_WORLD_ACTION,
                    Payload::default(),
                ))
                .unwrap();
        }

        let report = runtime.tick(0);
        assert_eq!(report.lane, Some(LaneId::L0Reflex));
        assert_eq!(report.budget, 256);
        assert_eq!(report.handled, 256);
        assert_eq!(report.queue_len_before, 300);
        assert_eq!(report.queue_len_after, 44);
        assert!(!report.degraded);
        assert_eq!(runtime.stats().scheduler_ticks, 1);
    }

    #[test]
    fn empty_tick_drains_due_backlog_without_silent_lane_skips() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let report = runtime.tick(0);

        assert_eq!(report.due_lanes.iter().flatten().count(), LaneId::ALL.len());
        assert_eq!(
            report
                .served_lanes
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            LaneId::ALL.to_vec()
        );
        assert_eq!(report.lane, Some(LaneId::L0Reflex));
        assert_eq!(report.budget, 0);
        assert_eq!(report.handled, 0);
    }

    #[test]
    fn l0_keeps_priority_and_backlog_reaches_lower_lanes_after_drain() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let publisher = runtime.publisher();
        for id in 0..300 {
            publisher
                .publish(Event::new(
                    id,
                    0,
                    MODULE_WORLD,
                    MODULE_NEURAL,
                    KIND_WORLD_ACTION,
                    Payload::default(),
                ))
                .unwrap();
        }

        let first = runtime.tick(0);
        assert_eq!(first.lane, Some(LaneId::L0Reflex));
        assert_eq!(first.served_lanes[0], Some(LaneId::L0Reflex));
        assert_eq!(first.served_lanes[1], None);
        assert_eq!(first.handled, 256);
        assert_eq!(first.queue_len_after, 44);
        assert!(first.due_lanes[2..].iter().all(Option::is_some));

        let second = runtime.tick(1_000_000);
        assert_eq!(second.lane, Some(LaneId::L0Reflex));
        assert_eq!(second.handled, 44);
        assert_eq!(second.queue_len_after, 0);
        assert!(second.due_lanes[2..].iter().all(Option::is_some));

        let third = runtime.tick(2_000_000);
        assert_eq!(
            third
                .served_lanes
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            LaneId::ALL.to_vec()
        );
        assert_eq!(third.handled, 0);
        assert_eq!(third.queue_len_after, 0);
    }

    #[test]
    fn tick_degrades_budget_above_high_watermark() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let publisher = runtime.publisher();
        for id in 0..800 {
            publisher
                .publish(Event::new(
                    id,
                    0,
                    MODULE_WORLD,
                    MODULE_NEURAL,
                    KIND_WORLD_ACTION,
                    Payload::default(),
                ))
                .unwrap();
        }

        let report = runtime.tick(0);
        assert!(report.degraded);
        assert_eq!(report.budget, 64);
        assert_eq!(report.handled, 64);
        assert_eq!(report.queue_len_before, 800);
        assert_eq!(report.queue_len_after, 736);
        assert_eq!(runtime.stats().overload_ticks, 1);
    }

    fn memory_promotion_draft(
        content_token: u64,
        ttl_ns: u64,
    ) -> crate::l6_proposal::L6ProposalDraft {
        crate::l6_proposal::L6ProposalDraft {
            source: crate::l6_proposal::L6ProposalSourceCategory::ReplayAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 7,
            confidence_bp: 6_500,
            scope: crate::l6_proposal::L6ProposalScope::Evidence(42),
            ttl_ns,
            payload: crate::l6_proposal::L6ProposalPayload::Memory {
                memory_kind_code: MemoryKind::Episodic.code(),
                content_token,
                strength_bp: 5_000,
                relation_key: 0,
            },
        }
    }

    fn runtime_with_memory_drafts(
        drafts: Vec<crate::l6_proposal::L6ProposalDraft>,
    ) -> Runtime<
        InMemoryStore,
        InMemoryGoalStore,
        InMemoryLearningStore,
        crate::l6_model::ScriptedL6ModelPort,
    > {
        let base = Runtime::new(16, 64, 16);
        let request = l6_test_request(&base);
        let response = crate::l6_model::L6ModelResponse::proposals(
            &request,
            1,
            crate::l6_model::L6ModelHealth::Healthy,
            drafts,
        );
        let mut runtime =
            base.with_l6_model(crate::l6_model::ScriptedL6ModelPort::scripted(vec![Ok(
                response,
            )]));
        runtime.tick(0);
        runtime
    }

    #[test]
    fn runtime_memory_promotion_writes_stable_accepted_event_and_rollback_tombstone() {
        let mut runtime = runtime_with_memory_drafts(vec![memory_promotion_draft(99, 1_000)]);

        let receipt = runtime.promote_memory_proposal(1, 0).unwrap();
        assert_eq!(receipt.memory_id, 1);
        assert_eq!(
            runtime.l6_proposal_queue().get(1).unwrap().disposition,
            L6ProposalDisposition::Accepted
        );
        assert_eq!(runtime.recall_memory(MemoryKind::Episodic, 0, 8).len(), 1);
        let accepted = runtime
            .memory_provenance_events()
            .into_iter()
            .find(|event| event.disposition == StableProvenanceDisposition::Accepted)
            .unwrap();
        assert_eq!(accepted.target_kind, StableTargetKind::Memory);
        assert_eq!(accepted.target_id, u64::from(receipt.memory_id));
        assert_eq!(accepted.envelope_id, 1);
        assert_eq!(accepted.evidence_refs, vec![42]);

        let rollback = runtime
            .rollback_memory_promotion(receipt.rollback_id, vec![77], StableGateReason::None)
            .unwrap();
        assert_eq!(rollback.rollback_to_seq, accepted.seq);
        assert_eq!(
            runtime.l6_proposal_queue().get(1).unwrap().disposition,
            L6ProposalDisposition::RolledBack
        );
        assert!(runtime.recall_memory(MemoryKind::Episodic, 0, 8).is_empty());
        let rolled_back = runtime
            .memory_provenance_events()
            .into_iter()
            .find(|event| event.disposition == StableProvenanceDisposition::RolledBack)
            .unwrap();
        assert_eq!(rolled_back.target_id, u64::from(receipt.memory_id));
        assert_eq!(rolled_back.counter_seq, accepted.seq);
        assert_eq!(rolled_back.evidence_refs, vec![77]);
    }

    #[test]
    fn runtime_memory_terminal_dispositions_persist_without_creating_memory() {
        let mut runtime = runtime_with_memory_drafts(vec![
            memory_promotion_draft(101, 1_000),
            memory_promotion_draft(102, 1_000),
            memory_promotion_draft(103, 1),
        ]);

        let held = runtime
            .hold_memory_proposal(1, StableGateReason::SnapshotExpired)
            .unwrap();
        assert_eq!(held.disposition, L6ProposalDisposition::Held);
        let countered = runtime
            .counter_memory_proposal(2, StableGateReason::MissingCounterEvidence, vec![88])
            .unwrap();
        assert_eq!(countered.disposition, L6ProposalDisposition::Countered);
        let expired = runtime.sweep_expired_memory_proposals(1).unwrap();
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].disposition, L6ProposalDisposition::Expired);

        assert_eq!(runtime.snapshot().memory_len, 0);
        let dispositions = runtime
            .memory_provenance_events()
            .iter()
            .map(|event| event.disposition)
            .collect::<Vec<_>>();
        assert_eq!(
            dispositions,
            vec![
                StableProvenanceDisposition::Held,
                StableProvenanceDisposition::Countered,
                StableProvenanceDisposition::Expired,
            ]
        );
        assert!(runtime
            .memory_provenance_events()
            .iter()
            .all(|event| event.target_kind == StableTargetKind::None));
    }

    #[test]
    fn runtime_rejects_non_memory_promotion_and_public_accept_stays_forbidden() {
        let draft = crate::l6_proposal::L6ProposalDraft {
            source: crate::l6_proposal::L6ProposalSourceCategory::ScriptedAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![42],
            parent_event_id: 7,
            confidence_bp: 5_000,
            scope: crate::l6_proposal::L6ProposalScope::CurrentTick,
            ttl_ns: 1_000,
            payload: crate::l6_proposal::L6ProposalPayload::Goal {
                goal_kind_code: GoalKind::Safety.code(),
                origin_evidence_id: 42,
                target_value: 10,
                urgency_bp: 5_000,
            },
        };
        let mut runtime = runtime_with_memory_drafts(vec![draft]);

        assert_eq!(
            runtime.promote_memory_proposal(1, 0),
            Err(RuntimeMemoryPromotionError::KindNotEnabled)
        );
        assert_eq!(runtime.snapshot().memory_len, 0);
        assert_eq!(
            runtime.l6_proposal_queue().get(1).unwrap().disposition,
            L6ProposalDisposition::Pending
        );
    }

    #[test]
    fn runtime_promotion_still_rejects_a_semantically_stale_snapshot() {
        let mut runtime = runtime_with_memory_drafts(vec![memory_promotion_draft(150, 1_000)]);
        runtime.inject_world_event(0.2, 50);
        runtime.pump();

        assert_eq!(
            runtime.promote_memory_proposal(1, 0),
            Err(RuntimeMemoryPromotionError::SnapshotExpired)
        );
        assert_eq!(
            runtime.l6_proposal_queue().get(1).unwrap().disposition,
            L6ProposalDisposition::Pending
        );
        assert!(runtime.memory_provenance_events().is_empty());
    }

    #[test]
    fn hygiene_report_starts_zero_without_a_score_or_personality_label() {
        let runtime = Runtime::new(16, 64, 16);
        let report = runtime.stable_provenance_hygiene_report();
        assert_eq!(report.total_events, 0);
        assert_eq!(
            report.queue.capacity,
            crate::l6_proposal::L6_MAX_PROPOSALS as u64
        );
        assert_eq!(
            report.queue.terminal_audit_capacity,
            crate::l6_proposal::L6_MAX_TERMINAL_AUDIT as u64
        );
        assert_eq!(report.queue.current_len, 0);
        assert_eq!(report.learning.entries, 0);
        assert_eq!(report.rollback_tombstones, 0);
        assert_eq!(report.migration_failures, 0);
        assert_eq!(report.domain_reports.len(), 4);
    }

    #[test]
    fn hygiene_report_aggregates_promotion_rollback_queue_and_learning_counts() {
        let mut runtime = runtime_with_memory_drafts(vec![memory_promotion_draft(99, 1_000)]);
        let receipt = runtime.promote_memory_proposal(1, 0).unwrap();
        let application = runtime
            .learning
            .apply_with_rate(
                &LearningFeedback {
                    outcome_id: 1,
                    time_ns: 1,
                    action_kind: ActionKind::Observe,
                    goal_kind: Some(GoalKind::Safety),
                    threat_bp: 0,
                    uncertainty_bp: 0,
                    energy_bp: 8_000,
                    maintenance_bp: 0,
                    reward_bp: -300,
                    success: false,
                },
                LearningRateProfile::default(),
            )
            .unwrap();
        assert!(application.update.is_some());

        runtime
            .rollback_memory_promotion(receipt.rollback_id, Vec::new(), StableGateReason::None)
            .unwrap();
        let report = runtime.stable_provenance_hygiene_report();

        assert_eq!(report.total_events, 2);
        assert_eq!(
            report.disposition_counts[StableProvenanceDisposition::Accepted.code() as usize],
            1
        );
        assert_eq!(
            report.disposition_counts[StableProvenanceDisposition::RolledBack.code() as usize],
            1
        );
        assert_eq!(report.rollback_events, 1);
        assert_eq!(report.rollback_success, 1);
        assert_eq!(report.rollback_inconsistencies, 0);
        assert_eq!(report.orphan_journal_events, 0);
        assert_eq!(report.rollback_tombstones, 1);
        assert_eq!(report.queue.current_len, 1);
        assert_eq!(report.queue.active_len, 0);
        assert_eq!(report.queue.terminal_len, 1);
        assert_eq!(report.queue.rolled_back, 1);
        assert_eq!(report.learning.entries, 1);
        assert_eq!(report.learning.attempts, 1);
        assert_eq!(report.learning.updates, 1);
        assert_eq!(report.learning.fast_error_sample_count, 1);
        assert_eq!(report.learning.slow_error_sample_count, 1);
        assert!(report.learning.fast_error_sum_bp > 0 || report.learning.slow_error_sum_bp > 0);
    }

    #[test]
    fn file_runtime_promotion_rollback_survives_reopen_and_restores_tombstone_view() {
        let path = std::env::temp_dir().join(format!(
            "m42a-runtime-promotion-{}.fasti",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let rollback_id;
        let memory_id;
        {
            let store = crate::ports::FileMemoryStore::new(&path).unwrap();
            let base = Runtime::with_store(16, 64, 16, store);
            let request = {
                let snapshot = crate::l6_model::L6ReadOnlySnapshot::new(
                    0,
                    base.snapshot(),
                    base.self_model_snapshot(),
                    base.other_model_snapshot(),
                    base.social_mirror_snapshot(),
                );
                crate::l6_model::L6ModelRequest::new(snapshot, 2, 1)
            };
            let response = crate::l6_model::L6ModelResponse::proposals(
                &request,
                1,
                crate::l6_model::L6ModelHealth::Healthy,
                vec![memory_promotion_draft(199, 1_000)],
            );
            let mut runtime = base.with_l6_model(crate::l6_model::ScriptedL6ModelPort::scripted(
                vec![Ok(response)],
            ));
            runtime.tick(0);
            let receipt = runtime.promote_memory_proposal(1, 0).unwrap();
            rollback_id = receipt.rollback_id;
            memory_id = receipt.memory_id;
            runtime
                .rollback_memory_promotion(rollback_id, Vec::new(), StableGateReason::None)
                .unwrap();
        }

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("FASTI-MEMORY-V4"));
        assert!(raw.contains(&format!(",{memory_id},")));
        let store = crate::ports::FileMemoryStore::new(&path).unwrap();
        let mut restored = Runtime::with_store(16, 64, 16, store);
        assert_eq!(restored.restore_memory().unwrap(), 1);
        assert!(restored
            .recall_memory(MemoryKind::Episodic, 0, 8)
            .is_empty());
        assert!(restored.l6_proposal_queue().is_empty());
        assert!(restored
            .memory_provenance_events()
            .iter()
            .any(
                |event| event.disposition == StableProvenanceDisposition::RolledBack
                    && event.target_id == u64::from(memory_id)
            ));
        let _ = std::fs::remove_file(&path);
    }

    type ScriptedIdentityRuntime = Runtime<
        crate::ports::InMemoryStore,
        crate::goal_store::InMemoryGoalStore,
        crate::learning_store::InMemoryLearningStore,
        crate::l6_model::ScriptedL6ModelPort,
    >;

    fn identity_runtime(model_version: u64) -> ScriptedIdentityRuntime {
        Runtime::with_store(16, 64, 16, crate::ports::InMemoryStore::new(16)).with_l6_model(
            crate::l6_model::ScriptedL6ModelPort::new(
                model_version,
                std::collections::VecDeque::new(),
            ),
        )
    }

    fn identity_registration_request_with(
        token: u32,
        kind: crate::identity_ownership::IdentityValueKind,
        scope: crate::identity_ownership::IdentityScopeCode,
        model_version: u64,
        created_at_ns: u64,
    ) -> IdentityValueRegistrationRequest {
        IdentityValueRegistrationRequest {
            value_token: token,
            content_token: 100 + u64::from(token),
            content_fingerprint: 1_000 + u64::from(token),
            kind,
            initial_status: crate::identity_ownership::IdentityValueStatus::ExternalExpectation,
            source: crate::stable_provenance::StableProvenanceSource::LanguageOtherMessage,
            source_ref: 200,
            scope,
            scope_ref: 300,
            evidence_refs: vec![400, 401],
            understanding: None,
            parent_event_id: 500,
            confidence_bp: 3_000,
            versions: identity_versions(model_version),
            created_at_ns,
            expires_at_ns: 0,
        }
    }

    fn claim_identity_with(
        runtime: &mut ScriptedIdentityRuntime,
        token: u32,
        kind: crate::identity_ownership::IdentityValueKind,
        scope: crate::identity_ownership::IdentityScopeCode,
        model_version: u64,
        review_due_at_ns: u64,
    ) -> u64 {
        runtime
            .register_identity_value(identity_registration_request_with(
                token,
                kind,
                scope,
                model_version,
                1_000,
            ))
            .expect("value registered");
        let mut head = 0;
        for (event_type, to_status, offset, due) in [
            (
                crate::identity_ownership::IdentityEventType::InterpretationUpdated,
                crate::identity_ownership::IdentityValueStatus::CandidateValue,
                100,
                0,
            ),
            (
                crate::identity_ownership::IdentityEventType::TentativelyAccepted,
                crate::identity_ownership::IdentityValueStatus::TentativelyAccepted,
                200,
                50_000,
            ),
            (
                crate::identity_ownership::IdentityEventType::StablyClaimed,
                crate::identity_ownership::IdentityValueStatus::StablyClaimed,
                300,
                review_due_at_ns,
            ),
        ] {
            let mut request = identity_transition_request(
                token,
                event_type,
                to_status,
                head,
                1_000 + offset,
                if due == 0 { 0 } else { 1_000 + due },
            );
            request.scope = scope;
            request.versions = identity_versions(model_version);
            if due == review_due_at_ns && due != 0 {
                request.review_due_at_ns = review_due_at_ns;
            }
            let event = runtime
                .apply_identity_transition(request)
                .expect("transition applied");
            head = event.seq;
        }
        head
    }

    #[test]
    fn identity_hint_is_neutral_without_a_registry_or_a_provable_scope() {
        let runtime = identity_runtime(7);
        assert_eq!(
            runtime.identity_decision_scope(),
            crate::identity_ownership::IdentityScopeCode::Unspecified
        );
        for scope in [
            crate::identity_ownership::IdentityScopeCode::Unspecified,
            crate::identity_ownership::IdentityScopeCode::SandboxDomain,
            crate::identity_ownership::IdentityScopeCode::SocialContext,
        ] {
            let hint = runtime.identity_decision_hint(scope);
            assert!(hint.is_neutral());
            assert_eq!(hint.reason, IdentityHintReason::NeutralDefault);
            assert_eq!(hint.slot_bp(ActionKind::Observe), 0);
        }

        let sandboxed =
            identity_runtime(7).with_sandbox(crate::sandbox::DeterministicSandbox::new());
        assert_eq!(
            sandboxed.identity_decision_scope(),
            crate::identity_ownership::IdentityScopeCode::SandboxDomain
        );
    }

    #[test]
    fn identity_hint_activates_for_a_qualified_stable_claim() {
        let scope = crate::identity_ownership::IdentityScopeCode::SandboxDomain;
        let mut runtime = identity_runtime(7);
        claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            scope,
            7,
            1_000_000_000,
        );

        let hint = runtime.identity_decision_hint(scope);
        assert!(hint.active);
        assert_eq!(hint.reason, IdentityHintReason::Active);
        assert_eq!(hint.stable_count, 1);
        assert_eq!(hint.value_tokens[0], 10);
        assert_eq!(hint.model_version, 7);
        assert_eq!(
            hint.slot_bp(ActionKind::Observe),
            IDENTITY_VALUE_CONSISTENCY_BP
        );
        assert_eq!(
            hint.slot_bp(ActionKind::RequestConfirmation),
            IDENTITY_VALUE_CONSISTENCY_BP
        );
        assert_eq!(hint.slot_bp(ActionKind::AdvanceGoal), 0);
        assert_eq!(hint.slot_bp(ActionKind::Wait), 0);
        assert!(hint.consistency_bp <= IDENTITY_CONSISTENCY_CAP_BP);

        // 目标优先级与自我描述不映射到任何动作槽：提示生效但对决策零影响。
        let mut other = identity_runtime(7);
        claim_identity_with(
            &mut other,
            20,
            crate::identity_ownership::IdentityValueKind::GoalPriority,
            scope,
            7,
            1_000_000_000,
        );
        let other_hint = other.identity_decision_hint(scope);
        assert!(other_hint.active);
        assert_eq!(other_hint.consistency_bp, 0);
        assert!(other_hint.is_neutral());
    }

    #[test]
    fn identity_hint_is_neutral_for_scope_mismatch_and_unclaimed_values() {
        let mut runtime = identity_runtime(7);
        claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            crate::identity_ownership::IdentityScopeCode::SandboxDomain,
            7,
            1_000_000_000,
        );
        let mismatch = runtime
            .identity_decision_hint(crate::identity_ownership::IdentityScopeCode::SocialContext);
        assert!(mismatch.is_neutral());
        assert_eq!(mismatch.reason, IdentityHintReason::ScopeMismatch);

        let mut unclaimed = identity_runtime(7);
        unclaimed
            .register_identity_value(identity_registration_request_with(
                10,
                crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
                crate::identity_ownership::IdentityScopeCode::SandboxDomain,
                7,
                1_000,
            ))
            .expect("value registered");
        let hint = unclaimed
            .identity_decision_hint(crate::identity_ownership::IdentityScopeCode::SandboxDomain);
        assert!(hint.is_neutral());
        assert_eq!(hint.reason, IdentityHintReason::NoStableValue);
    }

    #[test]
    fn identity_hint_is_neutral_while_a_conflict_is_open_or_dissent_survives() {
        let scope = crate::identity_ownership::IdentityScopeCode::SandboxDomain;
        let mut runtime = identity_runtime(7);
        claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            scope,
            7,
            1_000_000_000,
        );
        runtime
            .open_identity_conflict(IdentityConflictOpenRequest {
                value_token: 10,
                kind: crate::identity_ownership::IdentityConflictKind::AlternativeInterpretation,
                reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
                support_refs: vec![911],
                counter_refs: vec![912],
                versions: identity_versions(7),
                at_ns: 1_500,
            })
            .expect("conflict opened");
        let open = runtime.identity_decision_hint(scope);
        assert!(open.is_neutral());
        assert_eq!(open.reason, IdentityHintReason::ConflictActive);

        runtime
            .resolve_identity_conflict(IdentityConflictResolveRequest {
                conflict_seq: 1,
                resolution: crate::identity_ownership::IdentityConflictResolution::RetainPlurality,
                reason: crate::identity_ownership::IdentityReviewReason::NewEvidence,
                support_refs: vec![913],
                counter_refs: vec![],
                versions: identity_versions(7),
                at_ns: 1_600,
            })
            .expect("conflict resolved");
        let dissent = runtime.identity_decision_hint(scope);
        assert!(dissent.is_neutral());
        assert_eq!(dissent.reason, IdentityHintReason::ConflictActive);
    }

    #[test]
    fn identity_hint_is_neutral_when_the_review_is_due() {
        let scope = crate::identity_ownership::IdentityScopeCode::SandboxDomain;
        let mut runtime = identity_runtime(7);
        claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            scope,
            7,
            1_301,
        );
        assert!(runtime.identity_decision_hint(scope).active);
        runtime.advance_ns(2_000);
        let due = runtime.identity_decision_hint(scope);
        assert!(due.is_neutral());
        assert_eq!(due.reason, IdentityHintReason::ReviewDue);
    }

    #[test]
    fn identity_hint_is_neutral_for_a_pending_migration_or_a_stale_model() {
        let scope = crate::identity_ownership::IdentityScopeCode::SandboxDomain;
        let mut runtime = identity_runtime(7);
        let head = claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            scope,
            7,
            1_000_000_000,
        );
        assert!(head > 0);
        runtime
            .open_identity_migration_review(ModelMigrationReviewRequest {
                from_versions: identity_versions(7),
                to_versions: identity_versions(8),
                input_snapshot_fingerprint: 4_242,
                affected_value_tokens: vec![10],
                evidence_refs: vec![921],
                reason: crate::identity_ownership::IdentityReviewReason::ModelMigration,
                rollback_narrative_seq: 0,
                at_ns: 1_700,
            })
            .expect("review opened");
        let pending = runtime.identity_decision_hint(scope);
        assert!(pending.is_neutral());
        assert_eq!(pending.reason, IdentityHintReason::MigrationPending);

        let mut stale = identity_runtime(1);
        claim_identity_with(
            &mut stale,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            scope,
            7,
            1_000_000_000,
        );
        let hint = stale.identity_decision_hint(scope);
        assert!(hint.is_neutral());
        assert_eq!(hint.reason, IdentityHintReason::ModelVersionStale);
        assert_eq!(hint.model_version, 1);
    }

    #[test]
    fn identity_hint_projection_is_read_only_and_deterministic() {
        let scope = crate::identity_ownership::IdentityScopeCode::SandboxDomain;
        let script = |runtime: &mut ScriptedIdentityRuntime| {
            claim_identity_with(
                runtime,
                10,
                crate::identity_ownership::IdentityValueKind::SafetyBound,
                scope,
                7,
                1_000_000_000,
            );
        };
        let mut first = identity_runtime(7);
        script(&mut first);
        let registry_before = first.identity_registry().clone();
        let migrations_before = first.identity_migrations().clone();
        let narratives_before = first.identity_narratives().clone();
        let hint = first.identity_decision_hint(scope);
        let hint_again = first.identity_decision_hint(scope);
        assert_eq!(hint, hint_again);
        assert_eq!(*first.identity_registry(), registry_before);
        assert_eq!(*first.identity_migrations(), migrations_before);
        assert_eq!(*first.identity_narratives(), narratives_before);
        assert_eq!(
            hint.slot_bp(ActionKind::MitigateThreat),
            IDENTITY_VALUE_CONSISTENCY_BP
        );
        assert_eq!(
            hint.slot_bp(ActionKind::Maintain),
            IDENTITY_VALUE_CONSISTENCY_BP
        );

        let mut second = identity_runtime(7);
        script(&mut second);
        assert_eq!(second.identity_decision_hint(scope), hint);
    }

    #[test]
    fn decision_context_is_neutral_without_a_current_other_event() {
        let mut runtime = Runtime::new(32, 256, 32);
        runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
            .expect("world envelope admitted");
        runtime.pump();
        assert_eq!(runtime.other_model_snapshot().identities.len(), 1);

        // M44.4：历史里存在他者，但当前 tick 没有他者事件 → 关系引用必须中性。
        assert!(runtime.scoped_other_relationship(None).is_none());
        let context = runtime.decision_context(0, false, None);
        assert!(context.other_relationship.is_none());
    }

    #[test]
    fn decision_context_scopes_the_relationship_to_the_current_other() {
        let mut runtime = Runtime::new(32, 256, 32);
        for observer_id in [23u16, 24u16] {
            runtime
                .inject_world_envelope(WorldInputRequest::other(observer_id, 0.0, 602, 77))
                .expect("world envelope admitted");
            runtime.pump();
        }
        let key_a = other_relation_key(23, WorldObserverRole::Other.code());
        let key_b = other_relation_key(24, WorldObserverRole::Other.code());
        let key_unknown = other_relation_key(99, WorldObserverRole::Other.code());

        let scoped_a = runtime
            .decision_context(0, false, Some(key_a))
            .other_relationship
            .map(|relationship| relationship.relation_key);
        assert_eq!(scoped_a, Some(key_a));

        let scoped_b = runtime
            .decision_context(0, false, Some(key_b))
            .other_relationship
            .map(|relationship| relationship.relation_key);
        assert_eq!(scoped_b, Some(key_b));

        // 当前事件来自尚未建模的他者：保持中性，不回落到任何历史他者。
        assert!(runtime
            .decision_context(0, false, Some(key_unknown))
            .other_relationship
            .is_none());
        assert!(runtime
            .scoped_other_relationship(Some(key_unknown))
            .is_none());
    }

    #[test]
    fn mirror_rebuild_boundary_reports_the_identity_scope_jump() {
        let mut runtime = Runtime::new(32, 256, 32);
        let mut last_event_id = 0;
        for index in 0..7u16 {
            let event = runtime
                .inject_world_envelope(WorldInputRequest::other(
                    23,
                    0.0,
                    u64::from(600 + index),
                    77 + u32::from(index),
                ))
                .expect("world envelope admitted");
            runtime.pump();
            last_event_id = event.id;
        }
        assert!(runtime.record_other_counter(23, 608, last_event_id));
        assert!(runtime.record_social_mirror(
            23,
            crate::social_mirror::MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::from(last_event_id),
            last_event_id,
        ));
        assert_eq!(
            runtime.identity_decision_scope(),
            crate::identity_ownership::IdentityScopeCode::SocialContext
        );
        let before = runtime.stats();

        runtime.rebuild_social_mirror();

        assert_eq!(
            runtime.identity_decision_scope(),
            crate::identity_ownership::IdentityScopeCode::Unspecified
        );
        let jump = *runtime.identity_scope_jump_report();
        assert!(jump.jumped);
        assert_eq!(
            jump.from_code,
            crate::identity_ownership::IdentityScopeCode::SocialContext.code()
        );
        assert_eq!(
            jump.to_code,
            crate::identity_ownership::IdentityScopeCode::Unspecified.code()
        );
        assert_ne!(
            jump.reason_mask & crate::identity_scope_jump::IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED,
            0
        );
        assert_ne!(
            jump.reason_mask & crate::identity_scope_jump::IDENTITY_SCOPE_MIRROR_NOT_PERSISTED,
            0
        );
        assert_ne!(
            jump.reason_mask & crate::identity_scope_jump::IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED,
            0
        );
        assert_eq!(
            jump.reason_mask & crate::identity_scope_jump::IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED,
            0
        );

        let after = runtime.stats();
        assert_eq!(
            after.identity_scope_boundaries,
            before.identity_scope_boundaries + 1
        );
        assert_eq!(after.identity_scope_jumps, before.identity_scope_jumps + 1);
        assert_ne!(
            after.identity_scope_reason_union
                & crate::identity_scope_jump::IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED,
            0
        );
        // 检测只读：重复读取报告不改变任何计数。
        assert_eq!(*runtime.identity_scope_jump_report(), jump);
        assert_eq!(
            runtime.stats().identity_scope_boundaries,
            after.identity_scope_boundaries
        );
    }

    #[test]
    fn rebuild_boundary_counts_stable_values_suppressed_by_the_new_scope() {
        let mut runtime = identity_runtime(7);
        claim_identity_with(
            &mut runtime,
            10,
            crate::identity_ownership::IdentityValueKind::EvidenceIntegrity,
            crate::identity_ownership::IdentityScopeCode::SocialContext,
            7,
            1_000_000_000,
        );

        runtime.rebuild_social_mirror();

        let jump = *runtime.identity_scope_jump_report();
        assert_eq!(
            jump.to_code,
            crate::identity_ownership::IdentityScopeCode::Unspecified.code()
        );
        assert_eq!(jump.stable_values, 1);
        assert_eq!(jump.suppressed_values, 1);
        assert_ne!(
            jump.reason_mask & crate::identity_scope_jump::IDENTITY_SCOPE_VALUES_SUPPRESSED,
            0
        );
        // 只读：注册表不被检测改动。
        assert_eq!(runtime.identity_registry().len(), 1);
    }
}
