//! M24 学习模块：按情境分桶的轻量期望奖励 / 误差 EMA 账本。
//!
//! 所有状态变化均为确定性整数运算：无随机数、无网络、无浮点。BP（basis point）
//! 取值域约定为 0..=10_000；奖励值域为 -10_000..=10_000。
//!
//! 热账本有界：`entries` 受容量约束；更新历史只保留有界近期窗口用于审计，
//! [`LearningSnapshot`] 不落完整更新历史，只保存累计计数。

use std::collections::{BTreeMap, VecDeque};

use crate::decision::ActionKind;
use crate::goal::GoalKind;

/// 默认条目容量。
pub const DEFAULT_LEARNING_CAPACITY: usize = 256;
/// 内存中保留的近期更新窗口上限（超出即丢弃最旧记录）。
pub const DEFAULT_UPDATE_HISTORY_CAPACITY: usize = 64;
/// 奖励 / BP 上界（基点，10_000 = 100%）。
pub const BP_MAX: u16 = 10_000;
/// 奖励下界（基点）。
pub const REWARD_MIN: i32 = -10_000;
/// 奖励上界（基点）。
pub const REWARD_MAX: i32 = 10_000;
/// 快速 EMA α：500bp = 5%。
pub const FAST_ALPHA_BP: u16 = 500;
/// 慢速 EMA α：100bp = 1%。
pub const SLOW_ALPHA_BP: u16 = 100;
/// 误差 EMA 初始值（基点）。
pub const INITIAL_ERROR_BP: u16 = 5_000;
/// 情境分桶宽度（基点）：2_500bp 一桶，2bit 可表示 0..=3 四桶。
const BUCKET_WIDTH_BP: u16 = 2_500;
/// `goal_kind` 缺失时在 key 中占用的 3bit 代码。
const GOAL_NONE_CODE: u16 = 7;

/// 动作槽位数（与 [`ActionKind`] 一一对应）。
pub const ACTION_SLOTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningRateProfile {
    pub fast_alpha_bp: u16,
    pub slow_alpha_bp: u16,
}

impl Default for LearningRateProfile {
    fn default() -> Self {
        Self {
            fast_alpha_bp: FAST_ALPHA_BP,
            slow_alpha_bp: SLOW_ALPHA_BP,
        }
    }
}

/// 一条已完成动作的反馈，由 Runtime 组装后送入学习账本。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningFeedback {
    /// 幂等结果编号；<= [`LearningLedger::last_outcome_id`] 视为重复。
    pub outcome_id: u64,
    /// 逻辑时间（纳秒）。
    pub time_ns: u64,
    pub action_kind: ActionKind,
    pub goal_kind: Option<GoalKind>,
    /// 威胁水位 0..=10_000。
    pub threat_bp: u16,
    /// 不确定水位 0..=10_000。
    pub uncertainty_bp: u16,
    /// 能量水位 0..=10_000。
    pub energy_bp: u16,
    /// 维护水位 0..=10_000。
    pub maintenance_bp: u16,
    /// 奖励信号，落库前 clamp 到 -10_000..=10_000。
    pub reward_bp: i32,
    /// 结果是否成功。
    pub success: bool,
}

/// 情境指导的命中层级：精确命中优先，逐级放宽回退，绝不跨动作混桶。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningFallback {
    /// 精确情境命中（动作 + 目标类型 + 四水位桶）。
    Exact,
    /// 回退到同动作 + 同目标类型（忽略水位桶）。
    ActionGoal,
    /// 回退到同动作全局（忽略目标类型与水位桶）。
    Action,
    /// 该动作下无任何条目。
    None,
}

impl LearningFallback {
    pub const fn code(self) -> u16 {
        match self {
            Self::Exact => 0,
            Self::ActionGoal => 1,
            Self::Action => 2,
            Self::None => 3,
        }
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Exact),
            1 => Some(Self::ActionGoal),
            2 => Some(Self::Action),
            3 => Some(Self::None),
            _ => None,
        }
    }
}

/// 账本对某一情境 / 全部动作给出的静态指导。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningHint {
    /// 慢速误差相对快速误差的正差：慢 - 快（不为负），越大代表走势向好。
    pub progress_bp: u16,
    /// 由该情境条目尝试次数有界增长得到的置信度 0..=10_000。
    pub confidence_bp: u16,
    /// 命中层级 / 回退路径。
    pub fallback: LearningFallback,
    /// 各动作映射到 0..=10_000 的期望价值（索引为 [`ActionKind`] code）。
    pub action_value_bp: [u16; ACTION_SLOTS],
    /// 各动作当前的置信度 0..=10_000。
    pub action_confidence_bp: [u16; ACTION_SLOTS],
    /// 各动作槽位各自的命中层级 / 回退路径，与价值、置信度一一对应。
    pub action_fallback: [LearningFallback; ACTION_SLOTS],
}

impl Default for LearningHint {
    fn default() -> Self {
        Self {
            progress_bp: 0,
            confidence_bp: 0,
            fallback: LearningFallback::None,
            action_value_bp: [NEUTRAL_VALUE_BP; ACTION_SLOTS],
            action_confidence_bp: [0; ACTION_SLOTS],
            action_fallback: [LearningFallback::None; ACTION_SLOTS],
        }
    }
}

/// 单个情境条目持久化后的可序列化状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningEntryState {
    /// 打包后的情境 key。
    pub key: u32,
    pub action_kind: ActionKind,
    pub goal_kind: Option<GoalKind>,
    /// 期望奖励，固定点基点，范围 -10_000..=10_000。
    pub expected_reward_bp: i32,
    /// 快速误差 EMA（基点）。
    pub fast_error_bp: u16,
    /// 慢速误差 EMA（基点）。
    pub slow_error_bp: u16,
    /// 累计尝试次数。
    pub attempts: u32,
    pub created_at_ns: u64,
    pub updated_at_ns: u64,
}

