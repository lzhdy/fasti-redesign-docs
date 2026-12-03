use std::collections::VecDeque;

pub const DEFAULT_FOCUS_CAPACITY: usize = 4;
pub const DEFAULT_QUEUE_CAPACITY: usize = 32;
pub const DEFAULT_ADMIT_THRESHOLD_BP: u16 = 2_000;
pub const DEFAULT_PREEMPT_THRESHOLD_BP: u16 = 8_000;
pub const DEFAULT_HYSTERESIS_BP: u16 = 1_500;
pub const DEFAULT_COOLDOWN_NS: u64 = 50_000_000;
pub const DEFAULT_STARVATION_NS: u64 = 1_000_000_000;
pub const DEFAULT_TTL_NS: u64 = 5_000_000_000;
pub const DEFAULT_DECAY_BP_PER_SECOND: u16 = 1_000;
pub const DEFAULT_MAX_NO_PROGRESS_CYCLES: u32 = 3;
pub const DEFAULT_SLEEP_NS: u64 = 100_000_000;
pub const INTEROCEPTIVE_SLEEP_TRIGGER_BP: u16 = 8_000;
pub const FATIGUE_SALIENCE_DIVISOR: u16 = 4;
pub const MAX_FATIGUE_SALIENCE_PENALTY_BP: u16 = 2_500;
pub const ENDOCRINE_HPA_HOME_BP: u16 = 1_000;
pub const ENDOCRINE_HPT_HOME_BP: u16 = 5_000;
pub const ENDOCRINE_SOCIAL_HOME_BP: u16 = 5_000;
pub const MAX_HPA_THREAT_BIAS_BP: u16 = 1_500;
pub const MAX_HPT_AROUSAL_BIAS_BP: u16 = 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appraisal {
    pub threat_bp: u16,
    pub novelty_bp: u16,
    pub goal_relevance_bp: u16,
    pub uncertainty_bp: u16,
    pub reliability_bp: u16,
    pub interruption_cost_bp: u16,
}

