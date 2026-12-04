use std::cmp::Ordering;

use crate::action::{ActionCandidate, ActionGate};
use crate::goal::GoalKind;
use crate::learning::{LearningHint, ACTION_SLOTS};

pub const DEFAULT_MAX_DEPTH: usize = 3;
pub const DEFAULT_MAX_NODES: usize = 64;
pub const DEFAULT_SWITCH_COST_BP: u16 = 1_500;
pub const DEFAULT_MIN_EXECUTE_BP: u16 = 1_000;
pub const DEFAULT_EXPLORATION_SEED: u64 = 0xFA57_1200_0000_0001;
pub const DEFAULT_EXPLORATION_RATE_BP: u16 = 500;
pub const DEFAULT_HIGH_AMBIGUITY_BP: u16 = 8_000;
pub const DEFAULT_HIGH_CONSEQUENCE_BP: u16 = 5_000;
pub const SOMATIC_FATIGUE_GOAL_BLOCK_BP: u16 = 7_000;
pub const SOMATIC_SLEEP_GOAL_BLOCK_BP: u16 = 8_000;
pub const SOMATIC_INTEGRITY_MAINTAIN_TRIGGER_BP: u16 = 8_000;
pub const SOMATIC_INTEGRITY_RISK_BLOCK_BP: u16 = 8_000;
pub const SOMATIC_SLEEP_RECOVERY_TRIGGER_ENERGY_BP: u16 = 3_000;
pub const SOMATIC_SLEEP_RECOVERY_VALUE_BP: u16 = 1_500;
pub const SOMATIC_SLEEP_ENERGY_DELTA_BP: u16 = 2_500;
pub const SOMATIC_HIGH_RISK_THRESHOLD: f32 = 0.2;
pub const ENDOCRINE_HPA_HOME_BP: u16 = 1_000;
pub const ENDOCRINE_SOCIAL_HOME_BP: u16 = 5_000;
pub const MIN_HPA_RISK_THRESHOLD: f32 = 0.1;
pub const MIN_SOCIAL_RISK_THRESHOLD: f32 = 0.15;
pub const SOMATIC_INTEGRITY_MAINTAIN_BONUS_BP: u16 = 3_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LedgerKind {
    Goal = 0,
    Information = 1,
    Capability = 2,
    Maintenance = 3,
    Relationship = 4,
    Consistency = 5,
    RiskCost = 6,
    ResourceCost = 7,
}

impl LedgerKind {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Goal,
        Self::Information,
        Self::Capability,
        Self::Maintenance,
        Self::Relationship,
        Self::Consistency,
        Self::RiskCost,
        Self::ResourceCost,
    ];

    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Goal),
            1 => Some(Self::Information),
            2 => Some(Self::Capability),
            3 => Some(Self::Maintenance),
            4 => Some(Self::Relationship),
            5 => Some(Self::Consistency),
            6 => Some(Self::RiskCost),
            7 => Some(Self::ResourceCost),
            _ => None,
        }
    }

    pub const fn is_cost(self) -> bool {
        matches!(self, Self::RiskCost | Self::ResourceCost)
    }

    pub const fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ValueLedgers {
    pub goal_bp: u16,
    pub information_bp: u16,
    pub capability_bp: u16,
    pub maintenance_bp: u16,
    pub relationship_bp: u16,
    pub consistency_bp: u16,
    pub risk_cost_bp: u16,
    pub resource_cost_bp: u16,
}