/// 一次成功应用到账本的学习更新（追加持久化 / 回放 DTO）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningUpdate {
    pub outcome_id: u64,
    pub time_ns: u64,
    pub action_kind: ActionKind,
    pub goal_kind: Option<GoalKind>,
    pub threat_bp: u16,
    pub uncertainty_bp: u16,
    pub energy_bp: u16,
    pub maintenance_bp: u16,
    /// 已 clamp 后的奖励。
    pub reward_bp: i32,
    pub success: bool,
    /// 打包后的情境 key。
    pub key: u32,
    /// 应用后期望奖励。
    pub expected_reward_bp: i32,
    pub fast_error_bp: u16,
    pub slow_error_bp: u16,
    pub attempts: u32,
}

/// 账本整体快照：只持有有界条目、编号水位与累计更新计数，不含完整更新历史。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningSnapshot {
    pub next_outcome_id: u64,
    pub last_outcome_id: u64,
    /// 历史累计成功应用次数（跨重放单调不减）。
    pub updates_count: u64,
    pub entries: Vec<LearningEntryState>,
}

impl Default for LearningSnapshot {
    fn default() -> Self {
        Self {
            next_outcome_id: 1,
            last_outcome_id: 0,
            updates_count: 0,
            entries: Vec::new(),
        }
    }
}