impl Appraisal {
    pub const fn new(
        threat_bp: u16,
        novelty_bp: u16,
        goal_relevance_bp: u16,
        uncertainty_bp: u16,
        reliability_bp: u16,
        interruption_cost_bp: u16,
    ) -> Self {
        Self {
            threat_bp,
            novelty_bp,
            goal_relevance_bp,
            uncertainty_bp,
            reliability_bp,
            interruption_cost_bp,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.threat_bp <= 10_000
            && self.novelty_bp <= 10_000
            && self.goal_relevance_bp <= 10_000
            && self.uncertainty_bp <= 10_000
            && self.reliability_bp <= 10_000
            && self.interruption_cost_bp <= 10_000
    }

    /// Attention salience keeps the component appraisal for audit, but uses a bounded
    /// reliability-weighted ranking score. This is not the M23 multi-ledger action value.
    pub fn salience_bp(&self) -> u16 {
        let threat = self.threat_bp.min(10_000) as u64;
        let novelty = self.novelty_bp.min(10_000) as u64;
        let goal = self.goal_relevance_bp.min(10_000) as u64;
        let uncertainty = self.uncertainty_bp.min(10_000) as u64;
        let reliability = self.reliability_bp.min(10_000) as u64;
        let cost = self.interruption_cost_bp.min(10_000) as u64;
        let raw = threat * 4_500 + novelty * 1_000 + goal * 3_000 + uncertainty * 1_500;
        let weighted = raw / 10_000;
        let reliable = weighted * reliability / 10_000;
        reliable.saturating_sub(cost).min(10_000) as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttentionSource {
    WorldEvent = 0,
    InternalDrive = 1,
    Goal = 2,
    Evidence = 3,
    Maintenance = 4,
}

impl AttentionSource {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::WorldEvent),
            1 => Some(Self::InternalDrive),
            2 => Some(Self::Goal),
            3 => Some(Self::Evidence),
            4 => Some(Self::Maintenance),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionCandidate {
    pub id: u64,
    pub source: AttentionSource,
    pub goal_id: Option<u64>,
    pub appraisal: Appraisal,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub reason_code: u16,
    pub evidence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttentionDecisionKind {
    Admit = 0,
    Preempt = 1,
    Queue = 2,
    Degrade = 3,
    Drop = 4,
    Shelve = 5,
}

impl AttentionDecisionKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Admit),
            1 => Some(Self::Preempt),
            2 => Some(Self::Queue),
            3 => Some(Self::Degrade),
            4 => Some(Self::Drop),
            5 => Some(Self::Shelve),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttentionReason {
    Admitted = 0,
    LowSalience = 1,
    FocusFull = 2,
    Threat = 3,
    Hysteresis = 4,
    Cooldown = 5,
    Starvation = 6,
    Duplicate = 7,
    Expired = 8,
    QueueFull = 9,
    Sleeping = 10,
    InvalidAppraisal = 11,
    InvalidTime = 12,
}

impl AttentionReason {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Admitted),
            1 => Some(Self::LowSalience),
            2 => Some(Self::FocusFull),
            3 => Some(Self::Threat),
            4 => Some(Self::Hysteresis),
            5 => Some(Self::Cooldown),
            6 => Some(Self::Starvation),
            7 => Some(Self::Duplicate),
            8 => Some(Self::Expired),
            9 => Some(Self::QueueFull),
            10 => Some(Self::Sleeping),
            11 => Some(Self::InvalidAppraisal),
            12 => Some(Self::InvalidTime),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionDecision {
    pub candidate_id: u64,
    pub kind: AttentionDecisionKind,
    pub reason: AttentionReason,
    pub salience_bp: u16,
    pub confidence_bp: u16,
    pub displaced_id: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgressWitness(u8);

impl ProgressWitness {
    pub const NEW_EVIDENCE: Self = Self(1 << 0);
    pub const STATE_CHANGE: Self = Self(1 << 1);
    pub const EFFECTIVE_DECISION: Self = Self(1 << 2);
    pub const NEW_COMMITMENT: Self = Self(1 << 3);
    pub const TERMINATED: Self = Self(1 << 4);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttentionDisposition {
    #[default]
    Continue = 0,
    Sleep = 1,
    Shelve = 2,
    Escalate = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttentionConfig {
    pub focus_capacity: usize,
    pub queue_capacity: usize,
    pub admit_threshold_bp: u16,
    pub preempt_threshold_bp: u16,
    pub hysteresis_bp: u16,
    pub cooldown_ns: u64,
    pub starvation_ns: u64,
    pub ttl_ns: u64,
    pub decay_bp_per_second: u16,
    pub max_no_progress_cycles: u32,
    pub sleep_ns: u64,
}

impl Default for AttentionConfig {
    fn default() -> Self {
        Self {
            focus_capacity: DEFAULT_FOCUS_CAPACITY,
            queue_capacity: DEFAULT_QUEUE_CAPACITY,
            admit_threshold_bp: DEFAULT_ADMIT_THRESHOLD_BP,
            preempt_threshold_bp: DEFAULT_PREEMPT_THRESHOLD_BP,
            hysteresis_bp: DEFAULT_HYSTERESIS_BP,
            cooldown_ns: DEFAULT_COOLDOWN_NS,
            starvation_ns: DEFAULT_STARVATION_NS,
            ttl_ns: DEFAULT_TTL_NS,
            decay_bp_per_second: DEFAULT_DECAY_BP_PER_SECOND,
            max_no_progress_cycles: DEFAULT_MAX_NO_PROGRESS_CYCLES,
            sleep_ns: DEFAULT_SLEEP_NS,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteroceptiveLoad {
    pub fatigue_bp: u16,
    pub sleep_pressure_bp: u16,
    pub integrity_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndocrineLoad {
    pub hpa_bp: u16,
    pub hpt_bp: u16,
    pub social_bp: u16,
}

impl Default for EndocrineLoad {
    fn default() -> Self {
        Self {
            hpa_bp: ENDOCRINE_HPA_HOME_BP,
            hpt_bp: ENDOCRINE_HPT_HOME_BP,
            social_bp: ENDOCRINE_SOCIAL_HOME_BP,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttentionStats {
    pub submitted: u64,
    pub admitted: u64,
    pub preempted: u64,
    pub queued: u64,
    pub degraded: u64,
    pub dropped: u64,
    pub expired: u64,
    pub starvation_promotions: u64,
    pub sleeps: u64,
    pub shelved: u64,
    pub no_progress_cycles: u32,
}

#[derive(Clone, Copy, Debug)]
struct FocusEntry {
    candidate: AttentionCandidate,
    raw_salience_bp: u16,
    admitted_at_ns: u64,
    last_touch_ns: u64,
}

#[derive(Clone, Debug)]
pub struct AttentionManager {
    config: AttentionConfig,
    focus: Vec<FocusEntry>,
    queue: VecDeque<AttentionCandidate>,
    last_preempt_at_ns: Option<u64>,
    sleep_until_ns: u64,
    no_progress_cycles: u32,
    interoception: InteroceptiveLoad,
    endocrine: EndocrineLoad,
    stats: AttentionStats,
}

impl Default for AttentionManager {
    fn default() -> Self {
        Self::new(AttentionConfig::default())
    }
}

impl AttentionManager {
    pub fn new(config: AttentionConfig) -> Self {
        Self {
            config,
            focus: Vec::with_capacity(config.focus_capacity),
            queue: VecDeque::with_capacity(config.queue_capacity),
            last_preempt_at_ns: None,
            sleep_until_ns: 0,
            no_progress_cycles: 0,
            interoception: InteroceptiveLoad::default(),
            endocrine: EndocrineLoad::default(),
            stats: AttentionStats::default(),
        }
    }

    pub fn config(&self) -> AttentionConfig {
        self.config
    }

    pub fn stats(&self) -> AttentionStats {
        self.stats
    }

    pub fn interoception(&self) -> InteroceptiveLoad {
        self.interoception
    }

    pub fn apply_interoceptive_load(&mut self, now_ns: u64, load: InteroceptiveLoad) -> bool {
        self.interoception = load;
        if load.sleep_pressure_bp >= INTEROCEPTIVE_SLEEP_TRIGGER_BP && !self.is_sleeping(now_ns) {
            self.sleep_until_ns = now_ns.saturating_add(self.config.sleep_ns);
            self.stats.sleeps += 1;
            true
        } else {
            false
        }
    }

    pub fn endocrine(&self) -> EndocrineLoad {
        self.endocrine
    }

    pub fn apply_endocrine_load(&mut self, load: EndocrineLoad) {
        self.endocrine = load;
    }

    fn regulated_salience(&self, candidate: &AttentionCandidate, raw_salience_bp: u16) -> u16 {
        let fatigue_penalty = (self.interoception.fatigue_bp / FATIGUE_SALIENCE_DIVISOR)
            .min(MAX_FATIGUE_SALIENCE_PENALTY_BP);
        let mut salience = raw_salience_bp.saturating_sub(fatigue_penalty) as i32;
        if candidate.appraisal.threat_bp > 0 {
            let hpa_excess = self.endocrine.hpa_bp.saturating_sub(ENDOCRINE_HPA_HOME_BP);
            salience += (u32::from(hpa_excess) * u32::from(MAX_HPA_THREAT_BIAS_BP) / 9_000) as i32;
        }
        let hpt_bias = ((i32::from(self.endocrine.hpt_bp) - i32::from(ENDOCRINE_HPT_HOME_BP)) / 5)
            .min(i32::from(MAX_HPT_AROUSAL_BIAS_BP))
            .max(-i32::from(MAX_HPT_AROUSAL_BIAS_BP));
        salience += hpt_bias;
        salience.clamp(0, 10_000) as u16
    }

    pub fn focus_len(&self) -> usize {
        self.focus.len()
    }

    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_sleeping(&self, now_ns: u64) -> bool {
        now_ns < self.sleep_until_ns
    }

    pub fn focus(&self) -> impl Iterator<Item = &AttentionCandidate> {
        self.focus.iter().map(|entry| &entry.candidate)
    }

    pub fn queue(&self) -> impl Iterator<Item = &AttentionCandidate> {
        self.queue.iter()
    }

    pub fn submit(&mut self, candidate: AttentionCandidate, now_ns: u64) -> AttentionDecision {
        self.stats.submitted += 1;
        if !candidate.appraisal.is_valid() {
            self.stats.dropped += 1;
            return self.decision(
                candidate,
                AttentionDecisionKind::Drop,
                AttentionReason::InvalidAppraisal,
                None,
            );
        }
        if candidate.created_at_ns > now_ns || candidate.expires_at_ns <= now_ns {
            self.stats.dropped += 1;
            return self.decision(
                candidate,
                AttentionDecisionKind::Drop,
                AttentionReason::InvalidTime,
                None,
            );
        }
        if self.is_sleeping(now_ns) {
            self.stats.shelved += 1;
            return self.decision(
                candidate,
                AttentionDecisionKind::Shelve,
                AttentionReason::Sleeping,
                None,
            );
        }
        if self
            .focus
            .iter()
            .any(|entry| entry.candidate.id == candidate.id)
            || self.queue.iter().any(|queued| queued.id == candidate.id)
        {
            self.stats.dropped += 1;
            return self.decision(
                candidate,
                AttentionDecisionKind::Drop,
                AttentionReason::Duplicate,
                None,
            );
        }

        let salience = self.regulated_salience(&candidate, candidate.appraisal.salience_bp());
        if self.config.focus_capacity == 0 {
            return self.enqueue(candidate, AttentionDecisionKind::Degrade);
        }
        if self.focus.len() < self.config.focus_capacity {
            if salience >= self.config.admit_threshold_bp {
                return self.admit(candidate, now_ns, AttentionReason::Admitted, None);
            }
            return self.enqueue(candidate, AttentionDecisionKind::Degrade);
        }

        let weakest = self.weakest_focus_index(now_ns);
        let weakest_salience = self.effective_salience(self.focus[weakest], now_ns);
        let cooldown_ok = self
            .last_preempt_at_ns
            .map(|last| now_ns.saturating_sub(last) >= self.config.cooldown_ns)
            .unwrap_or(true);
        let enough_hysteresis =
            salience >= weakest_salience.saturating_add(self.config.hysteresis_bp);
        let threat_preempt = candidate.appraisal.threat_bp >= self.config.preempt_threshold_bp
            && enough_hysteresis
            && cooldown_ok;
        if threat_preempt {
            let displaced = self.focus.remove(weakest).candidate;
            self.push_displaced(displaced);
            self.last_preempt_at_ns = Some(now_ns);
            self.stats.preempted += 1;
            let mut decision = self.admit(
                candidate,
                now_ns,
                AttentionReason::Threat,
                Some(displaced.id),
            );
            decision.kind = AttentionDecisionKind::Preempt;
            return decision;
        }

        let reason = if !enough_hysteresis {
            AttentionReason::Hysteresis
        } else if !cooldown_ok {
            AttentionReason::Cooldown
        } else {
            AttentionReason::FocusFull
        };
        self.enqueue(candidate, AttentionDecisionKind::Queue)
            .with_reason(reason)
    }

    pub fn maintain(&mut self, now_ns: u64) -> Vec<AttentionDecision> {
        let mut decisions = Vec::new();
        let mut index = 0;
        while index < self.focus.len() {
            if self.focus[index].candidate.expires_at_ns <= now_ns {
                let entry = self.focus.remove(index);
                self.stats.expired += 1;
                self.stats.dropped += 1;
                decisions.push(self.decision(
                    entry.candidate,
                    AttentionDecisionKind::Drop,
                    AttentionReason::Expired,
                    None,
                ));
            } else {
                index += 1;
            }
        }
        let mut index = 0;
        while index < self.queue.len() {
            if self.queue[index].expires_at_ns <= now_ns {
                let candidate = self.queue.remove(index).unwrap();
                self.stats.expired += 1;
                self.stats.dropped += 1;
                decisions.push(self.decision(
                    candidate,
                    AttentionDecisionKind::Drop,
                    AttentionReason::Expired,
                    None,
                ));
            } else {
                index += 1;
            }
        }

        if let Some(candidate) = self.queue.front().copied() {
            if now_ns.saturating_sub(candidate.created_at_ns) >= self.config.starvation_ns {
                self.queue.pop_front();
                if self.focus.len() < self.config.focus_capacity {
                    self.stats.starvation_promotions += 1;
                    decisions.push(self.admit(
                        candidate,
                        now_ns,
                        AttentionReason::Starvation,
                        None,
                    ));
                } else if self.config.focus_capacity > 0 {
                    let weakest = self.weakest_focus_index(now_ns);
                    let displaced = self.focus.remove(weakest).candidate;
                    self.push_displaced(displaced);
                    self.last_preempt_at_ns = Some(now_ns);
                    self.stats.preempted += 1;
                    self.stats.starvation_promotions += 1;
                    let mut decision = self.admit(
                        candidate,
                        now_ns,
                        AttentionReason::Starvation,
                        Some(displaced.id),
                    );
                    decision.kind = AttentionDecisionKind::Preempt;
                    decisions.push(decision);
                } else {
                    self.queue.push_front(candidate);
                }
            }
        }
        decisions
    }

    pub fn record_witness(
        &mut self,
        witness: ProgressWitness,
        now_ns: u64,
    ) -> AttentionDisposition {
        if witness.is_empty() {
            self.no_progress_cycles = self.no_progress_cycles.saturating_add(1);
        } else {
            self.no_progress_cycles = 0;
        }
        self.stats.no_progress_cycles = self.no_progress_cycles;
        if self.no_progress_cycles >= self.config.max_no_progress_cycles {
            self.no_progress_cycles = 0;
            self.stats.no_progress_cycles = 0;
            self.sleep_until_ns = now_ns.saturating_add(self.config.sleep_ns);
            self.stats.sleeps += 1;
            AttentionDisposition::Sleep
        } else {
            AttentionDisposition::Continue
        }
    }

    fn admit(
        &mut self,
        candidate: AttentionCandidate,
        now_ns: u64,
        reason: AttentionReason,
        displaced_id: Option<u64>,
    ) -> AttentionDecision {
        let raw_salience_bp = candidate.appraisal.salience_bp();
        self.focus.push(FocusEntry {
            candidate,
            raw_salience_bp,
            admitted_at_ns: now_ns,
            last_touch_ns: now_ns,
        });
        self.stats.admitted += 1;
        self.decision(
            candidate,
            AttentionDecisionKind::Admit,
            reason,
            displaced_id,
        )
    }

    fn enqueue(
        &mut self,
        candidate: AttentionCandidate,
        kind: AttentionDecisionKind,
    ) -> AttentionDecision {
        if self.queue.len() >= self.config.queue_capacity {
            self.stats.dropped += 1;
            return self.decision(
                candidate,
                AttentionDecisionKind::Drop,
                AttentionReason::QueueFull,
                None,
            );
        }
        self.queue.push_back(candidate);
        if kind == AttentionDecisionKind::Degrade {
            self.stats.degraded += 1;
        } else {
            self.stats.queued += 1;
        }
        self.decision(candidate, kind, AttentionReason::LowSalience, None)
    }

    fn push_displaced(&mut self, candidate: AttentionCandidate) {
        if self.queue.len() < self.config.queue_capacity {
            self.queue.push_front(candidate);
            self.stats.queued += 1;
        } else {
            self.stats.dropped += 1;
        }
    }

    fn weakest_focus_index(&self, now_ns: u64) -> usize {
        self.focus
            .iter()
            .enumerate()
            .min_by_key(|(_, entry)| {
                (
                    self.effective_salience(**entry, now_ns),
                    entry.admitted_at_ns,
                    entry.candidate.id,
                )
            })
            .map(|(index, _)| index)
            .expect("focus is non-empty")
    }

    fn effective_salience(&self, entry: FocusEntry, now_ns: u64) -> u16 {
        let elapsed_ns = now_ns.saturating_sub(entry.last_touch_ns);
        let elapsed_seconds = elapsed_ns / 1_000_000_000;
        let decay = (self.config.decay_bp_per_second as u32)
            .saturating_mul(elapsed_seconds.min(u32::MAX as u64) as u32);
        self.regulated_salience(
            &entry.candidate,
            entry
                .raw_salience_bp
                .saturating_sub(decay.min(u16::MAX as u32) as u16),
        )
    }

    fn decision(
        &self,
        candidate: AttentionCandidate,
        kind: AttentionDecisionKind,
        reason: AttentionReason,
        displaced_id: Option<u64>,
    ) -> AttentionDecision {
        let salience_bp = self.regulated_salience(&candidate, candidate.appraisal.salience_bp());
        AttentionDecision {
            candidate_id: candidate.id,
            kind,
            reason,
            salience_bp,
            confidence_bp: candidate.appraisal.reliability_bp,
            displaced_id,
        }
    }
}

impl AttentionDecision {
    fn with_reason(mut self, reason: AttentionReason) -> Self {
        self.reason = reason;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: u64, appraisal: Appraisal, created_at_ns: u64) -> AttentionCandidate {
        AttentionCandidate {
            id,
            source: AttentionSource::WorldEvent,
            goal_id: None,
            appraisal,
            created_at_ns,
            expires_at_ns: created_at_ns + DEFAULT_TTL_NS,
            reason_code: 0,
            evidence: id,
        }
    }

    fn goal_salience(id: u64, created_at_ns: u64) -> AttentionCandidate {
        candidate(
            id,
            Appraisal::new(0, 0, 10_000, 0, 10_000, 0),
            created_at_ns,
        )
    }

    fn threat_salience(id: u64, created_at_ns: u64) -> AttentionCandidate {
        candidate(
            id,
            Appraisal::new(10_000, 0, 0, 0, 10_000, 0),
            created_at_ns,
        )
    }

    #[test]
    fn appraisal_is_reliability_weighted_and_cost_bounded() {
        let reliable = Appraisal::new(10_000, 0, 0, 0, 10_000, 0);
        let noisy = Appraisal::new(10_000, 0, 0, 0, 2_500, 0);
        let costly = Appraisal::new(10_000, 0, 0, 0, 10_000, 2_000);
        assert_eq!(reliable.salience_bp(), 4_500);
        assert_eq!(noisy.salience_bp(), 1_125);
        assert_eq!(costly.salience_bp(), 2_500);
    }

    #[test]
    fn focus_and_queue_are_bounded() {
        let config = AttentionConfig {
            focus_capacity: 2,
            queue_capacity: 2,
            ..AttentionConfig::default()
        };
        let mut manager = AttentionManager::new(config);
        assert_eq!(
            manager.submit(goal_salience(1, 0), 0).kind,
            AttentionDecisionKind::Admit
        );
        assert_eq!(
            manager.submit(goal_salience(2, 0), 0).kind,
            AttentionDecisionKind::Admit
        );
        assert_eq!(
            manager.submit(goal_salience(3, 0), 0).kind,
            AttentionDecisionKind::Queue
        );
        assert_eq!(
            manager.submit(goal_salience(4, 0), 0).kind,
            AttentionDecisionKind::Queue
        );
        assert_eq!(
            manager.submit(goal_salience(5, 0), 0).kind,
            AttentionDecisionKind::Drop
        );
        assert_eq!(manager.focus_len(), 2);
        assert_eq!(manager.queue_len(), 2);
    }

    #[test]
    fn threat_preemption_requires_hysteresis() {
        let config = AttentionConfig {
            focus_capacity: 1,
            ..AttentionConfig::default()
        };
        let mut manager = AttentionManager::new(config);
        manager.submit(goal_salience(1, 0), 0);
        let borderline = candidate(2, Appraisal::new(9_000, 0, 0, 0, 10_000, 0), 0);
        assert_eq!(
            manager.submit(borderline, 0).kind,
            AttentionDecisionKind::Queue
        );
        let decision = manager.submit(threat_salience(3, 0), 0);
        assert_eq!(decision.kind, AttentionDecisionKind::Preempt);
        assert_eq!(decision.displaced_id, Some(1));
    }

    #[test]
    fn preemption_cooldown_blocks_immediate_second_switch() {
        let config = AttentionConfig {
            focus_capacity: 1,
            hysteresis_bp: 0,
            cooldown_ns: 100,
            ..AttentionConfig::default()
        };
        let mut manager = AttentionManager::new(config);
        manager.submit(goal_salience(1, 0), 0);
        assert_eq!(
            manager.submit(threat_salience(2, 0), 0).kind,
            AttentionDecisionKind::Preempt
        );
        let decision = manager.submit(threat_salience(3, 1), 1);
        assert_eq!(decision.kind, AttentionDecisionKind::Queue);
        assert_eq!(decision.reason, AttentionReason::Cooldown);
    }

    #[test]
    fn starvation_promotes_oldest_queued_candidate() {
        let config = AttentionConfig {
            focus_capacity: 1,
            starvation_ns: 100,
            ..AttentionConfig::default()
        };
        let mut manager = AttentionManager::new(config);
        manager.submit(goal_salience(1, 0), 0);
        manager.submit(goal_salience(2, 0), 0);
        let decisions = manager.maintain(100);
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].kind, AttentionDecisionKind::Preempt);
        assert_eq!(decisions[0].reason, AttentionReason::Starvation);
        assert_eq!(decisions[0].displaced_id, Some(1));
        assert_eq!(manager.stats().starvation_promotions, 1);
    }

    #[test]
    fn expired_and_duplicate_candidates_are_dropped() {
        let mut manager = AttentionManager::default();
        let mut expired = goal_salience(1, 0);
        expired.expires_at_ns = 1;
        assert_eq!(
            manager.submit(expired, 1).reason,
            AttentionReason::InvalidTime
        );
        manager.submit(goal_salience(2, 0), 0);
        assert_eq!(
            manager.submit(goal_salience(2, 0), 0).reason,
            AttentionReason::Duplicate
        );
        let decisions = manager.maintain(DEFAULT_TTL_NS + 1);
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].reason, AttentionReason::Expired);
    }

    #[test]
    fn fatigue_reduces_effective_attention_salience() {
        let mut fresh = AttentionManager::default();
        assert_eq!(
            fresh.submit(goal_salience(1, 0), 0).kind,
            AttentionDecisionKind::Admit
        );

        let mut fatigued = AttentionManager::default();
        fatigued.apply_interoceptive_load(
            0,
            InteroceptiveLoad {
                fatigue_bp: 10_000,
                sleep_pressure_bp: 0,
                integrity_bp: 10_000,
            },
        );
        let decision = fatigued.submit(goal_salience(2, 0), 0);
        assert_eq!(decision.kind, AttentionDecisionKind::Degrade);
        assert_eq!(decision.reason, AttentionReason::LowSalience);
        assert_eq!(decision.salience_bp, 500);
    }

    #[test]
    fn sleep_pressure_opens_a_bounded_attention_sleep_window() {
        let mut manager = AttentionManager::default();
        let forced = manager.apply_interoceptive_load(
            0,
            InteroceptiveLoad {
                fatigue_bp: 0,
                sleep_pressure_bp: INTEROCEPTIVE_SLEEP_TRIGGER_BP,
                integrity_bp: 10_000,
            },
        );
        assert!(forced);
        assert_eq!(manager.stats().sleeps, 1);
        assert_eq!(
            manager.submit(goal_salience(1, 0), 0).kind,
            AttentionDecisionKind::Shelve
        );
        assert_eq!(
            manager.submit(goal_salience(2, 0), 0).reason,
            AttentionReason::Sleeping
        );
    }

    #[test]
    fn endocrine_load_biases_threat_and_arousal_but_keeps_non_threat_goals_neutral() {
        let mut manager = AttentionManager::default();
        manager.apply_endocrine_load(EndocrineLoad {
            hpa_bp: 10_000,
            hpt_bp: 5_000,
            social_bp: 5_000,
        });
        assert_eq!(manager.submit(threat_salience(1, 0), 0).salience_bp, 6_000);
        assert_eq!(manager.submit(goal_salience(2, 0), 0).salience_bp, 3_000);

        let mut high_tone = AttentionManager::default();
        high_tone.apply_endocrine_load(EndocrineLoad {
            hpa_bp: 1_000,
            hpt_bp: 10_000,
            social_bp: 5_000,
        });
        assert_eq!(high_tone.submit(goal_salience(3, 0), 0).salience_bp, 4_000);

        let mut low_tone = AttentionManager::default();
        low_tone.apply_endocrine_load(EndocrineLoad {
            hpa_bp: 1_000,
            hpt_bp: 0,
            social_bp: 5_000,
        });
        assert_eq!(low_tone.submit(goal_salience(4, 0), 0).salience_bp, 2_000);
    }

    #[test]
    fn no_progress_sleeps_and_new_candidates_are_shelved() {
        let config = AttentionConfig {
            max_no_progress_cycles: 2,
            sleep_ns: 100,
            ..AttentionConfig::default()
        };
        let mut manager = AttentionManager::new(config);
        assert_eq!(
            manager.record_witness(ProgressWitness::empty(), 0),
            AttentionDisposition::Continue
        );
        assert_eq!(
            manager.record_witness(ProgressWitness::empty(), 1),
            AttentionDisposition::Sleep
        );
        assert_eq!(
            manager.submit(goal_salience(1, 2), 2).kind,
            AttentionDecisionKind::Shelve
        );
        manager.record_witness(ProgressWitness::NEW_EVIDENCE, 3);
        assert_eq!(
            manager.record_witness(ProgressWitness::empty(), 4),
            AttentionDisposition::Continue
        );
    }
}