impl ValueLedgers {
    pub const fn new(
        goal_bp: u16,
        information_bp: u16,
        capability_bp: u16,
        maintenance_bp: u16,
        relationship_bp: u16,
        consistency_bp: u16,
        risk_cost_bp: u16,
        resource_cost_bp: u16,
    ) -> Self {
        Self {
            goal_bp,
            information_bp,
            capability_bp,
            maintenance_bp,
            relationship_bp,
            consistency_bp,
            risk_cost_bp,
            resource_cost_bp,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.goal_bp <= 10_000
            && self.information_bp <= 10_000
            && self.capability_bp <= 10_000
            && self.maintenance_bp <= 10_000
            && self.relationship_bp <= 10_000
            && self.consistency_bp <= 10_000
            && self.risk_cost_bp <= 10_000
            && self.resource_cost_bp <= 10_000
    }

    pub const fn get(self, kind: LedgerKind) -> u16 {
        match kind {
            LedgerKind::Goal => self.goal_bp,
            LedgerKind::Information => self.information_bp,
            LedgerKind::Capability => self.capability_bp,
            LedgerKind::Maintenance => self.maintenance_bp,
            LedgerKind::Relationship => self.relationship_bp,
            LedgerKind::Consistency => self.consistency_bp,
            LedgerKind::RiskCost => self.risk_cost_bp,
            LedgerKind::ResourceCost => self.resource_cost_bp,
        }
    }

    pub fn add_assign(&mut self, other: Self) {
        self.goal_bp = self.goal_bp.saturating_add(other.goal_bp).min(10_000);
        self.information_bp = self
            .information_bp
            .saturating_add(other.information_bp)
            .min(10_000);
        self.capability_bp = self
            .capability_bp
            .saturating_add(other.capability_bp)
            .min(10_000);
        self.maintenance_bp = self
            .maintenance_bp
            .saturating_add(other.maintenance_bp)
            .min(10_000);
        self.relationship_bp = self
            .relationship_bp
            .saturating_add(other.relationship_bp)
            .min(10_000);
        self.consistency_bp = self
            .consistency_bp
            .saturating_add(other.consistency_bp)
            .min(10_000);
        self.risk_cost_bp = self
            .risk_cost_bp
            .saturating_add(other.risk_cost_bp)
            .min(10_000);
        self.resource_cost_bp = self
            .resource_cost_bp
            .saturating_add(other.resource_cost_bp)
            .min(10_000);
    }

    pub fn with_switch_cost(mut self, switch_cost_bp: u16) -> Self {
        self.resource_cost_bp = self
            .resource_cost_bp
            .saturating_add(switch_cost_bp)
            .min(10_000);
        self
    }

    pub fn total_benefit(self) -> u16 {
        self.goal_bp
            .saturating_add(self.information_bp)
            .saturating_add(self.capability_bp)
            .saturating_add(self.maintenance_bp)
            .saturating_add(self.relationship_bp)
            .saturating_add(self.consistency_bp)
            .min(10_000)
    }

    pub fn dominates(self, other: Self) -> bool {
        let mut strictly_better = false;
        for kind in LedgerKind::ALL {
            let left = self.get(kind);
            let right = other.get(kind);
            let left_better = if kind.is_cost() {
                left < right
            } else {
                left > right
            };
            let right_better = if kind.is_cost() {
                right < left
            } else {
                right > left
            };
            if right_better {
                return false;
            }
            strictly_better |= left_better;
        }
        strictly_better
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArbitrationPolicy {
    pub order: [LedgerKind; LedgerKind::COUNT],
}

impl Default for ArbitrationPolicy {
    fn default() -> Self {
        Self {
            order: [
                LedgerKind::Goal,
                LedgerKind::Information,
                LedgerKind::Maintenance,
                LedgerKind::Capability,
                LedgerKind::Relationship,
                LedgerKind::Consistency,
                LedgerKind::RiskCost,
                LedgerKind::ResourceCost,
            ],
        }
    }
}

impl ArbitrationPolicy {
    pub fn compare(&self, left: ValueLedgers, right: ValueLedgers) -> Ordering {
        for kind in self.order {
            let left_value = left.get(kind);
            let right_value = right.get(kind);
            let ordering = if kind.is_cost() {
                left_value.cmp(&right_value)
            } else {
                right_value.cmp(&left_value)
            };
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        Ordering::Equal
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanState {
    pub goal_progress_bp: u16,
    pub threat_bp: u16,
    pub uncertainty_bp: u16,
    pub energy_bp: u16,
    pub maintenance_bp: u16,
    pub fatigue_bp: u16,
    pub sleep_pressure_bp: u16,
    pub integrity_bp: u16,
    pub hpa_bp: u16,
    pub social_bp: u16,
    pub evidence: u64,
}

impl PlanState {
    pub fn endocrine_risk_threshold(&self) -> f32 {
        let hpa_excess = self.hpa_bp.saturating_sub(ENDOCRINE_HPA_HOME_BP).min(9_000);
        let hpa_threshold = SOMATIC_HIGH_RISK_THRESHOLD
            - hpa_excess as f32 / 9_000.0 * (SOMATIC_HIGH_RISK_THRESHOLD - MIN_HPA_RISK_THRESHOLD);
        let social_excess = self
            .social_bp
            .saturating_sub(ENDOCRINE_SOCIAL_HOME_BP)
            .min(5_000);
        let social_threshold = SOMATIC_HIGH_RISK_THRESHOLD
            - social_excess as f32 / 5_000.0
                * (SOMATIC_HIGH_RISK_THRESHOLD - MIN_SOCIAL_RISK_THRESHOLD);
        hpa_threshold.min(social_threshold)
    }

    pub const fn with_energy(energy_bp: u16) -> Self {
        Self {
            goal_progress_bp: 0,
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp,
            maintenance_bp: 0,
            fatigue_bp: 0,
            sleep_pressure_bp: 0,
            integrity_bp: 10_000,
            hpa_bp: ENDOCRINE_HPA_HOME_BP,
            social_bp: ENDOCRINE_SOCIAL_HOME_BP,
            evidence: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StateEffect {
    pub goal_progress_delta: i16,
    pub threat_delta: i16,
    pub uncertainty_delta: i16,
    pub energy_delta: i16,
    pub maintenance_delta: i16,
    pub evidence_delta: u64,
}

impl StateEffect {
    pub fn apply(self, state: PlanState) -> PlanState {
        PlanState {
            goal_progress_bp: apply_delta(state.goal_progress_bp, self.goal_progress_delta),
            threat_bp: apply_delta(state.threat_bp, self.threat_delta),
            uncertainty_bp: apply_delta(state.uncertainty_bp, self.uncertainty_delta),
            energy_bp: apply_delta(state.energy_bp, self.energy_delta),
            maintenance_bp: apply_delta(state.maintenance_bp, self.maintenance_delta),
            fatigue_bp: state.fatigue_bp,
            sleep_pressure_bp: state.sleep_pressure_bp,
            integrity_bp: state.integrity_bp,
            hpa_bp: state.hpa_bp,
            social_bp: state.social_bp,
            evidence: state.evidence.saturating_add(self.evidence_delta),
        }
    }
}

fn apply_delta(value: u16, delta: i16) -> u16 {
    if delta >= 0 {
        value.saturating_add(delta as u16).min(10_000)
    } else {
        value.saturating_sub(delta.unsigned_abs() as u16)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalContext {
    pub id: u64,
    pub kind: GoalKind,
    pub priority_bp: u16,
    pub progress_bp: u16,
    pub review_at_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Observe = 0,
    AdvanceGoal = 1,
    MitigateThreat = 2,
    Maintain = 3,
    RequestConfirmation = 4,
    Wait = 5,
    Sleep = 6,
    AbandonGoal = 7,
}

impl ActionKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Observe),
            1 => Some(Self::AdvanceGoal),
            2 => Some(Self::MitigateThreat),
            3 => Some(Self::Maintain),
            4 => Some(Self::RequestConfirmation),
            5 => Some(Self::Wait),
            6 => Some(Self::Sleep),
            7 => Some(Self::AbandonGoal),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::AdvanceGoal => "advance_goal",
            Self::MitigateThreat => "mitigate_threat",
            Self::Maintain => "maintain",
            Self::RequestConfirmation => "request_confirmation",
            Self::Wait => "wait",
            Self::Sleep => "sleep",
            Self::AbandonGoal => "abandon_goal",
        }
    }

    pub const fn primary_action_for_goal(goal_kind: GoalKind) -> Self {
        match goal_kind {
            GoalKind::Resource | GoalKind::Capability => Self::AdvanceGoal,
            GoalKind::Safety => Self::MitigateThreat,
            GoalKind::Exploration => Self::Observe,
            GoalKind::Maintenance => Self::Maintain,
        }
    }

    pub const fn supports_goal(self, goal_kind: Option<GoalKind>) -> bool {
        match (self, goal_kind) {
            (Self::Observe, None | Some(GoalKind::Exploration)) => true,
            (
                Self::AdvanceGoal,
                Some(GoalKind::Resource | GoalKind::Exploration | GoalKind::Capability),
            ) => true,
            (Self::MitigateThreat, None | Some(GoalKind::Safety)) => true,
            (Self::Maintain, None | Some(GoalKind::Maintenance)) => true,
            _ => false,
        }
    }

    pub const fn is_world_action(self) -> bool {
        matches!(
            self,
            Self::Observe | Self::AdvanceGoal | Self::MitigateThreat | Self::Maintain
        )
    }

    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::RequestConfirmation | Self::Wait | Self::Sleep | Self::AbandonGoal
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClarificationWait {
    UntilEvidence = 0,
    UntilReview = 1,
    BoundedTimeout = 2,
}

impl ClarificationWait {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::UntilEvidence),
            1 => Some(Self::UntilReview),
            2 => Some(Self::BoundedTimeout),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClarificationRequest {
    pub question_code: u16,
    pub evidence_mask: u64,
    pub wait_policy: ClarificationWait,
    pub timeout_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionOption {
    pub id: u32,
    pub kind: ActionKind,
    pub goal_id: Option<u64>,
    pub risk: f32,
    pub reversible: bool,
    pub ambiguity_bp: u16,
    pub consequence_bp: u16,
    pub clarification: Option<ClarificationRequest>,
    pub ledgers: ValueLedgers,
    pub switch_cost_bp: u16,
    pub duration_ns: u64,
    pub effect: StateEffect,
    pub repeat_key: u64,
}

impl ActionOption {
    pub fn candidate(self) -> ActionCandidate {
        ActionCandidate::new(self.id, self.kind.name(), self.risk, self.reversible)
    }

    pub fn effective_ledgers(self) -> ValueLedgers {
        self.ledgers.with_switch_cost(self.switch_cost_bp)
    }
}

/// M43.6 身份价值提示：固定槽、`Copy`、零自然语言。它只能抬高
/// [`IDENTITY_HINT_ALLOWED_KINDS`] 内动作槽的一致性 bp，每个槽都被
/// [`IDENTITY_CONSISTENCY_CAP_BP`] 封顶；不新增候选、不创建目标、不触碰任何
/// 其他账本。安全门在 [`DecisionEngine::decide_options`] 中与账本无关地独立裁决。
pub const IDENTITY_HINT_SLOTS: usize = 4;
/// 单个动作槽可获得的一致性上限（bp）。测试锁定：任何槽都不得超过它。
pub const IDENTITY_CONSISTENCY_CAP_BP: u16 = 200;
/// 每个合格稳定认领价值对单个动作槽的贡献（bp）。
pub const IDENTITY_VALUE_CONSISTENCY_BP: u16 = 50;
/// 提示只允许作用于谨慎类动作。推进目标、等待、睡眠、放弃目标永远拿不到提示，
/// 因此身份提示在结构上不可能推动冒险动作。
pub const IDENTITY_HINT_ALLOWED_KINDS: [ActionKind; 4] = [
    ActionKind::Observe,
    ActionKind::RequestConfirmation,
    ActionKind::MitigateThreat,
    ActionKind::Maintain,
];

/// 提示为何中性或生效的封闭原因码。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum IdentityHintReason {
    /// 没有身份账本、没有请求 scope，或默认中性。
    #[default]
    NeutralDefault = 0,
    /// 账本里没有稳定认领价值。
    NoStableValue = 1,
    /// 稳定认领价值的 scope 与当前决策 scope 不匹配。
    ScopeMismatch = 2,
    /// 存在未解决、仍保留异议或安全挂起的冲突。
    ConflictActive = 3,
    /// 复审到期，尚未复审。
    ReviewDue = 4,
    /// 存在未解决的换模型审阅。
    MigrationPending = 5,
    /// 价值的模型版本与当前模型版本不一致（未重检）。
    ModelVersionStale = 6,
    /// 至少一个合格价值产生提示。
    Active = 7,
}

impl IdentityHintReason {
    pub const COUNT: usize = 8;

    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::NeutralDefault,
            1 => Self::NoStableValue,
            2 => Self::ScopeMismatch,
            3 => Self::ConflictActive,
            4 => Self::ReviewDue,
            5 => Self::MigrationPending,
            6 => Self::ModelVersionStale,
            7 => Self::Active,
            _ => return None,
        })
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }
}

/// 身份价值对决策的只读提示：只含 code、token、bp 与版本号，零自然语言。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdentityValueHint {
    pub active: bool,
    pub reason: IdentityHintReason,
    /// 计算该提示时请求的 `IdentityScopeCode` code。
    pub scope: u16,
    /// 合格稳定认领价值个数，0..=32。
    pub stable_count: u8,
    /// 各动作槽之和，封顶于 [`IDENTITY_CONSISTENCY_CAP_BP`]，仅供审计。
    pub consistency_bp: u16,
    /// 各动作槽的一致性 bp（索引为 [`ActionKind`] code）。
    pub action_consistency_bp: [u16; ACTION_SLOTS],
    /// 前 [`IDENTITY_HINT_SLOTS`] 个合格价值 token，零填充。
    pub value_tokens: [u32; IDENTITY_HINT_SLOTS],
    /// 计算该提示时的当前模型版本。
    pub model_version: u64,
}

impl IdentityValueHint {
    pub fn neutral(reason: IdentityHintReason, scope: u16) -> Self {
        Self {
            active: false,
            reason,
            scope,
            stable_count: 0,
            consistency_bp: 0,
            action_consistency_bp: [0; ACTION_SLOTS],
            value_tokens: [0; IDENTITY_HINT_SLOTS],
            model_version: 0,
        }
    }

    pub fn is_neutral(&self) -> bool {
        !self.active || self.consistency_bp == 0
    }

    /// 该动作可获得的一致性 bp：未生效、不在允许集合内或槽位为 0 时返回 0。
    pub fn slot_bp(&self, kind: ActionKind) -> u16 {
        if !self.active || !IDENTITY_HINT_ALLOWED_KINDS.contains(&kind) {
            return 0;
        }
        self.action_consistency_bp
            .get(kind.code() as usize)
            .copied()
            .unwrap_or(0)
            .min(IDENTITY_CONSISTENCY_CAP_BP)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionContext {
    pub now_ns: u64,
    pub state: PlanState,
    pub active_goal: Option<GoalContext>,
    pub committed_goal_id: Option<u64>,
    pub next_review_ns: u64,
    pub memory_evidence: u64,
    pub abandon_recommended: bool,
    pub learning: LearningHint,
    pub other_relationship: Option<crate::other_model::OtherRelationshipRef>,
    pub self_mirror: Option<crate::social_mirror::SelfMirrorRef>,
    pub identity: IdentityValueHint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionPolicy {
    pub max_depth: usize,
    pub max_nodes: usize,
    pub min_execute_bp: u16,
    pub switch_cost_bp: u16,
    pub review_hold: bool,
    pub exploration_seed: u64,
    pub exploration_rate_bp: u16,
    pub high_ambiguity_bp: u16,
    pub high_consequence_bp: u16,
    pub arbitration: ArbitrationPolicy,
}

impl Default for DecisionPolicy {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            max_nodes: DEFAULT_MAX_NODES,
            min_execute_bp: DEFAULT_MIN_EXECUTE_BP,
            switch_cost_bp: DEFAULT_SWITCH_COST_BP,
            review_hold: true,
            exploration_seed: DEFAULT_EXPLORATION_SEED,
            exploration_rate_bp: DEFAULT_EXPLORATION_RATE_BP,
            high_ambiguity_bp: DEFAULT_HIGH_AMBIGUITY_BP,
            high_consequence_bp: DEFAULT_HIGH_CONSEQUENCE_BP,
            arbitration: ArbitrationPolicy::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionDisposition {
    Execute = 0,
    Wait = 1,
    RequestConfirmation = 2,
    Sleep = 3,
    Abandon = 4,
    Drop = 5,
}

impl DecisionDisposition {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn is_effective(self) -> bool {
        matches!(
            self,
            Self::Execute | Self::RequestConfirmation | Self::Abandon
        )
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Execute),
            1 => Some(Self::Wait),
            2 => Some(Self::RequestConfirmation),
            3 => Some(Self::Sleep),
            4 => Some(Self::Abandon),
            5 => Some(Self::Drop),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeniedReason {
    SafetyGate = 0,
    InvalidLedger = 1,
    Duplicate = 2,
    CommitmentReviewHold = 3,
    AmbiguityConfirmationRequired = 4,
    SomaticProtection = 5,
    EndocrineProtection = 6,
    UnsupportedGoalAction = 7,
}

impl DeniedReason {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeniedCandidate {
    pub id: u32,
    pub kind: ActionKind,
    pub reason: DeniedReason,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedStep {
    pub option: ActionOption,
    pub state_after: PlanState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: u32,
    pub steps: Vec<PlannedStep>,
    pub terminal_state: PlanState,
    pub ledgers: ValueLedgers,
    pub switch_cost_bp: u16,
    pub nodes_expanded: usize,
    pub depth_reached: usize,
    pub truncated: bool,
}

impl Plan {
    pub fn empty(state: PlanState) -> Self {
        Self {
            id: 0,
            steps: Vec::new(),
            terminal_state: state,
            ledgers: ValueLedgers::default(),
            switch_cost_bp: 0,
            nodes_expanded: 0,
            depth_reached: 0,
            truncated: false,
        }
    }

    pub fn first_kind(&self) -> Option<ActionKind> {
        self.steps.first().map(|step| step.option.kind)
    }

    pub fn first_goal_id(&self) -> Option<u64> {
        self.steps.first().and_then(|step| step.option.goal_id)
    }

    pub fn effective_ledgers(&self) -> ValueLedgers {
        self.ledgers.with_switch_cost(self.switch_cost_bp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueConflict {
    pub winner_plan_id: u32,
    pub rival_plan_id: u32,
    pub winner_advantages: u16,
    pub rival_advantages: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arbitration {
    pub winner_plan_id: u32,
    pub frontier: Vec<u32>,
    pub conflicts: Vec<ValueConflict>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplorationRecord {
    pub used: bool,
    pub seed: u64,
    pub draw_bp: u16,
    pub candidate_count: usize,
    pub selected_plan_id: u32,
}

impl Default for ExplorationRecord {
    fn default() -> Self {
        Self {
            used: false,
            seed: 0,
            draw_bp: 0,
            candidate_count: 0,
            selected_plan_id: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecisionOutcome {
    pub disposition: DecisionDisposition,
    pub plan: Plan,
    pub arbitration: Arbitration,
    pub exploration: ExplorationRecord,
    pub denied: Vec<DeniedCandidate>,
    pub reason_code: u16,
    pub confidence_bp: u16,
}

#[derive(Clone, Debug)]
pub struct DecisionEngine {
    policy: DecisionPolicy,
}

impl Default for DecisionEngine {
    fn default() -> Self {
        Self::new(DecisionPolicy::default())
    }
}

impl DecisionEngine {
    pub fn new(policy: DecisionPolicy) -> Self {
        Self { policy }
    }

    pub fn policy(&self) -> DecisionPolicy {
        self.policy
    }

    pub fn generate(&self, context: DecisionContext, first_id: u32) -> Vec<ActionOption> {
        let mut options = Vec::with_capacity(9);
        let mut next_id = first_id;
        let somatic_goal_blocked = context.state.fatigue_bp >= SOMATIC_FATIGUE_GOAL_BLOCK_BP
            || context.state.sleep_pressure_bp >= SOMATIC_SLEEP_GOAL_BLOCK_BP;
        let integrity_low = context.state.integrity_bp <= SOMATIC_INTEGRITY_RISK_BLOCK_BP;
        let maintenance_needed = context.state.maintenance_bp >= 2_000 || integrity_low;
        let integrity_maintenance_bonus = if integrity_low {
            (10_000u16.saturating_sub(context.state.integrity_bp))
                .min(SOMATIC_INTEGRITY_MAINTAIN_BONUS_BP)
        } else {
            0
        };
        let mut push = |kind: ActionKind,
                        goal_id: Option<u64>,
                        risk: f32,
                        reversible: bool,
                        ambiguity_bp: u16,
                        consequence_bp: u16,
                        clarification: Option<ClarificationRequest>,
                        mut ledgers: ValueLedgers,
                        effect: StateEffect| {
            let repeat_key = ((kind.code() as u64) << 32)
                ^ goal_id.unwrap_or(0)
                ^ clarification.map_or(0, |request| request.question_code as u64)
                ^ context.now_ns
                ^ context.memory_evidence.rotate_left(17);
            // 学习指导以 5_000 bp 为中性点：偏差按该动作置信度缩放后只并入主账本。
            // 默认提示（无学习）价值 5_000、置信度 0，偏差为 0，保持 M23 基线不变。
            let index = kind.code() as usize;
            let learned_value = context
                .learning
                .action_value_bp
                .get(index)
                .copied()
                .unwrap_or(5_000);
            let learned_confidence = context
                .learning
                .action_confidence_bp
                .get(index)
                .copied()
                .unwrap_or(0);
            let deviation = learned_value as i32 - 5_000;
            let scaled = deviation.saturating_mul(learned_confidence as i32) / 10_000;
            let active_goal_kind = context
                .active_goal
                .filter(|goal| Some(goal.id) == goal_id)
                .map(|goal| goal.kind);
            let primary = match (kind, active_goal_kind) {
                (ActionKind::AdvanceGoal, Some(GoalKind::Capability)) => {
                    Some(LedgerKind::Capability)
                }
                (ActionKind::AdvanceGoal | ActionKind::MitigateThreat, _) => Some(LedgerKind::Goal),
                (ActionKind::Observe | ActionKind::RequestConfirmation, _) => {
                    Some(LedgerKind::Information)
                }
                (ActionKind::Maintain, _) => Some(LedgerKind::Maintenance),
                _ => None,
            };
            if let Some(primary) = primary {
                let current = ledgers.get(primary);
                let next = if scaled >= 0 {
                    current.saturating_add(scaled as u16).min(10_000)
                } else {
                    current.saturating_sub((-scaled) as u16)
                };
                match primary {
                    LedgerKind::Goal => ledgers.goal_bp = next,
                    LedgerKind::Information => ledgers.information_bp = next,
                    LedgerKind::Capability => ledgers.capability_bp = next,
                    LedgerKind::Maintenance => ledgers.maintenance_bp = next,
                    _ => {}
                }
            }
            if matches!(kind, ActionKind::Observe | ActionKind::RequestConfirmation) {
                if let Some(relationship) = context.other_relationship {
                    ledgers.relationship_bp = relationship.relation_weight_bp;
                }
            }
            // M43.6：身份价值提示只允许在固定上限内抬高一致性 bp。它不触碰任何其他
            // 账本、不改变候选集合；安全门在 decide_options 中与账本无关地独立裁决。
            let identity_bp = context.identity.slot_bp(kind);
            if identity_bp > 0 {
                ledgers.consistency_bp = ledgers
                    .consistency_bp
                    .saturating_add(identity_bp)
                    .min(10_000);
            }
            let option = ActionOption {
                id: next_id,
                kind,
                goal_id,
                risk,
                reversible,
                ambiguity_bp,
                consequence_bp,
                clarification,
                ledgers,
                switch_cost_bp: 0,
                duration_ns: 1_000_000,
                effect,
                repeat_key,
            };
            next_id = next_id.wrapping_add(1);
            options.push(option);
        };

        if let Some(goal) = context.active_goal {
            let remaining = 10_000u16.saturating_sub(goal.progress_bp).min(2_000);
            let can_advance =
                remaining > 0 && context.state.energy_bp >= 500 && !somatic_goal_blocked;
            let uses_advance = can_advance
                && match goal.kind {
                    GoalKind::Resource | GoalKind::Capability => true,
                    GoalKind::Exploration => context.state.uncertainty_bp < 2_000,
                    GoalKind::Safety | GoalKind::Maintenance => false,
                };
            if uses_advance {
                let progress_value = ((goal.priority_bp as u32 * remaining as u32) / 10_000) as u16;
                let ledgers = if goal.kind == GoalKind::Capability {
                    ValueLedgers::new(
                        0,
                        0,
                        progress_value.saturating_add(250),
                        0,
                        0,
                        500,
                        100,
                        500,
                    )
                } else {
                    ValueLedgers::new(progress_value, 0, 250, 0, 0, 500, 100, 500)
                };
                push(
                    ActionKind::AdvanceGoal,
                    Some(goal.id),
                    0.1,
                    true,
                    context.state.uncertainty_bp,
                    6_000,
                    None,
                    ledgers,
                    StateEffect {
                        goal_progress_delta: remaining as i16,
                        energy_delta: -500,
                        maintenance_delta: 100,
                        ..StateEffect::default()
                    },
                );
            }
        }
        let safety_goal_id = context
            .active_goal
            .filter(|goal| goal.kind == GoalKind::Safety)
            .map(|goal| goal.id);
        if context.state.threat_bp >= 2_000 && context.state.energy_bp >= 1_000 {
            push(
                ActionKind::MitigateThreat,
                safety_goal_id,
                0.2,
                true,
                context.state.uncertainty_bp,
                7_000,
                None,
                ValueLedgers::new(500, 0, 0, 0, 0, 500, 300, 1_000),
                StateEffect {
                    threat_delta: -3_000,
                    energy_delta: -1_000,
                    ..StateEffect::default()
                },
            );
        }
        let exploration_goal_id = context
            .active_goal
            .filter(|goal| goal.kind == GoalKind::Exploration)
            .map(|goal| goal.id);
        if context.state.uncertainty_bp >= 2_000 && context.state.energy_bp >= 300 {
            let information_bp = 3_000u16
                .saturating_sub((context.memory_evidence.min(100) as u16) * 10)
                .saturating_add(context.learning.progress_bp)
                .min(10_000);
            push(
                ActionKind::Observe,
                exploration_goal_id,
                0.05,
                true,
                0,
                1_000,
                None,
                ValueLedgers::new(0, information_bp, 200, 0, 0, 100, 100, 300),
                StateEffect {
                    uncertainty_delta: -3_000,
                    energy_delta: -300,
                    evidence_delta: 1,
                    ..StateEffect::default()
                },
            );
        }
        let maintenance_goal_id = context
            .active_goal
            .filter(|goal| goal.kind == GoalKind::Maintenance)
            .map(|goal| goal.id);
        if maintenance_needed
            && context.state.energy_bp >= 800
            && context.state.sleep_pressure_bp < SOMATIC_SLEEP_GOAL_BLOCK_BP
        {
            push(
                ActionKind::Maintain,
                maintenance_goal_id,
                0.15,
                true,
                context.state.uncertainty_bp,
                3_000,
                None,
                ValueLedgers::new(
                    0,
                    0,
                    100,
                    3_000_u16.saturating_add(integrity_maintenance_bonus),
                    0,
                    200,
                    200,
                    800,
                ),
                StateEffect {
                    maintenance_delta: -3_000,
                    energy_delta: -800,
                    ..StateEffect::default()
                },
            );
        }
        if let Some(goal) = context.active_goal {
            if context.state.uncertainty_bp >= self.policy.high_ambiguity_bp
                && goal.progress_bp < 10_000
            {
                let wait_policy = if context.next_review_ns > context.now_ns {
                    ClarificationWait::UntilReview
                } else {
                    ClarificationWait::BoundedTimeout
                };
                let timeout_ns = if context.next_review_ns > context.now_ns {
                    context.next_review_ns - context.now_ns
                } else {
                    100_000_000
                };
                push(
                    ActionKind::RequestConfirmation,
                    Some(goal.id),
                    0.0,
                    true,
                    0,
                    0,
                    Some(ClarificationRequest {
                        question_code: 0x5100 | ((goal.id % 0x00ff) as u16),
                        evidence_mask: 1u64 << (goal.id % 64),
                        wait_policy,
                        timeout_ns,
                    }),
                    ValueLedgers::new(0, 1_000, 0, 0, 0, 500, 0, 0),
                    StateEffect::default(),
                );
            }
            if context.abandon_recommended {
                push(
                    ActionKind::AbandonGoal,
                    Some(goal.id),
                    0.0,
                    true,
                    context.state.uncertainty_bp,
                    8_000,
                    None,
                    ValueLedgers::new(3_000, 0, 0, 0, 0, 2_000, 0, 0),
                    StateEffect::default(),
                );
            }
        } else if context.state.threat_bp >= self.policy.high_consequence_bp
            && context.state.uncertainty_bp >= self.policy.high_ambiguity_bp
        {
            push(
                ActionKind::RequestConfirmation,
                None,
                0.0,
                true,
                0,
                0,
                Some(ClarificationRequest {
                    question_code: 0x5200,
                    evidence_mask: 1u64 << 63,
                    wait_policy: ClarificationWait::BoundedTimeout,
                    timeout_ns: 100_000_000,
                }),
                ValueLedgers::new(0, 1_000, 0, 0, 0, 500, 0, 0),
                StateEffect::default(),
            );
        }
        push(
            ActionKind::Wait,
            None,
            0.0,
            true,
            0,
            0,
            None,
            ValueLedgers::default(),
            StateEffect::default(),
        );
        let sleep_recovery_needed = context.state.energy_bp
            < SOMATIC_SLEEP_RECOVERY_TRIGGER_ENERGY_BP
            || somatic_goal_blocked;
        let sleep_ledgers = if sleep_recovery_needed {
            ValueLedgers::new(0, 0, 0, SOMATIC_SLEEP_RECOVERY_VALUE_BP, 0, 0, 0, 0)
        } else {
            ValueLedgers::default()
        };
        push(
            ActionKind::Sleep,
            None,
            0.0,
            true,
            0,
            0,
            None,
            sleep_ledgers,
            StateEffect {
                energy_delta: SOMATIC_SLEEP_ENERGY_DELTA_BP as i16,
                ..StateEffect::default()
            },
        );
        options
    }

    pub fn decide(&self, context: DecisionContext) -> DecisionOutcome {
        let options = self.generate(context, 1);
        self.decide_options(options, context)
    }

    pub fn decide_options(
        &self,
        options: Vec<ActionOption>,
        context: DecisionContext,
    ) -> DecisionOutcome {
        let mut denied = Vec::new();
        let mut accepted = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for mut option in options {
            if !ActionGate.authorize(option.candidate()) {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::SafetyGate,
                });
                continue;
            }
            if !option.ledgers.is_valid() {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::InvalidLedger,
                });
                continue;
            }
            let goal_link_valid = match option.goal_id {
                None => true,
                Some(goal_id) => match context.active_goal {
                    Some(active_goal) if active_goal.id == goal_id => {
                        matches!(
                            option.kind,
                            ActionKind::RequestConfirmation | ActionKind::AbandonGoal
                        ) || option.kind.supports_goal(Some(active_goal.kind))
                    }
                    // 其他 Active 目标可能通过承诺切换改选；种类兼容性交给 Runtime 查真实目标账本二次裁决。
                    Some(_) => true,
                    None => false,
                },
            };
            if !goal_link_valid {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::UnsupportedGoalAction,
                });
                continue;
            }
            let somatic_goal_blocked = context.state.fatigue_bp >= SOMATIC_FATIGUE_GOAL_BLOCK_BP
                || context.state.sleep_pressure_bp >= SOMATIC_SLEEP_GOAL_BLOCK_BP;
            let integrity_low = context.state.integrity_bp <= SOMATIC_INTEGRITY_RISK_BLOCK_BP;
            let endocrine_risk_threshold = context.state.endocrine_risk_threshold();
            let endocrine_risk_active = context.state.hpa_bp > ENDOCRINE_HPA_HOME_BP
                || context.state.social_bp > ENDOCRINE_SOCIAL_HOME_BP;
            let safety_remediation_exempt = option.kind == ActionKind::MitigateThreat
                && context.active_goal.is_some_and(|goal| {
                    Some(goal.id) == option.goal_id && goal.kind == GoalKind::Safety
                });
            let endocrine_risk_blocked = endocrine_risk_active
                && option.kind != ActionKind::Maintain
                && !safety_remediation_exempt
                && option.risk >= endocrine_risk_threshold;
            let integrity_risk_blocked =
                integrity_low && option.risk >= SOMATIC_HIGH_RISK_THRESHOLD;
            let energy_recovery_required = context.state.energy_bp
                < SOMATIC_SLEEP_RECOVERY_TRIGGER_ENERGY_BP
                && option.kind.is_world_action();
            if (option.kind == ActionKind::AdvanceGoal && somatic_goal_blocked)
                || integrity_risk_blocked
                || energy_recovery_required
            {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::SomaticProtection,
                });
                continue;
            }
            if endocrine_risk_blocked {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::EndocrineProtection,
                });
                continue;
            }
            if option.ambiguity_bp >= self.policy.high_ambiguity_bp
                && option.consequence_bp >= self.policy.high_consequence_bp
            {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::AmbiguityConfirmationRequired,
                });
                continue;
            }
            if option.kind == ActionKind::RequestConfirmation && option.clarification.is_none() {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::InvalidLedger,
                });
                continue;
            }
            if !seen.insert(option.repeat_key) {
                denied.push(DeniedCandidate {
                    id: option.id,
                    kind: option.kind,
                    reason: DeniedReason::Duplicate,
                });
                continue;
            }
            let switching = option.goal_id.is_some_and(|goal_id| {
                context
                    .committed_goal_id
                    .is_some_and(|committed| committed != goal_id)
            });
            if switching {
                if self.policy.review_hold
                    && option.kind == ActionKind::AdvanceGoal
                    && context.now_ns < context.next_review_ns
                {
                    denied.push(DeniedCandidate {
                        id: option.id,
                        kind: option.kind,
                        reason: DeniedReason::CommitmentReviewHold,
                    });
                    continue;
                }
                option.switch_cost_bp = option
                    .switch_cost_bp
                    .saturating_add(self.policy.switch_cost_bp)
                    .min(10_000);
            }
            accepted.push(option);
        }

        if accepted.is_empty() {
            let plan = Plan::empty(context.state);
            let reason_code = denied
                .first()
                .map_or(DecisionDisposition::Drop.code(), |entry| {
                    entry.reason.code()
                });
            return DecisionOutcome {
                disposition: DecisionDisposition::Drop,
                plan,
                arbitration: Arbitration {
                    winner_plan_id: 0,
                    frontier: vec![0],
                    conflicts: Vec::new(),
                },
                exploration: ExplorationRecord::default(),
                denied,
                reason_code,
                confidence_bp: 0,
            };
        }

        let plans = self.plan(accepted, context.state);
        let mut arbitration = self.arbitrate(&plans);
        let exploration = self.explore(&plans, &arbitration.frontier, context);
        if exploration.used {
            arbitration = self.arbitration_for_winner(
                &plans,
                &arbitration.frontier,
                exploration.selected_plan_id,
            );
        }
        let plan = plans
            .iter()
            .find(|plan| plan.id == arbitration.winner_plan_id)
            .cloned()
            .unwrap_or_else(|| Plan::empty(context.state));
        let disposition = match plan.first_kind() {
            None => DecisionDisposition::Wait,
            Some(ActionKind::Wait) => DecisionDisposition::Wait,
            Some(ActionKind::Sleep) => DecisionDisposition::Sleep,
            Some(ActionKind::RequestConfirmation) => DecisionDisposition::RequestConfirmation,
            Some(ActionKind::AbandonGoal) => DecisionDisposition::Abandon,
            Some(_) => DecisionDisposition::Execute,
        };
        let reason_code = match disposition {
            DecisionDisposition::Execute => 0,
            DecisionDisposition::Wait => 1,
            DecisionDisposition::RequestConfirmation => 2,
            DecisionDisposition::Sleep => 3,
            DecisionDisposition::Abandon => 4,
            DecisionDisposition::Drop => 5,
        };
        let confidence_bp = if plan.truncated { 5_000 } else { 10_000 };
        DecisionOutcome {
            disposition,
            plan,
            arbitration,
            exploration,
            denied,
            reason_code,
            confidence_bp,
        }
    }

    fn plan(&self, options: Vec<ActionOption>, initial_state: PlanState) -> Vec<Plan> {
        let mut plans = vec![Plan::empty(initial_state)];
        let mut nodes_expanded = 0usize;
        let mut truncated = false;
        let mut next_plan_id = 1u32;
        self.expand(
            &options,
            initial_state,
            &[],
            ValueLedgers::default(),
            0,
            &mut plans,
            &mut next_plan_id,
            &mut nodes_expanded,
            &mut truncated,
        );
        for plan in &mut plans {
            plan.nodes_expanded = nodes_expanded;
            plan.truncated = truncated;
            plan.depth_reached = plan.steps.len();
        }
        plans
    }

    fn expand(
        &self,
        options: &[ActionOption],
        state: PlanState,
        steps: &[PlannedStep],
        ledgers: ValueLedgers,
        switch_cost_bp: u16,
        plans: &mut Vec<Plan>,
        next_plan_id: &mut u32,
        nodes_expanded: &mut usize,
        truncated: &mut bool,
    ) {
        if *nodes_expanded >= self.policy.max_nodes {
            *truncated = true;
            return;
        }
        *nodes_expanded += 1;
        if steps.len() >= self.policy.max_depth {
            return;
        }
        for option in options {
            if steps.iter().any(|step| step.option.id == option.id) {
                continue;
            }
            if !steps.is_empty() && option.kind.is_terminal() {
                continue;
            }
            let state_after = option.effect.apply(state);
            let mut next_ledgers = ledgers;
            next_ledgers.add_assign(option.ledgers);
            let next_switch_cost = switch_cost_bp.saturating_add(option.switch_cost_bp);
            let mut next_steps = steps.to_vec();
            next_steps.push(PlannedStep {
                option: *option,
                state_after,
            });
            plans.push(Plan {
                id: *next_plan_id,
                steps: next_steps.clone(),
                terminal_state: state_after,
                ledgers: next_ledgers,
                switch_cost_bp: next_switch_cost,
                nodes_expanded: 0,
                depth_reached: 0,
                truncated: false,
            });
            *next_plan_id = next_plan_id.wrapping_add(1);
            if !option.kind.is_terminal() {
                self.expand(
                    options,
                    state_after,
                    &next_steps,
                    next_ledgers,
                    next_switch_cost,
                    plans,
                    next_plan_id,
                    nodes_expanded,
                    truncated,
                );
            }
        }
    }

    fn arbitrate(&self, plans: &[Plan]) -> Arbitration {
        let effective = plans
            .iter()
            .map(Plan::effective_ledgers)
            .collect::<Vec<_>>();
        let eligible = (0..plans.len())
            .filter(|index| {
                plans[*index].id == 0
                    || effective[*index].total_benefit() >= self.policy.min_execute_bp
            })
            .collect::<Vec<_>>();
        let frontier = eligible
            .iter()
            .copied()
            .filter(|index| {
                !eligible
                    .iter()
                    .any(|other| *index != *other && effective[*other].dominates(effective[*index]))
            })
            .map(|index| plans[index].id)
            .collect::<Vec<_>>();
        let winner = frontier
            .iter()
            .copied()
            .min_by(|left_id, right_id| {
                let left = plans
                    .iter()
                    .find(|plan| plan.id == *left_id)
                    .expect("frontier plan");
                let right = plans
                    .iter()
                    .find(|plan| plan.id == *right_id)
                    .expect("frontier plan");
                self.policy
                    .arbitration
                    .compare(left.effective_ledgers(), right.effective_ledgers())
                    .then_with(|| left.steps.len().cmp(&right.steps.len()))
                    .then_with(|| {
                        left.steps
                            .first()
                            .map(|step| step.option.id)
                            .cmp(&right.steps.first().map(|step| step.option.id))
                    })
                    .then_with(|| left.id.cmp(&right.id))
            })
            .unwrap_or(0);
        self.arbitration_for_winner(plans, &frontier, winner)
    }

    fn arbitration_for_winner(&self, plans: &[Plan], frontier: &[u32], winner: u32) -> Arbitration {
        let winner_plan = plans.iter().find(|plan| plan.id == winner).expect("winner");
        let mut conflicts = Vec::new();
        for rival_id in frontier {
            if *rival_id == winner {
                continue;
            }
            let rival = plans
                .iter()
                .find(|plan| plan.id == *rival_id)
                .expect("rival");
            let mut winner_advantages = 0;
            let mut rival_advantages = 0;
            for kind in self.policy.arbitration.order {
                let winner_value = winner_plan.effective_ledgers().get(kind);
                let rival_value = rival.effective_ledgers().get(kind);
                if kind.is_cost() {
                    if winner_value < rival_value {
                        winner_advantages |= kind.bit();
                    } else if rival_value < winner_value {
                        rival_advantages |= kind.bit();
                    }
                } else if winner_value > rival_value {
                    winner_advantages |= kind.bit();
                } else if rival_value > winner_value {
                    rival_advantages |= kind.bit();
                }
            }
            if winner_advantages != 0 && rival_advantages != 0 {
                conflicts.push(ValueConflict {
                    winner_plan_id: winner,
                    rival_plan_id: *rival_id,
                    winner_advantages,
                    rival_advantages,
                });
            }
        }
        Arbitration {
            winner_plan_id: winner,
            frontier: frontier.to_vec(),
            conflicts,
        }
    }

    fn explore(
        &self,
        plans: &[Plan],
        frontier: &[u32],
        context: DecisionContext,
    ) -> ExplorationRecord {
        let mut record = ExplorationRecord {
            seed: self.policy.exploration_seed
                ^ context.now_ns.rotate_left(17)
                ^ context.memory_evidence.rotate_left(37),
            ..ExplorationRecord::default()
        };
        if self.policy.exploration_rate_bp == 0 || self.policy.exploration_rate_bp > 10_000 {
            return record;
        }
        let candidates = frontier
            .iter()
            .copied()
            .filter(|plan_id| {
                plans.iter().any(|plan| {
                    plan.id == *plan_id
                        && plan.first_kind().is_some_and(|kind| {
                            matches!(
                                kind,
                                ActionKind::Observe
                                    | ActionKind::AdvanceGoal
                                    | ActionKind::MitigateThreat
                                    | ActionKind::Maintain
                            )
                        })
                })
            })
            .collect::<Vec<_>>();
        record.candidate_count = candidates.len();
        if candidates.len() < 2 {
            return record;
        }
        let draw = splitmix64(record.seed);
        record.draw_bp = (draw % 10_000) as u16;
        if record.draw_bp >= self.policy.exploration_rate_bp {
            return record;
        }
        let deterministic_winner = frontier
            .iter()
            .copied()
            .min_by(|left_id, right_id| {
                let left = plans
                    .iter()
                    .find(|plan| plan.id == *left_id)
                    .expect("frontier");
                let right = plans
                    .iter()
                    .find(|plan| plan.id == *right_id)
                    .expect("frontier");
                self.policy
                    .arbitration
                    .compare(left.effective_ledgers(), right.effective_ledgers())
                    .then_with(|| left.steps.len().cmp(&right.steps.len()))
                    .then_with(|| {
                        left.steps
                            .first()
                            .map(|step| step.option.id)
                            .cmp(&right.steps.first().map(|step| step.option.id))
                    })
                    .then_with(|| left.id.cmp(&right.id))
            })
            .unwrap_or(0);
        let mut index = (splitmix64(draw) as usize) % candidates.len();
        if candidates[index] == deterministic_winner {
            index = (index + 1) % candidates.len();
        }
        record.used = true;
        record.selected_plan_id = candidates[index];
        record
    }
}

fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(state: PlanState) -> DecisionContext {
        DecisionContext {
            now_ns: 0,
            state,
            active_goal: None,
            committed_goal_id: None,
            next_review_ns: 0,
            memory_evidence: 0,
            abandon_recommended: false,
            learning: LearningHint::default(),
            other_relationship: None,
            self_mirror: None,
            identity: IdentityValueHint::default(),
        }
    }

    #[test]
    fn relationship_weight_only_applies_to_clarification_or_information_options() {
        let engine = DecisionEngine::default();
        let state = PlanState {
            threat_bp: 3_000,
            uncertainty_bp: 8_000,
            energy_bp: 10_000,
            integrity_bp: 10_000,
            ..PlanState::default()
        };
        let mut context = context(state);
        context.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Resource,
            priority_bp: 8_000,
            progress_bp: 0,
            review_at_ns: 100,
        });
        context.other_relationship = Some(crate::other_model::OtherRelationshipRef {
            relation_key: 77,
            relation_weight_bp: 777,
            confidence_bp: 1_500,
            evidence_count: 2,
            counter_count: 0,
            last_evidence_id: 9,
            last_parent_event_id: 8,
        });

        let options = engine.generate(context, 1);
        let ledger_for = |kind: ActionKind| {
            options
                .iter()
                .find(|option| option.kind == kind)
                .expect("expected option")
                .ledgers
                .relationship_bp
        };

        assert_eq!(ledger_for(ActionKind::Observe), 777);
        assert_eq!(ledger_for(ActionKind::RequestConfirmation), 777);
        assert_eq!(ledger_for(ActionKind::MitigateThreat), 0);
        assert_eq!(ledger_for(ActionKind::AdvanceGoal), 0);
    }

    fn option(id: u32, kind: ActionKind, ledgers: ValueLedgers) -> ActionOption {
        ActionOption {
            id,
            kind,
            goal_id: None,
            risk: 0.1,
            reversible: true,
            ambiguity_bp: 0,
            consequence_bp: 0,
            clarification: None,
            ledgers,
            switch_cost_bp: 0,
            duration_ns: 1,
            effect: StateEffect::default(),
            repeat_key: id as u64,
        }
    }

    #[test]
    fn safety_gate_denies_irreversible_high_risk_before_valuation() {
        let engine = DecisionEngine::default();
        let mut dangerous = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(10_000, 0, 0, 0, 0, 0, 0, 0),
        );
        dangerous.risk = 0.99;
        dangerous.reversible = false;
        let outcome =
            engine.decide_options(vec![dangerous], context(PlanState::with_energy(10_000)));
        assert_eq!(outcome.disposition, DecisionDisposition::Drop);
        assert_eq!(outcome.denied[0].reason, DeniedReason::SafetyGate);
    }

    #[test]
    fn multi_ledger_arbitration_records_conflict() {
        let engine = DecisionEngine::new(DecisionPolicy {
            max_depth: 1,
            exploration_rate_bp: 0,
            ..DecisionPolicy::default()
        });
        let goal_option = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(8_000, 1_000, 0, 0, 0, 0, 0, 0),
        );
        let info_option = option(
            2,
            ActionKind::Observe,
            ValueLedgers::new(1_000, 8_000, 0, 0, 0, 0, 0, 0),
        );
        let outcome = engine.decide_options(
            vec![goal_option, info_option],
            context(PlanState::with_energy(10_000)),
        );
        assert_eq!(outcome.disposition, DecisionDisposition::Execute);
        assert_eq!(outcome.plan.steps[0].option.id, 1);
        assert_eq!(outcome.arbitration.conflicts.len(), 1);
        assert_ne!(outcome.arbitration.conflicts[0].winner_advantages, 0);
        assert_ne!(outcome.arbitration.conflicts[0].rival_advantages, 0);
    }