/// `apply` / `preview` 的产出：是否重复、可选更新、当前指导。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningApplication {
    pub duplicate: bool,
    pub update: Option<LearningUpdate>,
    pub hint: LearningHint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningError {
    /// BP 字段超出 0..=10_000。
    InvalidBp { field: &'static str, value: u16 },
    /// 结果编号非法（0 或 `u64::MAX`）。
    InvalidOutcome(u64),
    /// 条目容量非法（0）。
    Capacity(usize),
    /// 快照损坏。
    CorruptedSnapshot,
    /// EMA 速率非法。
    InvalidRate {
        fast_alpha_bp: u16,
        slow_alpha_bp: u16,
    },
}

const NEUTRAL_VALUE_BP: u16 = 5_000;

/// 把水位 BP 压入 2bit 桶（0..=3）。
fn bucket(bp: u16) -> u32 {
    (bp / BUCKET_WIDTH_BP).min(3) as u32
}

/// 打包情境 key：actionKind(4bit) + goalKind(3bit, None=7) + 四个水位各 2bit。
pub fn pack_key(
    action_kind: ActionKind,
    goal_kind: Option<GoalKind>,
    threat_bp: u16,
    uncertainty_bp: u16,
    energy_bp: u16,
    maintenance_bp: u16,
) -> u32 {
    let goal_code = goal_kind.map(GoalKind::code).unwrap_or(GOAL_NONE_CODE);
    u32::from(action_kind.code())
        | (u32::from(goal_code) << 4)
        | (bucket(threat_bp) << 7)
        | (bucket(uncertainty_bp) << 9)
        | (bucket(energy_bp) << 11)
        | (bucket(maintenance_bp) << 13)
}

fn key_action_code(key: u32) -> u16 {
    (key & 0x0F) as u16
}

fn key_goal_code(key: u32) -> u16 {
    ((key >> 4) & 0x07) as u16
}

fn ema_u16(current: u16, sample: u16, alpha_bp: u16) -> u16 {
    let delta = i32::from(sample) - i32::from(current);
    let next = i32::from(current) + (i32::from(alpha_bp) * delta) / i32::from(BP_MAX);
    next.clamp(0, i32::from(BP_MAX)) as u16
}

fn ema_i32(current: i32, sample: i32, alpha_bp: u16) -> i32 {
    let delta = sample - current;
    current + (i32::from(alpha_bp) * delta) / i32::from(BP_MAX)
}

/// 尝试次数 → 有界置信度：`10_000 * n / (n + 4)`，0 次为 0，渐近 10_000。
/// 使用 u64 饱和运算，避免 attempts 很大时 debug 模式溢出。
fn confidence_bp(attempts: u32) -> u16 {
    let n = u64::from(attempts);
    let value = (BP_MAX as u64).saturating_mul(n) / (n + 4);
    value.min(BP_MAX as u64) as u16
}

/// 期望奖励（-10_000..=10_000）线性映射到 0..=10_000 的动作价值。
fn reward_to_value(expected: i32) -> u16 {
    let clamped = expected.clamp(REWARD_MIN, REWARD_MAX);
    ((clamped + REWARD_MAX) / 2).clamp(0, REWARD_MAX) as u16
}

#[derive(Clone, Debug)]
struct Entry {
    state: LearningEntryState,
}

impl Entry {
    fn initial(key: u32, feedback: &LearningFeedback) -> Self {
        Self {
            state: LearningEntryState {
                key,
                action_kind: feedback.action_kind,
                goal_kind: feedback.goal_kind,
                expected_reward_bp: 0,
                fast_error_bp: INITIAL_ERROR_BP,
                slow_error_bp: INITIAL_ERROR_BP,
                attempts: 0,
                created_at_ns: feedback.time_ns,
                updated_at_ns: feedback.time_ns,
            },
        }
    }

    /// 在条目上应用一次反馈，返回产生的更新记录（不改动账本归属）。
    fn apply(&mut self, feedback: &LearningFeedback, reward: i32) -> LearningUpdate {
        self.apply_with_rate(feedback, reward, LearningRateProfile::default())
    }

    fn apply_with_rate(
        &mut self,
        feedback: &LearningFeedback,
        reward: i32,
        rate: LearningRateProfile,
    ) -> LearningUpdate {
        let sample_error = (reward - self.state.expected_reward_bp)
            .abs()
            .clamp(0, REWARD_MAX) as u16;
        self.state.expected_reward_bp =
            ema_i32(self.state.expected_reward_bp, reward, rate.fast_alpha_bp);
        self.state.fast_error_bp =
            ema_u16(self.state.fast_error_bp, sample_error, rate.fast_alpha_bp);
        self.state.slow_error_bp =
            ema_u16(self.state.slow_error_bp, sample_error, rate.slow_alpha_bp);
        self.state.attempts = self.state.attempts.saturating_add(1);
        // M45.5：与存储侧重放同口径——`updated_at_ns` 单调不降，避免逻辑时钟回退
        // （真实进程重启）写出 `created_at_ns > updated_at_ns` 的不可恢复条目。
        self.state.updated_at_ns = self.state.updated_at_ns.max(feedback.time_ns);
        LearningUpdate {
            outcome_id: feedback.outcome_id,
            time_ns: feedback.time_ns,
            action_kind: feedback.action_kind,
            goal_kind: feedback.goal_kind,
            threat_bp: feedback.threat_bp,
            uncertainty_bp: feedback.uncertainty_bp,
            energy_bp: feedback.energy_bp,
            maintenance_bp: feedback.maintenance_bp,
            reward_bp: reward,
            success: feedback.success,
            key: self.state.key,
            expected_reward_bp: self.state.expected_reward_bp,
            fast_error_bp: self.state.fast_error_bp,
            slow_error_bp: self.state.slow_error_bp,
            attempts: self.state.attempts,
        }
    }
}

/// 学习账本：情境分桶 → 期望奖励 / 快慢误差 EMA。
#[derive(Clone, Debug)]
pub struct LearningLedger {
    capacity: usize,
    history_capacity: usize,
    entries: BTreeMap<u32, Entry>,
    recent: VecDeque<LearningUpdate>,
    updates_count: u64,
    next_outcome_id: u64,
    last_outcome_id: u64,
}

impl Default for LearningLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl LearningLedger {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_LEARNING_CAPACITY)
            .expect("default learning capacity is non-zero")
    }

    /// 指定条目容量；容量为 0 明确拒绝（[`LearningError::Capacity`]）。
    pub fn with_capacity(capacity: usize) -> Result<Self, LearningError> {
        if capacity == 0 {
            return Err(LearningError::Capacity(0));
        }
        Ok(Self {
            capacity,
            history_capacity: DEFAULT_UPDATE_HISTORY_CAPACITY,
            entries: BTreeMap::new(),
            recent: VecDeque::with_capacity(DEFAULT_UPDATE_HISTORY_CAPACITY),
            updates_count: 0,
            next_outcome_id: 1,
            last_outcome_id: 0,
        })
    }

    /// 下一个可用结果编号（从 1 开始；仅在成功应用后推进）。
    pub fn next_outcome_id(&self) -> u64 {
        self.next_outcome_id
    }

    /// 最近一次已应用结果编号；空账本为 0。
    pub fn last_outcome_id(&self) -> u64 {
        self.last_outcome_id
    }

    /// 历史累计成功应用次数。
    pub fn updates_count(&self) -> u64 {
        self.updates_count
    }

    /// 只推进编号水位，不改条目与计数。用于中止已落盘候选：其学习效果被撤销，
    /// 但编号不复用（避免后续动作再次撞上同一阻塞候选）。水位只增不减。
    pub fn advance_watermark_to(&mut self, outcome_id: u64) -> Result<(), LearningError> {
        if outcome_id == 0 || outcome_id == u64::MAX {
            return Err(LearningError::InvalidOutcome(outcome_id));
        }
        if outcome_id <= self.last_outcome_id {
            return Ok(());
        }
        self.last_outcome_id = outcome_id;
        self.next_outcome_id = outcome_id
            .checked_add(1)
            .ok_or(LearningError::InvalidOutcome(outcome_id))?;
        Ok(())
    }

    /// 有界近期更新窗口（不代表完整历史）。返回完整窗口，含 VecDeque 回绕后的两段。
    pub fn updates(&self) -> Vec<LearningUpdate> {
        let (front, back) = self.recent.as_slices();
        front.iter().chain(back.iter()).cloned().collect()
    }

    /// 当前情境条目数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, key: u32) -> Option<&LearningEntryState> {
        self.entries.get(&key).map(|entry| &entry.state)
    }

    /// 按动作 / 目标 / 水位查询当前指导。
    ///
    /// 上下文动作的命中层级见 [`LearningHint::fallback`]；每个动作槽位各自按
    /// “精确水位桶 → 同动作+同目标 → 同动作全局”解析，结果记入
    /// [`LearningHint::action_fallback`]，不跨动作混桶取 max。
    pub fn hint(
        &self,
        action_kind: ActionKind,
        goal_kind: Option<GoalKind>,
        threat_bp: u16,
        uncertainty_bp: u16,
        energy_bp: u16,
        maintenance_bp: u16,
    ) -> LearningHint {
        let (resolved, fallback) = self.resolve(
            action_kind,
            goal_kind,
            threat_bp,
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
        );

        let mut hint = LearningHint::default();
        hint.fallback = fallback;
        if let Some(entry) = resolved {
            hint.progress_bp = entry.slow_error_bp.saturating_sub(entry.fast_error_bp);
            hint.confidence_bp = confidence_bp(entry.attempts);
        }
        for index in 0..ACTION_SLOTS {
            let Some(slot_action) = ActionKind::from_code(index as u16) else {
                continue;
            };
            let (entry, slot_fallback) = self.resolve(
                slot_action,
                goal_kind,
                threat_bp,
                uncertainty_bp,
                energy_bp,
                maintenance_bp,
            );
            hint.action_fallback[index] = slot_fallback;
            if let Some(entry) = entry {
                hint.action_value_bp[index] = reward_to_value(entry.expected_reward_bp);
                hint.action_confidence_bp[index] = confidence_bp(entry.attempts);
            }
        }
        hint
    }

    /// 逐级回退解析：精确情境 → 同动作+同目标 → 同动作全局；不跨动作混桶。
    fn resolve(
        &self,
        action_kind: ActionKind,
        goal_kind: Option<GoalKind>,
        threat_bp: u16,
        uncertainty_bp: u16,
        energy_bp: u16,
        maintenance_bp: u16,
    ) -> (Option<&LearningEntryState>, LearningFallback) {
        let key = pack_key(
            action_kind,
            goal_kind,
            threat_bp,
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
        );
        if let Some(entry) = self.entries.get(&key) {
            return (Some(&entry.state), LearningFallback::Exact);
        }
        let same_action_goal =
            best_fallback_candidate(self.entries.values().map(|entry| &entry.state), |entry| {
                entry.action_kind == action_kind && entry.goal_kind == goal_kind
            });
        if let Some(entry) = same_action_goal {
            return (Some(entry), LearningFallback::ActionGoal);
        }
        let same_action =
            best_fallback_candidate(self.entries.values().map(|entry| &entry.state), |entry| {
                entry.action_kind == action_kind
            });
        match same_action {
            Some(entry) => (Some(entry), LearningFallback::Action),
            None => (None, LearningFallback::None),
        }
    }

    /// 不改变账本状态，预演一次反馈将产生的更新与指导。
    ///
    /// 反馈字段非法时返回空更新（`update` 为 `None`）；编号重复时 `duplicate = true`。
    pub fn preview(&self, feedback: &LearningFeedback) -> LearningApplication {
        if validate_feedback(feedback).is_err()
            || feedback.outcome_id == 0
            || feedback.outcome_id == u64::MAX
        {
            return LearningApplication {
                duplicate: false,
                update: None,
                hint: self.hint(
                    feedback.action_kind,
                    feedback.goal_kind,
                    feedback.threat_bp,
                    feedback.uncertainty_bp,
                    feedback.energy_bp,
                    feedback.maintenance_bp,
                ),
            };
        }
        if feedback.outcome_id <= self.last_outcome_id {
            return LearningApplication {
                duplicate: true,
                update: None,
                hint: self.hint(
                    feedback.action_kind,
                    feedback.goal_kind,
                    feedback.threat_bp,
                    feedback.uncertainty_bp,
                    feedback.energy_bp,
                    feedback.maintenance_bp,
                ),
            };
        }
        let reward = feedback.reward_bp.clamp(REWARD_MIN, REWARD_MAX);
        let key = pack_key(
            feedback.action_kind,
            feedback.goal_kind,
            feedback.threat_bp,
            feedback.uncertainty_bp,
            feedback.energy_bp,
            feedback.maintenance_bp,
        );
        let mut entry = match self.entries.get(&key) {
            Some(existing) => existing.clone(),
            None => Entry::initial(key, feedback),
        };
        let update = entry.apply(feedback, reward);
        LearningApplication {
            duplicate: false,
            update: Some(update),
            hint: self.hint(
                feedback.action_kind,
                feedback.goal_kind,
                feedback.threat_bp,
                feedback.uncertainty_bp,
                feedback.energy_bp,
                feedback.maintenance_bp,
            ),
        }
    }

    /// 应用一条反馈；重复编号直接返回 `duplicate`，不推进编号、不产生更新。
    pub fn apply(
        &mut self,
        feedback: &LearningFeedback,
    ) -> Result<LearningApplication, LearningError> {
        self.apply_with_rate(feedback, LearningRateProfile::default())
    }

    /// 使用调用方提供的确定性 EMA 速率应用反馈；不改变持久化 DTO。
    pub fn apply_with_rate(
        &mut self,
        feedback: &LearningFeedback,
        rate: LearningRateProfile,
    ) -> Result<LearningApplication, LearningError> {
        if rate.fast_alpha_bp == 0
            || rate.slow_alpha_bp == 0
            || rate.fast_alpha_bp > BP_MAX
            || rate.slow_alpha_bp > BP_MAX
        {
            return Err(LearningError::InvalidRate {
                fast_alpha_bp: rate.fast_alpha_bp,
                slow_alpha_bp: rate.slow_alpha_bp,
            });
        }
        validate_feedback(feedback)?;
        if feedback.outcome_id == 0 || feedback.outcome_id == u64::MAX {
            return Err(LearningError::InvalidOutcome(feedback.outcome_id));
        }
        if feedback.outcome_id <= self.last_outcome_id {
            return Ok(LearningApplication {
                duplicate: true,
                update: None,
                hint: self.hint(
                    feedback.action_kind,
                    feedback.goal_kind,
                    feedback.threat_bp,
                    feedback.uncertainty_bp,
                    feedback.energy_bp,
                    feedback.maintenance_bp,
                ),
            });
        }
        let reward = feedback.reward_bp.clamp(REWARD_MIN, REWARD_MAX);
        let key = pack_key(
            feedback.action_kind,
            feedback.goal_kind,
            feedback.threat_bp,
            feedback.uncertainty_bp,
            feedback.energy_bp,
            feedback.maintenance_bp,
        );
        if !self.entries.contains_key(&key) {
            self.evict_if_needed();
        }
        let mut entry = match self.entries.remove(&key) {
            Some(existing) => existing,
            None => Entry::initial(key, feedback),
        };
        let update = entry.apply_with_rate(feedback, reward, rate);
        self.entries.insert(key, entry);
        self.push_recent(update.clone());
        self.updates_count = self.updates_count.saturating_add(1);
        self.last_outcome_id = feedback.outcome_id;
        self.next_outcome_id = feedback
            .outcome_id
            .checked_add(1)
            .ok_or(LearningError::InvalidOutcome(feedback.outcome_id))?;
        Ok(LearningApplication {
            duplicate: false,
            update: Some(update),
            hint: self.hint(
                feedback.action_kind,
                feedback.goal_kind,
                feedback.threat_bp,
                feedback.uncertainty_bp,
                feedback.energy_bp,
                feedback.maintenance_bp,
            ),
        })
    }

    fn push_recent(&mut self, update: LearningUpdate) {
        if self.history_capacity == 0 {
            return;
        }
        if self.recent.len() == self.history_capacity {
            self.recent.pop_front();
        }
        self.recent.push_back(update);
    }

    /// 容量满时确定性淘汰：attempts 最少 → 最旧（updated_at_ns 最小）→ key 最小。
    fn evict_if_needed(&mut self) {
        if self.capacity == 0 || self.entries.len() < self.capacity {
            return;
        }
        let victim = self
            .entries
            .iter()
            .min_by(|(a_key, a), (b_key, b)| {
                a.state
                    .attempts
                    .cmp(&b.state.attempts)
                    .then_with(|| a.state.updated_at_ns.cmp(&b.state.updated_at_ns))
                    .then_with(|| a_key.cmp(b_key))
            })
            .map(|(key, _)| *key);
        if let Some(victim) = victim {
            self.entries.remove(&victim);
        }
    }

    pub fn snapshot(&self) -> LearningSnapshot {
        let mut entries: Vec<_> = self
            .entries
            .values()
            .map(|entry| entry.state.clone())
            .collect();
        entries.sort_by_key(|entry| entry.key);
        LearningSnapshot {
            next_outcome_id: self.next_outcome_id,
            last_outcome_id: self.last_outcome_id,
            updates_count: self.updates_count,
            entries,
        }
    }

    /// 从快照恢复。要求 `next_outcome_id == last_outcome_id + 1`（last=0 时 next=1），
    /// 条目按 key 确定性升序，且条目的动作 / 目标代码与 key 位段一致。
    pub fn restore(&mut self, snapshot: LearningSnapshot) -> Result<usize, LearningError> {
        let expected_next = snapshot
            .last_outcome_id
            .checked_add(1)
            .ok_or(LearningError::CorruptedSnapshot)?;
        if snapshot.next_outcome_id != expected_next {
            return Err(LearningError::CorruptedSnapshot);
        }
        if snapshot.entries.len() > self.capacity {
            return Err(LearningError::CorruptedSnapshot);
        }
        let mut entries = BTreeMap::new();
        let mut previous_key: Option<u32> = None;
        for state in &snapshot.entries {
            validate_entry(state)?;
            if let Some(previous) = previous_key {
                if state.key <= previous {
                    return Err(LearningError::CorruptedSnapshot);
                }
            }
            previous_key = Some(state.key);
            if entries
                .insert(
                    state.key,
                    Entry {
                        state: state.clone(),
                    },
                )
                .is_some()
            {
                return Err(LearningError::CorruptedSnapshot);
            }
        }

        self.entries = entries;
        self.recent.clear();
        self.updates_count = snapshot.updates_count;
        self.last_outcome_id = snapshot.last_outcome_id;
        self.next_outcome_id = snapshot.next_outcome_id;
        Ok(self.entries.len())
    }
}

