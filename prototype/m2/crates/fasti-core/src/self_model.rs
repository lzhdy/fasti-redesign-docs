use crate::decision::ActionKind;
use crate::goal::GoalLedgerSnapshot;
use crate::learning::{LearningEntryState, LearningSnapshot};
use crate::memory::MemoryRecord;

const MAX_CAPABILITY_REFS: usize = 8;
const MAX_EXPERIENCE_REFS: usize = 16;
const MAX_REVISIONS: usize = 32;
const NONE_GOAL_KIND_CODE: u16 = 7;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfRevisionReason {
    Restored = 0,
    DecisionAction = 1,
    ActionOutcome = 2,
    GoalTransition = 3,
    LearningOutcome = 4,
    ProgressWitness = 5,
}

impl SelfRevisionReason {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfActionRef {
    pub action_kind_code: u16,
    pub goal_id: u64,
    pub action_event_id: u32,
    pub outcome_id: u64,
    pub time_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfCapabilityRef {
    pub action_kind_code: u16,
    pub goal_kind_code: u16,
    pub context_key: u32,
    pub attempts: u32,
    pub expected_reward_bp: i32,
    pub updated_at_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfExperienceRef {
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
    pub kind_code: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfRevisionRecord {
    pub version: u64,
    pub reason_code: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfModelSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub last_reason_code: u16,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
    pub active_goal_ids: Vec<u64>,
    pub current_action: Option<SelfActionRef>,
    pub capability_refs: Vec<SelfCapabilityRef>,
    pub experience_refs: Vec<SelfExperienceRef>,
}

#[derive(Debug, Default)]
pub(crate) struct SelfModel {
    continuity_version: u64,
    revision_version: u64,
    last_reason_code: u16,
    last_evidence_id: u64,
    last_parent_event_id: u32,
    active_goal_ids: Vec<u64>,
    current_action: Option<SelfActionRef>,
    capability_refs: Vec<SelfCapabilityRef>,
    experience_refs: Vec<SelfExperienceRef>,
    revisions: Vec<SelfRevisionRecord>,
}

impl SelfModel {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> SelfModelSnapshot {
        SelfModelSnapshot {
            continuity_version: self.continuity_version,
            revision_version: self.revision_version,
            last_reason_code: self.last_reason_code,
            last_evidence_id: self.last_evidence_id,
            last_parent_event_id: self.last_parent_event_id,
            active_goal_ids: self.active_goal_ids.clone(),
            current_action: self.current_action,
            capability_refs: self.capability_refs.clone(),
            experience_refs: self.experience_refs.clone(),
        }
    }

    pub(crate) fn record_decision_action(
        &mut self,
        action_kind: ActionKind,
        goal_id: Option<u64>,
        action_event_id: u32,
        decision_event_id: u32,
        now_ns: u64,
    ) -> bool {
        let Some(version) = self.accept_live_revision(
            SelfRevisionReason::DecisionAction,
            action_event_id as u64,
            decision_event_id,
            now_ns,
        ) else {
            return false;
        };

        self.current_action = Some(SelfActionRef {
            action_kind_code: action_kind.code(),
            goal_id: goal_id.unwrap_or(0),
            action_event_id,
            outcome_id: 0,
            time_ns: now_ns,
        });
        self.record_version(version);
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_action_outcome(
        &mut self,
        outcome_id: u64,
        action_kind: ActionKind,
        goal_id: Option<u64>,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
        learning_entry: Option<&LearningEntryState>,
        experience: Option<&MemoryRecord>,
    ) -> bool {
        let evidence_id = if evidence_id != 0 {
            evidence_id
        } else {
            outcome_id
        };
        let Some(version) = self.accept_live_revision(
            SelfRevisionReason::ActionOutcome,
            evidence_id,
            parent_event_id,
            now_ns,
        ) else {
            return false;
        };

        match self.current_action.as_mut() {
            Some(action) => {
                action.outcome_id = outcome_id;
                action.action_kind_code = action_kind.code();
                action.goal_id = goal_id.unwrap_or(0);
                action.time_ns = now_ns;
            }
            None => {
                self.current_action = Some(SelfActionRef {
                    action_kind_code: action_kind.code(),
                    goal_id: goal_id.unwrap_or(0),
                    action_event_id: parent_event_id,
                    outcome_id,
                    time_ns: now_ns,
                });
            }
        }

        if let Some(entry) = learning_entry {
            self.sync_capability_ref(entry);
        }
        if let Some(record) = experience {
            self.add_experience_ref(record);
        }
        self.record_version(version);
        true
    }

    pub(crate) fn record_goal_transition(
        &mut self,
        goals: &GoalLedgerSnapshot,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
    ) -> bool {
        self.sync_goal_refs(goals);
        let Some(version) = self.accept_live_revision(
            SelfRevisionReason::GoalTransition,
            evidence_id,
            parent_event_id,
            now_ns,
        ) else {
            return false;
        };
        self.record_version(version);
        true
    }

    pub(crate) fn record_progress_witness(
        &mut self,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
        goals: &GoalLedgerSnapshot,
    ) -> bool {
        self.sync_goal_refs(goals);
        let Some(version) = self.accept_live_revision(
            SelfRevisionReason::ProgressWitness,
            evidence_id,
            parent_event_id,
            now_ns,
        ) else {
            return false;
        };
        self.record_version(version);
        true
    }

    pub(crate) fn rebuild(
        &mut self,
        goals: &GoalLedgerSnapshot,
        learning: &LearningSnapshot,
        memories: &[MemoryRecord],
    ) {
        let continuity = SelfModel::high_water(goals, learning, memories);
        self.continuity_version = continuity;
        self.revision_version = continuity;
        self.last_reason_code = SelfRevisionReason::Restored.code();
        self.last_evidence_id = continuity;
        self.last_parent_event_id = 0;
        self.current_action = None;
        self.revisions.clear();
        self.sync_goal_refs(goals);
        self.sync_capability_refs_from_snapshot(learning);
        self.sync_experience_refs(memories);
    }

    fn accept_live_revision(
        &mut self,
        reason: SelfRevisionReason,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
    ) -> Option<u64> {
        if evidence_id == 0 || parent_event_id == 0 {
            return None;
        }
        let version = self.revision_version.saturating_add(1);
        self.revisions.push(SelfRevisionRecord {
            version,
            reason_code: reason.code(),
            evidence_id,
            parent_event_id,
            time_ns: now_ns,
        });
        if self.revisions.len() > MAX_REVISIONS {
            self.revisions.remove(0);
        }
        Some(version)
    }

    fn record_version(&mut self, version: u64) {
        let Some(latest) = self.revisions.last() else {
            return;
        };
        self.revision_version = version;
        self.continuity_version = self.continuity_version.max(version).max(latest.evidence_id);
        self.last_reason_code = latest.reason_code;
        self.last_evidence_id = latest.evidence_id;
        self.last_parent_event_id = latest.parent_event_id;
    }

    fn sync_goal_refs(&mut self, goals: &GoalLedgerSnapshot) {
        let mut goal_ids: Vec<u64> = goals
            .goals
            .iter()
            .filter(|goal| {
                matches!(
                    goal.status,
                    crate::goal::GoalStatus::Active | crate::goal::GoalStatus::Suspended
                )
            })
            .map(|goal| goal.id)
            .collect();
        goal_ids.sort_unstable();
        goal_ids.dedup();
        self.active_goal_ids = goal_ids;
    }

    fn sync_capability_refs_from_snapshot(&mut self, learning: &LearningSnapshot) {
        let mut refs: Vec<SelfCapabilityRef> = learning
            .entries
            .iter()
            .map(SelfModel::capability_ref)
            .take(MAX_CAPABILITY_REFS)
            .collect();
        refs.sort_by_key(|reference| reference.context_key);
        self.capability_refs = refs;
    }

    fn sync_capability_ref(&mut self, entry: &LearningEntryState) {
        let reference = SelfModel::capability_ref(entry);
        if let Some(existing) = self
            .capability_refs
            .iter_mut()
            .find(|item| item.context_key == reference.context_key)
        {
            *existing = reference;
            return;
        }
        if self.capability_refs.len() < MAX_CAPABILITY_REFS {
            self.capability_refs.push(reference);
            self.capability_refs.sort_by_key(|item| item.context_key);
        }
    }

    fn capability_ref(entry: &LearningEntryState) -> SelfCapabilityRef {
        SelfCapabilityRef {
            action_kind_code: entry.action_kind.code(),
            goal_kind_code: entry
                .goal_kind
                .map_or(NONE_GOAL_KIND_CODE, |kind| kind.code()),
            context_key: entry.key,
            attempts: entry.attempts,
            expected_reward_bp: entry.expected_reward_bp,
            updated_at_ns: entry.updated_at_ns,
        }
    }

    fn add_experience_ref(&mut self, record: &MemoryRecord) {
        if !matches!(
            record.kind,
            crate::memory::MemoryKind::Episodic | crate::memory::MemoryKind::Procedural
        ) {
            return;
        }
        if self
            .experience_refs
            .iter()
            .any(|reference| reference.evidence_id == record.evidence_id)
        {
            return;
        }
        if self.experience_refs.len() >= MAX_EXPERIENCE_REFS {
            return;
        }
        self.experience_refs.push(SelfExperienceRef {
            evidence_id: record.evidence_id,
            parent_event_id: record.parent_event_id,
            time_ns: record.time_ns,
            kind_code: record.kind.code(),
        });
        self.experience_refs
            .sort_by_key(|reference| (reference.time_ns, reference.evidence_id));
    }

    fn sync_experience_refs(&mut self, memories: &[MemoryRecord]) {
        let mut refs: Vec<SelfExperienceRef> = memories
            .iter()
            .filter(|record| {
                matches!(
                    record.kind,
                    crate::memory::MemoryKind::Episodic | crate::memory::MemoryKind::Procedural
                )
            })
            .map(|record| SelfExperienceRef {
                evidence_id: record.evidence_id,
                parent_event_id: record.parent_event_id,
                time_ns: record.time_ns,
                kind_code: record.kind.code(),
            })
            .collect();
        refs.sort_by_key(|reference| (reference.time_ns, reference.evidence_id));
        let skip = refs.len().saturating_sub(MAX_EXPERIENCE_REFS);
        self.experience_refs = refs.into_iter().skip(skip).collect();
    }

    fn high_water(
        goals: &GoalLedgerSnapshot,
        learning: &LearningSnapshot,
        memories: &[MemoryRecord],
    ) -> u64 {
        let goal_transition = goals
            .transitions
            .iter()
            .map(|transition| transition.id)
            .max();
        let memory_water = memories
            .iter()
            .map(|record| u64::from(record.id).max(record.evidence_id))
            .max();
        goal_transition
            .unwrap_or(0)
            .max(learning.last_outcome_id)
            .max(memory_water.unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryKind;

    #[test]
    fn zero_evidence_or_parent_revision_is_rejected() {
        let mut model = SelfModel::new();

        assert!(!model.record_decision_action(ActionKind::Observe, Some(1), 0, 7, 10));
        assert!(!model.record_decision_action(ActionKind::Observe, Some(1), 8, 0, 10));

        let snapshot = model.snapshot();
        assert_eq!(snapshot.continuity_version, 0);
        assert_eq!(snapshot.revision_version, 0);
        assert!(snapshot.current_action.is_none());
        assert!(snapshot.active_goal_ids.is_empty());
        assert!(snapshot.capability_refs.is_empty());
        assert!(snapshot.experience_refs.is_empty());
    }

    #[test]
    fn rebuild_derives_refs_without_mutating_fact_sources() {
        let mut model = SelfModel::new();
        assert!(model.record_decision_action(ActionKind::AdvanceGoal, Some(1), 8, 7, 10));

        let goals = GoalLedgerSnapshot::default();
        let learning = LearningSnapshot::default();
        let memories = [MemoryRecord {
            id: 1,
            time_ns: 10,
            kind: MemoryKind::Episodic,
            content: 10,
            strength_bp: 5_000,
            evidence_id: 20,
            parent_event_id: 2,
            relation_key: 0,
        }];

        let goals_before = goals.clone();
        let learning_before = learning.clone();
        let memories_before = memories;

        model.rebuild(&goals, &learning, &memories);

        assert_eq!(goals, goals_before);
        assert_eq!(learning, learning_before);
        assert_eq!(memories, memories_before);

        let snapshot = model.snapshot();
        assert_eq!(snapshot.continuity_version, 20);
        assert_eq!(snapshot.revision_version, 20);
        assert!(snapshot.current_action.is_none());
        assert_eq!(snapshot.experience_refs.len(), 1);
        assert_eq!(snapshot.experience_refs[0].evidence_id, 20);
    }
}