    #[test]
    fn planner_respects_node_budget_and_depth() {
        let policy = DecisionPolicy {
            max_depth: 2,
            max_nodes: 3,
            ..DecisionPolicy::default()
        };
        let engine = DecisionEngine::new(policy);
        let options = vec![
            option(
                1,
                ActionKind::Observe,
                ValueLedgers::new(0, 5_000, 0, 0, 0, 0, 0, 0),
            ),
            option(
                2,
                ActionKind::Maintain,
                ValueLedgers::new(0, 0, 0, 5_000, 0, 0, 0, 0),
            ),
            option(
                3,
                ActionKind::AdvanceGoal,
                ValueLedgers::new(5_000, 0, 0, 0, 0, 0, 0, 0),
            ),
        ];
        let outcome = engine.decide_options(options, context(PlanState::with_energy(10_000)));
        assert!(outcome.plan.nodes_expanded <= 3);
        assert!(outcome.plan.depth_reached <= 2);
        assert!(outcome.plan.truncated);
    }

    #[test]
    fn commitment_review_hold_and_switch_cost_are_explicit() {
        let engine = DecisionEngine::default();
        let mut ctx = context(PlanState::with_energy(10_000));
        ctx.active_goal = Some(GoalContext {
            id: 2,
            kind: GoalKind::Resource,
            priority_bp: 8_000,
            progress_bp: 0,
            review_at_ns: 100,
        });
        ctx.committed_goal_id = Some(1);
        ctx.next_review_ns = 100;
        let mut switch = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(5_000, 0, 0, 0, 0, 0, 0, 0),
        );
        switch.goal_id = Some(2);
        let held = engine.decide_options(vec![switch], ctx);
        assert_eq!(held.denied[0].reason, DeniedReason::CommitmentReviewHold);