/// 回退候选的确定性挑选：`attempts` 最大 → `updated_at_ns` 最新 → `key` 最小；
/// 只取单条候选，不跨情境平均。
fn best_fallback_candidate<'a>(
    entries: impl Iterator<Item = &'a LearningEntryState>,
    matches: impl Fn(&LearningEntryState) -> bool,
) -> Option<&'a LearningEntryState> {
    entries.filter(|entry| matches(*entry)).max_by(|a, b| {
        a.attempts
            .cmp(&b.attempts)
            .then(a.updated_at_ns.cmp(&b.updated_at_ns))
            .then(b.key.cmp(&a.key))
    })
}

fn validate_entry(state: &LearningEntryState) -> Result<(), LearningError> {
    if state.key >> 15 != 0
        || state.expected_reward_bp < REWARD_MIN
        || state.expected_reward_bp > REWARD_MAX
        || state.fast_error_bp > BP_MAX
        || state.slow_error_bp > BP_MAX
        || state.attempts == 0
        || state.created_at_ns > state.updated_at_ns
    {
        return Err(LearningError::CorruptedSnapshot);
    }
    if ActionKind::from_code(key_action_code(state.key)) != Some(state.action_kind) {
        return Err(LearningError::CorruptedSnapshot);
    }
    let goal_code = key_goal_code(state.key);
    let decoded_goal = match goal_code {
        GOAL_NONE_CODE => None,
        code => GoalKind::from_code(code)
            .map(Some)
            .ok_or(LearningError::CorruptedSnapshot)?,
    };
    if decoded_goal != state.goal_kind {
        return Err(LearningError::CorruptedSnapshot);
    }
    Ok(())
}