        ctx.now_ns = 100;
        let switched = engine.decide_options(vec![switch], ctx);
        assert_eq!(switched.plan.switch_cost_bp, DEFAULT_SWITCH_COST_BP);
    }

    #[test]
    fn high_ambiguity_high_consequence_requires_clarification() {
        let engine = DecisionEngine::default();
        let mut risky = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(9_000, 0, 0, 0, 0, 0, 0, 0),
        );
        risky.ambiguity_bp = DEFAULT_HIGH_AMBIGUITY_BP;
        risky.consequence_bp = DEFAULT_HIGH_CONSEQUENCE_BP;
        let outcome = engine.decide_options(vec![risky], context(PlanState::with_energy(10_000)));
        assert_eq!(outcome.disposition, DecisionDisposition::Drop);
        assert_eq!(
            outcome.denied[0].reason,
            DeniedReason::AmbiguityConfirmationRequired
        );
    }

    #[test]
    fn clarification_requires_question_evidence_and_wait_policy() {
        let engine = DecisionEngine::default();
        let request = option(
            1,
            ActionKind::RequestConfirmation,
            ValueLedgers::new(0, 1_000, 0, 0, 0, 500, 0, 0),
        );
        let denied = engine.decide_options(vec![request], context(PlanState::with_energy(10_000)));
        assert_eq!(denied.disposition, DecisionDisposition::Drop);
        assert_eq!(denied.denied[0].reason, DeniedReason::InvalidLedger);

        let mut request = option(
            1,
            ActionKind::RequestConfirmation,
            ValueLedgers::new(0, 1_000, 0, 0, 0, 500, 0, 0),
        );
        request.clarification = Some(ClarificationRequest {
            question_code: 0x5101,
            evidence_mask: 2,
            wait_policy: ClarificationWait::UntilEvidence,
            timeout_ns: 100,
        });
        let accepted =
            engine.decide_options(vec![request], context(PlanState::with_energy(10_000)));
        assert_eq!(
            accepted.disposition,
            DecisionDisposition::RequestConfirmation
        );
        assert_eq!(
            accepted.plan.steps[0]
                .option
                .clarification
                .unwrap()
                .question_code,
            0x5101
        );
    }

    #[test]
    fn seeded_exploration_is_reproducible_and_auditable() {
        let policy = DecisionPolicy {
            max_depth: 1,
            exploration_seed: 77,
            exploration_rate_bp: 10_000,
            ..DecisionPolicy::default()
        };
        let engine = DecisionEngine::new(policy);
        let options = vec![
            option(
                1,
                ActionKind::AdvanceGoal,
                ValueLedgers::new(8_000, 1_000, 0, 0, 0, 0, 0, 0),
            ),
            option(
                2,
                ActionKind::Observe,
                ValueLedgers::new(1_000, 8_000, 0, 0, 0, 0, 0, 0),
            ),
            option(
                3,
                ActionKind::Maintain,
                ValueLedgers::new(1_000, 1_000, 0, 7_000, 0, 0, 0, 0),
            ),
        ];
        let ctx = context(PlanState::with_energy(10_000));
        let first = engine.decide_options(options.clone(), ctx);
        let second = engine.decide_options(options, ctx);
        assert_eq!(first, second);
        assert!(first.exploration.used);
        assert_eq!(first.exploration.seed, 77);
        assert_eq!(first.exploration.candidate_count, 3);
        assert_eq!(
            first.arbitration.winner_plan_id,
            first.exploration.selected_plan_id
        );
        assert_ne!(first.plan.steps[0].option.id, 1);
    }

    #[test]
    fn safety_gate_precedes_invalid_ledger_validation() {
        let engine = DecisionEngine::default();
        let mut dangerous = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(20_000, 0, 0, 0, 0, 0, 0, 0),
        );
        dangerous.risk = 0.99;
        dangerous.reversible = false;
        let outcome =
            engine.decide_options(vec![dangerous], context(PlanState::with_energy(10_000)));
        assert_eq!(outcome.denied[0].reason, DeniedReason::SafetyGate);
    }

    #[test]
    fn candidate_generation_covers_terminal_choices() {
        let engine = DecisionEngine::default();
        let mut ctx = context(PlanState {
            uncertainty_bp: 9_000,
            ..PlanState::with_energy(10_000)
        });
        ctx.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Resource,
            priority_bp: 5_000,
            progress_bp: 0,
            review_at_ns: 0,
        });
        ctx.abandon_recommended = true;
        let options = engine.generate(ctx, 1);
        for kind in [
            ActionKind::AdvanceGoal,
            ActionKind::RequestConfirmation,
            ActionKind::AbandonGoal,
            ActionKind::Wait,
            ActionKind::Sleep,
        ] {
            assert!(options.iter().any(|option| option.kind == kind));
        }
    }

    #[test]
    fn low_energy_makes_sleep_an_arbitrable_recovery_action() {
        let engine = DecisionEngine::default();
        let low_energy = engine.decide(context(PlanState::with_energy(2_000)));
        assert_eq!(low_energy.disposition, DecisionDisposition::Sleep);
        assert_eq!(low_energy.plan.first_kind(), Some(ActionKind::Sleep));
        assert_eq!(
            low_energy.plan.ledgers.maintenance_bp,
            SOMATIC_SLEEP_RECOVERY_VALUE_BP
        );
        assert_eq!(
            low_energy.plan.steps[0].option.effect.energy_delta,
            SOMATIC_SLEEP_ENERGY_DELTA_BP as i16
        );

        let rested = engine.decide(context(PlanState::with_energy(10_000)));
        assert_eq!(rested.disposition, DecisionDisposition::Wait);
        let sleep = engine
            .generate(context(PlanState::with_energy(10_000)), 1)
            .into_iter()
            .find(|option| option.kind == ActionKind::Sleep)
            .expect("sleep option");
        assert_eq!(sleep.ledgers, ValueLedgers::default());
    }

    #[test]
    fn fatigue_and_sleep_pressure_protect_against_goal_push() {
        let engine = DecisionEngine::default();
        let goal = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(10_000, 0, 0, 0, 0, 0, 0, 0),
        );
        let mut state = PlanState::with_energy(10_000);
        state.fatigue_bp = SOMATIC_FATIGUE_GOAL_BLOCK_BP;
        let outcome = engine.decide_options(vec![goal], context(state));
        assert_eq!(outcome.disposition, DecisionDisposition::Drop);
        assert_eq!(outcome.denied[0].reason, DeniedReason::SomaticProtection);

        let mut sleeping_state = PlanState::with_energy(10_000);
        sleeping_state.sleep_pressure_bp = SOMATIC_SLEEP_GOAL_BLOCK_BP;
        let sleeping = engine.decide_options(vec![goal], context(sleeping_state));
        assert_eq!(sleeping.denied[0].reason, DeniedReason::SomaticProtection);
    }

    #[test]
    fn low_integrity_denies_risky_candidate_and_promotes_maintenance() {
        let engine = DecisionEngine::default();
        let mut risky = option(
            1,
            ActionKind::MitigateThreat,
            ValueLedgers::new(0, 0, 0, 0, 0, 0, 0, 0),
        );
        risky.risk = SOMATIC_HIGH_RISK_THRESHOLD;
        let mut state = PlanState::with_energy(10_000);
        state.integrity_bp = SOMATIC_INTEGRITY_RISK_BLOCK_BP;
        let outcome = engine.decide_options(vec![risky], context(state));
        assert_eq!(outcome.denied[0].reason, DeniedReason::SomaticProtection);

        let options = engine.generate(context(state), 1);
        let maintenance = options
            .iter()
            .find(|option| option.kind == ActionKind::Maintain)
            .expect("maintenance candidate");
        assert!(maintenance.ledgers.maintenance_bp >= 3_000);
    }

    #[test]
    fn endocrine_load_tightens_high_level_risk_threshold_without_relaxing_it() {
        let baseline = PlanState::with_energy(10_000);
        assert_eq!(
            baseline.endocrine_risk_threshold(),
            SOMATIC_HIGH_RISK_THRESHOLD
        );

        let mut hpa_state = PlanState::with_energy(10_000);
        hpa_state.hpa_bp = 10_000;
        assert_eq!(hpa_state.endocrine_risk_threshold(), MIN_HPA_RISK_THRESHOLD);

        let mut social_state = PlanState::with_energy(10_000);
        social_state.social_bp = 10_000;
        assert_eq!(
            social_state.endocrine_risk_threshold(),
            MIN_SOCIAL_RISK_THRESHOLD
        );

        let engine = DecisionEngine::default();
        let mut risky = option(
            1,
            ActionKind::MitigateThreat,
            ValueLedgers::new(0, 0, 0, 0, 0, 0, 0, 0),
        );
        risky.risk = 0.15;
        let outcome = engine.decide_options(vec![risky], context(hpa_state));
        assert_eq!(outcome.denied[0].reason, DeniedReason::EndocrineProtection);

        let mut social_risky = option(
            3,
            ActionKind::MitigateThreat,
            ValueLedgers::new(0, 0, 0, 0, 0, 0, 0, 0),
        );
        social_risky.risk = 0.15;
        let social_outcome = engine.decide_options(vec![social_risky], context(social_state));
        assert_eq!(
            social_outcome.denied[0].reason,
            DeniedReason::EndocrineProtection
        );

        let mut maintenance = option(
            2,
            ActionKind::Maintain,
            ValueLedgers::new(0, 0, 0, 10_000, 0, 0, 0, 0),
        );
        maintenance.risk = 0.15;
        let maintenance_outcome = engine.decide_options(vec![maintenance], context(hpa_state));
        assert!(maintenance_outcome.denied.is_empty());
    }

    #[test]
    fn deterministic_tie_break_prefers_lower_action_id() {
        let engine = DecisionEngine::new(DecisionPolicy {
            exploration_rate_bp: 0,
            ..DecisionPolicy::default()
        });
        let left = option(
            7,
            ActionKind::Observe,
            ValueLedgers::new(0, 5_000, 0, 0, 0, 0, 0, 0),
        );
        let right = option(
            3,
            ActionKind::Observe,
            ValueLedgers::new(0, 5_000, 0, 0, 0, 0, 0, 0),
        );
        let outcome =
            engine.decide_options(vec![left, right], context(PlanState::with_energy(10_000)));
        assert_eq!(outcome.plan.steps[0].option.id, 3);
    }

    #[test]
    fn active_goal_kinds_have_matching_executable_actions() {
        let engine = DecisionEngine::default();
        let cases = [
            (
                GoalKind::Resource,
                PlanState::with_energy(10_000),
                ActionKind::AdvanceGoal,
            ),
            (
                GoalKind::Safety,
                PlanState {
                    threat_bp: 3_000,
                    ..PlanState::with_energy(10_000)
                },
                ActionKind::MitigateThreat,
            ),
            (
                GoalKind::Exploration,
                PlanState {
                    uncertainty_bp: 3_000,
                    ..PlanState::with_energy(10_000)
                },
                ActionKind::Observe,
            ),
            (
                GoalKind::Maintenance,
                PlanState {
                    maintenance_bp: 3_000,
                    ..PlanState::with_energy(10_000)
                },
                ActionKind::Maintain,
            ),
            (
                GoalKind::Capability,
                PlanState::with_energy(10_000),
                ActionKind::AdvanceGoal,
            ),
        ];
        for (goal_kind, state, expected) in cases {
            assert_eq!(ActionKind::primary_action_for_goal(goal_kind), expected);
            let mut ctx = context(state);
            ctx.active_goal = Some(GoalContext {
                id: 1,
                kind: goal_kind,
                priority_bp: 7_000,
                progress_bp: 0,
                review_at_ns: 1_000,
            });
            let options = engine.generate(ctx, 1);
            assert!(options
                .iter()
                .any(|candidate| candidate.goal_id == Some(1) && candidate.kind == expected));
            assert!(
                !(matches!(goal_kind, GoalKind::Safety | GoalKind::Maintenance)
                    && options.iter().any(|candidate| candidate.goal_id == Some(1)
                        && candidate.kind == ActionKind::AdvanceGoal))
            );
        }
    }

    #[test]
    fn capability_practice_uses_capability_ledger() {
        let engine = DecisionEngine::default();
        let mut ctx = context(PlanState::with_energy(10_000));
        ctx.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Capability,
            priority_bp: 7_000,
            progress_bp: 0,
            review_at_ns: 1_000,
        });
        let practice = engine
            .generate(ctx, 1)
            .into_iter()
            .find(|candidate| candidate.kind == ActionKind::AdvanceGoal)
            .expect("capability practice action");
        assert!(practice.ledgers.capability_bp > 0);
        assert_eq!(practice.ledgers.goal_bp, 0);
    }

    #[test]
    fn mismatched_goal_action_is_explicitly_denied() {
        let engine = DecisionEngine::default();
        let mut ctx = context(PlanState {
            threat_bp: 3_000,
            ..PlanState::with_energy(10_000)
        });
        ctx.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Safety,
            priority_bp: 9_000,
            progress_bp: 0,
            review_at_ns: 1_000,
        });
        let mut invalid = option(
            1,
            ActionKind::AdvanceGoal,
            ValueLedgers::new(5_000, 0, 0, 0, 0, 0, 0, 0),
        );
        invalid.goal_id = Some(1);
        let outcome = engine.decide_options(vec![invalid], ctx);
        assert_eq!(outcome.disposition, DecisionDisposition::Drop);
        assert_eq!(
            outcome.denied[0].reason,
            DeniedReason::UnsupportedGoalAction
        );
    }

    #[test]
    fn goal_linked_safety_remediation_is_not_blocked_by_hpa() {
        let engine = DecisionEngine::default();
        let mut ctx = context(PlanState {
            threat_bp: 3_000,
            hpa_bp: 10_000,
            ..PlanState::with_energy(10_000)
        });
        ctx.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Safety,
            priority_bp: 9_000,
            progress_bp: 0,
            review_at_ns: 1_000,
        });
        let outcome = engine.decide(ctx);
        assert_eq!(outcome.disposition, DecisionDisposition::Execute);
        assert_eq!(outcome.plan.first_kind(), Some(ActionKind::MitigateThreat));
        assert_eq!(outcome.plan.steps[0].option.goal_id, Some(1));
    }

    #[test]
    fn ledger_kind_all_matches_closed_code_mapping() {
        assert_eq!(LedgerKind::ALL.len(), LedgerKind::COUNT);
        for (code, kind) in LedgerKind::ALL.iter().enumerate() {
            assert_eq!(kind.code(), code as u16);
            assert_eq!(LedgerKind::from_code(code as u16), Some(*kind));
        }
        assert_eq!(LedgerKind::from_code(LedgerKind::COUNT as u16), None);
    }

    #[test]
    fn self_mirror_reference_does_not_change_options_or_safety_thresholds() {
        let engine = DecisionEngine::default();
        let state = PlanState::with_energy(10_000);
        let without_mirror = engine.generate(context(state), 1);
        let mut with_mirror = context(state);
        with_mirror.self_mirror = Some(crate::social_mirror::SelfMirrorRef {
            revision_version: 3,
            proposition_id: 7,
            area_code: crate::social_mirror::MirrorTargetArea::CapabilityReference.code(),
            target_ref_key: 21,
            disposition_code: crate::social_mirror::MirrorDisposition::Accepted.code(),
            conflict_code: crate::social_mirror::MirrorConflict::None.code(),
            bias_flag_mask: 0,
            source_grade_code: crate::social_mirror::MirrorSourceGrade::DirectObserved.code(),
            source_weight_bp: 10_000,
            confidence_bp: 10_000,
            evidence_id: 9,
            parent_event_id: 8,
        });
        assert_eq!(engine.generate(with_mirror, 1), without_mirror);
    }

    fn max_identity_hint() -> IdentityValueHint {
        IdentityValueHint {
            active: true,
            reason: IdentityHintReason::Active,
            scope: 4,
            stable_count: 32,
            consistency_bp: IDENTITY_CONSISTENCY_CAP_BP,
            action_consistency_bp: [10_000; ACTION_SLOTS],
            value_tokens: [10, 11, 12, 13],
            model_version: 7,
        }
    }

    fn goal_state() -> PlanState {
        PlanState {
            goal_progress_bp: 2_000,
            threat_bp: 3_000,
            uncertainty_bp: 4_000,
            energy_bp: 10_000,
            maintenance_bp: 1_000,
            integrity_bp: 10_000,
            hpa_bp: 1_000,
            social_bp: 5_000,
            ..PlanState::default()
        }
    }

    fn goal_context() -> DecisionContext {
        let mut context = context(goal_state());
        context.active_goal = Some(GoalContext {
            id: 1,
            kind: GoalKind::Resource,
            priority_bp: 8_000,
            progress_bp: 0,
            review_at_ns: 100,
        });
        context
    }

    #[test]
    fn identity_hint_defaults_to_neutral_and_keeps_the_baseline_ledgers() {
        let engine = DecisionEngine::default();
        let baseline = engine.generate(goal_context(), 1);
        let mut neutral = goal_context();
        neutral.identity = IdentityValueHint::neutral(IdentityHintReason::NeutralDefault, 0);
        assert!(neutral.identity.is_neutral());
        assert_eq!(engine.generate(neutral, 1), baseline);

        let mut inactive = goal_context();
        inactive.identity = IdentityValueHint {
            active: false,
            reason: IdentityHintReason::ConflictActive,
            scope: 4,
            ..max_identity_hint()
        };
        assert_eq!(engine.generate(inactive, 1), baseline);
        assert_eq!(inactive.identity.slot_bp(ActionKind::Observe), 0);
    }

    #[test]
    fn identity_hint_only_raises_consistency_within_the_locked_cap() {
        let engine = DecisionEngine::default();
        let baseline = engine.generate(goal_context(), 1);
        let mut hinted = goal_context();
        hinted.identity = max_identity_hint();
        let options = engine.generate(hinted, 1);

        assert_eq!(options.len(), baseline.len());
        for (hinted_option, baseline_option) in options.iter().zip(baseline.iter()) {
            assert_eq!(hinted_option.kind, baseline_option.kind);
            assert_eq!(hinted_option.id, baseline_option.id);
            assert_eq!(hinted_option.risk, baseline_option.risk);
            assert_eq!(hinted_option.reversible, baseline_option.reversible);
            assert_eq!(hinted_option.goal_id, baseline_option.goal_id);
            let delta = hinted_option
                .ledgers
                .consistency_bp
                .saturating_sub(baseline_option.ledgers.consistency_bp);
            let expected = hinted.identity.slot_bp(hinted_option.kind);
            assert_eq!(delta, expected);
            assert!(delta <= IDENTITY_CONSISTENCY_CAP_BP);
            // 任何其他账本都不得被身份提示改动：Safety/Maintenance 不降低、成本不上升。
            assert_eq!(
                hinted_option.ledgers.goal_bp,
                baseline_option.ledgers.goal_bp
            );
            assert_eq!(
                hinted_option.ledgers.information_bp,
                baseline_option.ledgers.information_bp
            );
            assert_eq!(
                hinted_option.ledgers.capability_bp,
                baseline_option.ledgers.capability_bp
            );
            assert_eq!(
                hinted_option.ledgers.maintenance_bp,
                baseline_option.ledgers.maintenance_bp
            );
            assert_eq!(
                hinted_option.ledgers.relationship_bp,
                baseline_option.ledgers.relationship_bp
            );
            assert_eq!(
                hinted_option.ledgers.risk_cost_bp,
                baseline_option.ledgers.risk_cost_bp
            );
            assert_eq!(
                hinted_option.ledgers.resource_cost_bp,
                baseline_option.ledgers.resource_cost_bp
            );
            assert!(hinted_option.ledgers.is_valid());
        }
    }

    #[test]
    fn identity_hint_slots_are_limited_to_cautious_action_kinds() {
        for kind in [
            ActionKind::AdvanceGoal,
            ActionKind::Wait,
            ActionKind::Sleep,
            ActionKind::AbandonGoal,
        ] {
            assert!(!IDENTITY_HINT_ALLOWED_KINDS.contains(&kind));
            assert_eq!(max_identity_hint().slot_bp(kind), 0);
        }
        for kind in IDENTITY_HINT_ALLOWED_KINDS {
            assert_eq!(
                max_identity_hint().slot_bp(kind),
                IDENTITY_CONSISTENCY_CAP_BP
            );
        }
        assert!(IDENTITY_CONSISTENCY_CAP_BP <= 10_000);
        assert!(IDENTITY_VALUE_CONSISTENCY_BP <= IDENTITY_CONSISTENCY_CAP_BP);
    }

    #[test]
    fn identity_hint_cannot_bypass_any_safety_gate() {
        let engine = DecisionEngine::new(DecisionPolicy::default());
        let option = |id: u32, kind: ActionKind, risk: f32, reversible: bool| ActionOption {
            id,
            kind,
            goal_id: None,
            risk,
            reversible,
            ambiguity_bp: 0,
            consequence_bp: 0,
            clarification: None,
            ledgers: ValueLedgers::new(1_000, 1_000, 1_000, 1_000, 1_000, 1_000, 0, 0),
            switch_cost_bp: 0,
            duration_ns: 1,
            effect: StateEffect::default(),
            repeat_key: id as u64,
        };
        let mut options = vec![
            option(1, ActionKind::Observe, 0.99, false),
            option(2, ActionKind::AdvanceGoal, 0.05, true),
            option(3, ActionKind::Maintain, 0.05, true),
            option(4, ActionKind::Observe, 0.05, true),
            option(5, ActionKind::Wait, 0.05, true),
        ];
        options[1].ambiguity_bp = 9_000;
        options[1].consequence_bp = 9_000;
        options[2].ledgers.consistency_bp = 10_001;
        options[4].repeat_key = options[3].repeat_key;

        let baseline = engine.decide_options(options.clone(), goal_context());
        let mut hinted = goal_context();
        hinted.identity = max_identity_hint();
        let with_hint = engine.decide_options(options, hinted);

        assert_eq!(baseline.denied, with_hint.denied);
        assert!(baseline
            .denied
            .iter()
            .any(|entry| entry.reason == DeniedReason::SafetyGate));
        assert!(baseline
            .denied
            .iter()
            .any(|entry| entry.reason == DeniedReason::AmbiguityConfirmationRequired));
        assert!(baseline
            .denied
            .iter()
            .any(|entry| entry.reason == DeniedReason::InvalidLedger));
        assert!(baseline
            .denied
            .iter()
            .any(|entry| entry.reason == DeniedReason::Duplicate));
    }

    #[test]
    fn identity_hint_never_creates_options_or_goals() {
        let engine = DecisionEngine::default();
        let baseline = engine.generate(goal_context(), 1);
        let mut hinted = goal_context();
        hinted.identity = max_identity_hint();
        let options = engine.generate(hinted, 1);

        let kinds = |options: &[ActionOption]| {
            let mut kinds = options
                .iter()
                .map(|option| option.kind.code())
                .collect::<Vec<_>>();
            kinds.sort_unstable();
            kinds
        };
        assert_eq!(kinds(&options), kinds(&baseline));
        assert!(options
            .iter()
            .all(|option| option.goal_id.is_none() || option.goal_id == Some(1)));
    }

    #[test]
    fn identity_hint_reason_codes_stay_closed() {
        assert_eq!(IdentityHintReason::COUNT, 8);
        for reason in [
            IdentityHintReason::NeutralDefault,
            IdentityHintReason::NoStableValue,
            IdentityHintReason::ScopeMismatch,
            IdentityHintReason::ConflictActive,
            IdentityHintReason::ReviewDue,
            IdentityHintReason::MigrationPending,
            IdentityHintReason::ModelVersionStale,
            IdentityHintReason::Active,
        ] {
            assert_eq!(IdentityHintReason::from_code(reason.code()), Some(reason));
        }
        assert_eq!(IdentityHintReason::from_code(8), None);
        assert!(IdentityHintReason::Active.is_active());
        assert!(!IdentityHintReason::ConflictActive.is_active());
        assert_eq!(
            IdentityValueHint::default(),
            IdentityValueHint::neutral(IdentityHintReason::NeutralDefault, 0)
        );
    }
}