fn validate_feedback(feedback: &LearningFeedback) -> Result<(), LearningError> {
    for (field, value) in [
        ("threat_bp", feedback.threat_bp),
        ("uncertainty_bp", feedback.uncertainty_bp),
        ("energy_bp", feedback.energy_bp),
        ("maintenance_bp", feedback.maintenance_bp),
    ] {
        if value > BP_MAX {
            return Err(LearningError::InvalidBp { field, value });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision::ActionKind::*;
    use crate::goal::GoalKind::*;

    fn feedback(
        outcome_id: u64,
        action: ActionKind,
        reward: i32,
        success: bool,
    ) -> LearningFeedback {
        LearningFeedback {
            outcome_id,
            time_ns: outcome_id * 10,
            action_kind: action,
            goal_kind: Some(Resource),
            threat_bp: 1_000,
            uncertainty_bp: 2_000,
            energy_bp: 3_000,
            maintenance_bp: 4_000,
            reward_bp: reward,
            success,
        }
    }

    fn custom_fb(id: u64, time_ns: u64, threat: u16, reward: i32) -> LearningFeedback {
        LearningFeedback {
            outcome_id: id,
            time_ns,
            action_kind: AdvanceGoal,
            goal_kind: Some(Resource),
            threat_bp: threat,
            uncertainty_bp: 0,
            energy_bp: 0,
            maintenance_bp: 0,
            reward_bp: reward,
            success: reward > 0,
        }
    }

    #[test]
    fn fresh_ledger_starts_at_one_and_advances_only_on_apply() {
        let mut ledger = LearningLedger::new();
        assert_eq!(ledger.next_outcome_id(), 1);
        assert_eq!(ledger.last_outcome_id(), 0);
        assert!(ledger.is_empty());

        let preview = ledger.preview(&feedback(1, AdvanceGoal, 6_000, true));
        assert!(!preview.duplicate);
        assert!(preview.update.is_some());
        assert_eq!(ledger.next_outcome_id(), 1);

        let applied = ledger
            .apply(&feedback(1, AdvanceGoal, 6_000, true))
            .unwrap();
        assert!(!applied.duplicate);
        assert!(applied.update.is_some());
        assert_eq!(ledger.last_outcome_id(), 1);
        assert_eq!(ledger.next_outcome_id(), 2);
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger.updates_count(), 1);
        assert_eq!(ledger.updates().len(), 1);
    }

    #[test]
    fn hpt_rate_profile_scales_ema_without_changing_default() {
        let feedback = feedback(1, AdvanceGoal, 10_000, true);

        let mut default_ledger = LearningLedger::new();
        let default_update = default_ledger.apply(&feedback).unwrap().update.unwrap();
        assert_eq!(default_update.expected_reward_bp, 500);

        let mut fast_ledger = LearningLedger::new();
        let fast_update = fast_ledger
            .apply_with_rate(
                &feedback,
                LearningRateProfile {
                    fast_alpha_bp: 750,
                    slow_alpha_bp: 150,
                },
            )
            .unwrap()
            .update
            .unwrap();
        assert_eq!(fast_update.expected_reward_bp, 750);

        let mut slow_ledger = LearningLedger::new();
        let slow_update = slow_ledger
            .apply_with_rate(
                &feedback,
                LearningRateProfile {
                    fast_alpha_bp: 250,
                    slow_alpha_bp: 50,
                },
            )
            .unwrap()
            .update
            .unwrap();
        assert_eq!(slow_update.expected_reward_bp, 250);
    }

    #[test]
    fn duplicate_outcome_does_not_advance_or_produce_update() {
        let mut ledger = LearningLedger::new();
        ledger
            .apply(&feedback(1, AdvanceGoal, 6_000, true))
            .unwrap();
        let again = ledger
            .apply(&feedback(1, AdvanceGoal, 6_000, true))
            .unwrap();
        assert!(again.duplicate);
        assert!(again.update.is_none());
        assert_eq!(ledger.last_outcome_id(), 1);
        assert_eq!(ledger.next_outcome_id(), 2);
        assert_eq!(ledger.updates_count(), 1);
        assert_eq!(ledger.updates().len(), 1);

        let earlier = ledger
            .apply(&feedback(1, AdvanceGoal, -3_000, false))
            .unwrap();
        assert!(earlier.duplicate);
        assert!(earlier.update.is_none());
        assert_eq!(ledger.updates_count(), 1);
    }

    #[test]
    fn updates_window_is_bounded_and_preserves_order_after_wrap() {
        let mut ledger = LearningLedger::new();
        let total = DEFAULT_UPDATE_HISTORY_CAPACITY + 1;
        for id in 1..=total {
            ledger
                .apply(&feedback(id as u64, AdvanceGoal, 1_000, true))
                .unwrap();
        }
        let recent = ledger.updates();
        assert_eq!(recent.len(), DEFAULT_UPDATE_HISTORY_CAPACITY);
        assert_eq!(recent.first().unwrap().outcome_id, 2);
        assert_eq!(recent.last().unwrap().outcome_id, total as u64);
        let ids: Vec<u64> = recent.iter().map(|update| update.outcome_id).collect();
        assert!(ids.windows(2).all(|window| window[0] < window[1]));
        assert_eq!(ledger.updates_count(), total as u64);
    }

    #[test]
    fn reward_is_clamped_and_expected_reward_moves_toward_reward() {
        let mut ledger = LearningLedger::new();
        let applied = ledger
            .apply(&feedback(1, AdvanceGoal, 99_999, true))
            .unwrap();
        let update = applied.update.unwrap();
        assert_eq!(update.reward_bp, REWARD_MAX);
        // 快速 α=500bp：0 + 5% * 10_000 = 500
        assert_eq!(update.expected_reward_bp, 500);
        let entry = ledger.entry(update.key).unwrap();
        assert_eq!(entry.attempts, 1);
    }

    #[test]
    fn repeated_success_raises_value_and_confidence() {
        let mut ledger = LearningLedger::new();
        for id in 1..=6 {
            ledger
                .apply(&feedback(id, AdvanceGoal, 8_000, true))
                .unwrap();
        }
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 1_000, 2_000, 3_000, 4_000);
        assert_eq!(hint.fallback, LearningFallback::Exact);
        assert!(hint.action_value_bp[AdvanceGoal as usize] > NEUTRAL_VALUE_BP);
        assert!(hint.confidence_bp > 0);
        let entry = ledger
            .entry(pack_key(
                AdvanceGoal,
                Some(Resource),
                1_000,
                2_000,
                3_000,
                4_000,
            ))
            .unwrap();
        assert_eq!(entry.attempts, 6);
        assert_eq!(entry.updated_at_ns, 60);
    }

    #[test]
    fn hint_falls_back_by_action_then_action_global_without_mixing() {
        let mut ledger = LearningLedger::new();
        // 同动作 AdvanceGoal、目标 Safety、不同水位桶。
        let mut safety = feedback(1, AdvanceGoal, 5_000, true);
        safety.goal_kind = Some(Safety);
        ledger.apply(&safety).unwrap();

        // 精确情境缺失：回退到同动作 + 同目标 Safety。
        let hint = ledger.hint(AdvanceGoal, Some(Safety), 9_000, 9_000, 9_000, 9_000);
        assert_eq!(hint.fallback, LearningFallback::ActionGoal);
        assert!(hint.confidence_bp > 0);

        // 目标类型不同：回退到同动作全局。
        let hint = ledger.hint(AdvanceGoal, Some(Exploration), 0, 0, 0, 0);
        assert_eq!(hint.fallback, LearningFallback::Action);

        // 其他动作无条目。
        let hint = ledger.hint(Wait, None, 0, 0, 0, 0);
        assert_eq!(hint.fallback, LearningFallback::None);
        assert_eq!(hint.action_value_bp[Wait as usize], NEUTRAL_VALUE_BP);
    }

    #[test]
    fn fallback_picks_deterministic_candidate_strongest_not_lowest_key() {
        // 案例一：同动作同目标下，attempts 最大者胜出，而非 key 最小的低威胁桶。
        let mut ledger = LearningLedger::new();
        ledger.apply(&custom_fb(1, 10, 0, -10_000)).unwrap();
        ledger.apply(&custom_fb(2, 20, 5_000, 10_000)).unwrap();
        ledger.apply(&custom_fb(3, 30, 5_000, 10_000)).unwrap();
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 9_000, 0, 0, 0);
        assert_eq!(hint.fallback, LearningFallback::ActionGoal);
        assert!(hint.action_value_bp[AdvanceGoal as usize] > NEUTRAL_VALUE_BP);

        // 案例二：attempts 相同，updated_at_ns 最新者胜出。
        let mut ledger = LearningLedger::new();
        ledger.apply(&custom_fb(1, 10, 0, -10_000)).unwrap();
        ledger.apply(&custom_fb(2, 20, 5_000, 10_000)).unwrap();
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 9_000, 0, 0, 0);
        assert!(hint.action_value_bp[AdvanceGoal as usize] > NEUTRAL_VALUE_BP);

        // 案例三：attempts 与时间都相同，key 最小者胜出。
        let mut ledger = LearningLedger::new();
        ledger.apply(&custom_fb(1, 10, 0, 10_000)).unwrap();
        ledger.apply(&custom_fb(2, 10, 5_000, -10_000)).unwrap();
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 9_000, 0, 0, 0);
        assert!(hint.action_value_bp[AdvanceGoal as usize] > NEUTRAL_VALUE_BP);
    }

    #[test]
    fn progress_is_positive_gap_of_slow_minus_fast_error() {
        let mut ledger = LearningLedger::new();
        ledger
            .apply(&feedback(1, AdvanceGoal, 8_000, true))
            .unwrap();
        let entry = ledger
            .entry(pack_key(
                AdvanceGoal,
                Some(Resource),
                1_000,
                2_000,
                3_000,
                4_000,
            ))
            .unwrap();
        let progress = entry.slow_error_bp.saturating_sub(entry.fast_error_bp);
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 1_000, 2_000, 3_000, 4_000);
        assert_eq!(hint.progress_bp, progress);
    }

    #[test]
    fn key_packs_action_goal_and_buckets_deterministically() {
        let same = pack_key(Observe, Some(Safety), 1_000, 2_000, 3_000, 4_000);
        let again = pack_key(Observe, Some(Safety), 2_499, 2_499, 4_999, 4_999);
        assert_eq!(same, again);
        let other_goal = pack_key(Observe, None, 1_000, 2_000, 3_000, 4_000);
        assert_ne!(same, other_goal);
        let other_action = pack_key(Wait, Some(Safety), 1_000, 2_000, 3_000, 4_000);
        assert_ne!(same, other_action);
    }

    #[test]
    fn m32_semantic_pairs_have_distinct_learning_buckets() {
        let levels = (1_000, 2_000, 8_000, 1_000);
        let pairs = [
            pack_key(
                Observe,
                Some(Exploration),
                levels.0,
                levels.1,
                levels.2,
                levels.3,
            ),
            pack_key(
                AdvanceGoal,
                Some(Resource),
                levels.0,
                levels.1,
                levels.2,
                levels.3,
            ),
            pack_key(
                AdvanceGoal,
                Some(Capability),
                levels.0,
                levels.1,
                levels.2,
                levels.3,
            ),
            pack_key(
                MitigateThreat,
                Some(Safety),
                levels.0,
                levels.1,
                levels.2,
                levels.3,
            ),
            pack_key(
                Maintain,
                Some(Maintenance),
                levels.0,
                levels.1,
                levels.2,
                levels.3,
            ),
        ];
        for (index, key) in pairs.iter().enumerate() {
            assert!(pairs[..index].iter().all(|previous| previous != key));
        }
        assert_ne!(
            pairs[0],
            pack_key(Observe, None, levels.0, levels.1, levels.2, levels.3)
        );
        assert_ne!(
            pairs[3],
            pack_key(MitigateThreat, None, levels.0, levels.1, levels.2, levels.3)
        );
    }

    #[test]
    fn full_capacity_evicts_deterministically_by_attempts_tiebreak() {
        let mut ledger = LearningLedger::with_capacity(2).unwrap();
        // 情境 A：Observe/Resource，两次尝试；情境 B：Wait/Exploration，一次尝试。
        ledger.apply(&feedback(1, Observe, 1_000, true)).unwrap();
        ledger.apply(&feedback(2, Observe, 1_000, true)).unwrap();
        let mut wait = feedback(3, Wait, 1_000, true);
        wait.goal_kind = Some(Exploration);
        ledger.apply(&wait).unwrap();
        assert_eq!(ledger.len(), 2);

        // 第三个新情境插入，容量满：淘汰尝试次数最少的 B。
        let mut sleep = feedback(4, Sleep, 1_000, true);
        sleep.goal_kind = Some(Capability);
        ledger.apply(&sleep).unwrap();
        assert_eq!(ledger.len(), 2);
        let key_a = pack_key(Observe, Some(Resource), 1_000, 2_000, 3_000, 4_000);
        let key_b = pack_key(Wait, Some(Exploration), 1_000, 2_000, 3_000, 4_000);
        let key_c = pack_key(Sleep, Some(Capability), 1_000, 2_000, 3_000, 4_000);
        assert!(ledger.entry(key_a).is_some());
        assert!(ledger.entry(key_c).is_some());
        assert!(ledger.entry(key_b).is_none());
    }

    #[test]
    fn snapshot_round_trip_preserves_state_and_ids() {
        let mut ledger = LearningLedger::new();
        ledger
            .apply(&feedback(1, AdvanceGoal, 6_000, true))
            .unwrap();
        ledger
            .apply(&feedback(2, MitigateThreat, -4_000, false))
            .unwrap();
        let snapshot = ledger.snapshot();
        assert_eq!(snapshot.updates_count, 2);

        let mut restored = LearningLedger::new();
        assert_eq!(restored.restore(snapshot.clone()).unwrap(), 2);
        assert_eq!(restored.last_outcome_id(), 2);
        assert_eq!(restored.next_outcome_id(), 3);
        assert_eq!(restored.updates_count(), 2);
        assert_eq!(restored.snapshot(), snapshot);

        // 恢复后继续应用，编号从 last+1 继续。
        let applied = restored.apply(&feedback(3, Wait, 0, true)).unwrap();
        assert!(!applied.duplicate);
        assert_eq!(restored.last_outcome_id(), 3);
        assert_eq!(restored.next_outcome_id(), 4);
        assert_eq!(restored.updates_count(), 3);
    }

    #[test]
    fn restore_rejects_mismatched_next_id_and_unsorted_entries() {
        let mut ledger = LearningLedger::new();
        ledger
            .apply(&feedback(1, AdvanceGoal, 6_000, true))
            .unwrap();
        ledger
            .apply(&feedback(2, MitigateThreat, -4_000, false))
            .unwrap();
        let mut snapshot = ledger.snapshot();
        assert_eq!(snapshot.entries.len(), 2);

        snapshot.next_outcome_id = 1; // 必须 == last+1 = 3
        let mut restored = LearningLedger::new();
        assert_eq!(
            restored.restore(snapshot.clone()),
            Err(LearningError::CorruptedSnapshot)
        );

        snapshot.next_outcome_id = 3;
        snapshot.entries.reverse(); // 两条目非升序
        let mut restored2 = LearningLedger::new();
        assert_eq!(
            restored2.restore(snapshot),
            Err(LearningError::CorruptedSnapshot)
        );

        let mut high_bit = ledger.snapshot();
        high_bit.entries[0].key |= 1 << 15;
        assert_eq!(
            LearningLedger::new().restore(high_bit),
            Err(LearningError::CorruptedSnapshot)
        );
    }

    #[test]
    fn invalid_bp_is_rejected_without_mutation() {
        let mut ledger = LearningLedger::new();
        let mut bad = feedback(1, AdvanceGoal, 0, true);
        bad.energy_bp = 10_001;
        assert_eq!(
            ledger.apply(&bad),
            Err(LearningError::InvalidBp {
                field: "energy_bp",
                value: 10_001
            })
        );
        assert_eq!(ledger.last_outcome_id(), 0);
        assert_eq!(ledger.next_outcome_id(), 1);
        assert_eq!(ledger.updates_count(), 0);
    }

    #[test]
    fn per_action_hint_resolves_independently_without_cross_action_mixing() {
        let mut ledger = LearningLedger::new();
        let mut observe = feedback(1, Observe, 8_000, true);
        observe.goal_kind = Some(Safety);
        observe.threat_bp = 500;
        observe.uncertainty_bp = 500;
        observe.energy_bp = 500;
        observe.maintenance_bp = 500;
        ledger.apply(&observe).unwrap();

        let hint = ledger.hint(AdvanceGoal, Some(Safety), 500, 500, 500, 500);
        assert_eq!(hint.fallback, LearningFallback::None);
        assert_eq!(
            hint.action_fallback[Observe as usize],
            LearningFallback::Exact
        );
        assert!(hint.action_value_bp[Observe as usize] > NEUTRAL_VALUE_BP);
        assert!(hint.action_confidence_bp[Observe as usize] > 0);
        // 其他动作不借用 Observe 的价值。
        assert_eq!(hint.action_fallback[Wait as usize], LearningFallback::None);
        assert_eq!(hint.action_value_bp[Wait as usize], NEUTRAL_VALUE_BP);

        // 目标不同：Observe 槽位 ActionGoal 未命中，回退到同动作全局。
        let hint = ledger.hint(Observe, Some(Resource), 500, 500, 500, 500);
        assert_eq!(hint.fallback, LearningFallback::Action);
        assert_eq!(
            hint.action_fallback[Observe as usize],
            LearningFallback::Action
        );
    }

    #[test]
    fn snapshot_with_zero_key_round_trips() {
        let mut ledger = LearningLedger::new();
        let mut feedback = feedback(1, Observe, 0, true);
        feedback.goal_kind = Some(Resource);
        feedback.threat_bp = 0;
        feedback.uncertainty_bp = 0;
        feedback.energy_bp = 0;
        feedback.maintenance_bp = 0;
        ledger.apply(&feedback).unwrap();
        let snapshot = ledger.snapshot();
        assert_eq!(snapshot.entries[0].key, 0);
        let mut restored = LearningLedger::new();
        assert_eq!(restored.restore(snapshot).unwrap(), 1);
    }

    #[test]
    fn max_outcome_is_rejected_before_mutation() {
        let mut ledger = LearningLedger::new();
        let mut feedback = feedback(1, AdvanceGoal, 1, true);
        feedback.outcome_id = u64::MAX;
        assert_eq!(
            ledger.apply(&feedback),
            Err(LearningError::InvalidOutcome(u64::MAX))
        );
        assert_eq!(ledger.last_outcome_id(), 0);
        assert_eq!(ledger.next_outcome_id(), 1);
        assert_eq!(ledger.updates_count(), 0);
        assert!(ledger.updates().is_empty());

        let preview = ledger.preview(&feedback);
        assert!(!preview.duplicate);
        assert!(preview.update.is_none());
    }

    #[test]
    fn zero_capacity_is_rejected() {
        assert_eq!(
            LearningLedger::with_capacity(0).unwrap_err(),
            LearningError::Capacity(0)
        );
    }

    #[test]
    fn hint_defaults_to_neutral_when_no_entry() {
        let ledger = LearningLedger::new();
        let hint = ledger.hint(AdvanceGoal, Some(Resource), 0, 0, 0, 0);
        assert_eq!(hint.progress_bp, 0);
        assert_eq!(hint.confidence_bp, 0);
        assert_eq!(hint.fallback, LearningFallback::None);
        assert_eq!(hint.action_value_bp, [NEUTRAL_VALUE_BP; 8]);
        assert_eq!(hint.action_confidence_bp, [0; 8]);
        assert_eq!(hint.action_fallback, [LearningFallback::None; 8]);
    }

    /// M45.5：账本侧与存储侧重放同口径——反馈时间回退（真实进程重启后逻辑时钟归零）
    /// 不得让条目的 `updated_at_ns` 低于 `created_at_ns`。
    #[test]
    fn regressed_feedback_time_keeps_entry_time_monotonic() {
        let mut ledger = LearningLedger::with_capacity(8).unwrap();
        let mut first = feedback(1, AdvanceGoal, 6_000, true);
        first.time_ns = 1_000_000_000;
        ledger.apply(&first).unwrap();
        let mut second = feedback(2, AdvanceGoal, 6_000, true);
        second.time_ns = 40;
        ledger.apply(&second).unwrap();

        let snapshot = ledger.snapshot();
        assert_eq!(snapshot.entries.len(), 1);
        let entry = &snapshot.entries[0];
        assert!(entry.created_at_ns <= entry.updated_at_ns);
        assert_eq!(entry.created_at_ns, 1_000_000_000);
        assert_eq!(entry.updated_at_ns, 1_000_000_000);
    }
}
