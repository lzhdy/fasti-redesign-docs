use std::collections::{BTreeMap, VecDeque};

use crate::drive::DriveState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GoalKind {
    Resource = 0,
    Safety = 1,
    Exploration = 2,
    Maintenance = 3,
    Capability = 4,
}

impl GoalKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Resource),
            1 => Some(Self::Safety),
            2 => Some(Self::Exploration),
            3 => Some(Self::Maintenance),
            4 => Some(Self::Capability),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GoalOrigin {
    InternalDrive = 0,
    WorldEvent = 1,
    ActionOutcome = 2,
    Maintenance = 3,
    IdleExploration = 4,
}

impl GoalOrigin {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::InternalDrive),
            1 => Some(Self::WorldEvent),
            2 => Some(Self::ActionOutcome),
            3 => Some(Self::Maintenance),
            4 => Some(Self::IdleExploration),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GoalStatus {
    Proposed = 0,
    Active = 1,
    Suspended = 2,
    Completed = 3,
    Abandoned = 4,
}

impl GoalStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Proposed),
            1 => Some(Self::Active),
            2 => Some(Self::Suspended),
            3 => Some(Self::Completed),
            4 => Some(Self::Abandoned),
            _ => None,
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Abandoned)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GoalTransitionKind {
    Proposed = 0,
    Activated = 1,
    Suspended = 2,
    Resumed = 3,
    Progressed = 4,
    Completed = 5,
    Abandoned = 6,
    Reprioritized = 7,
}

impl GoalTransitionKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Proposed),
            1 => Some(Self::Activated),
            2 => Some(Self::Suspended),
            3 => Some(Self::Resumed),
            4 => Some(Self::Progressed),
            5 => Some(Self::Completed),
            6 => Some(Self::Abandoned),
            7 => Some(Self::Reprioritized),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub id: u64,
    pub kind: GoalKind,
    pub origin: GoalOrigin,
    pub priority_bp: u16,
    pub target_bp: u16,
    pub progress_bp: u16,
    pub status: GoalStatus,
    pub review_at_ns: u64,
    pub abandon_after_ns: u64,
    pub cost_budget_bp: u32,
    pub cost_spent_bp: u32,
    pub parent_goal_id: Option<u64>,
    pub version: u32,
    pub created_at_ns: u64,
    pub updated_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalTransition {
    pub id: u64,
    pub goal_id: u64,
    pub kind: GoalTransitionKind,
    pub from_status: GoalStatus,
    pub to_status: GoalStatus,
    pub reason_code: u16,
    pub evidence: u64,
    pub time_ns: u64,
    pub goal_version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalDraft {
    pub kind: GoalKind,
    pub origin: GoalOrigin,
    pub priority_bp: u16,
    pub target_bp: u16,
    pub review_at_ns: u64,
    pub abandon_after_ns: u64,
    pub cost_budget_bp: u32,
    pub parent_goal_id: Option<u64>,
    pub reason_code: u16,
    pub evidence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalLedgerSnapshot {
    pub drives: DriveState,
    pub goals: Vec<Goal>,
    pub transitions: Vec<GoalTransition>,
    pub next_goal_id: u64,
    pub next_transition_id: u64,
}

impl Default for GoalLedgerSnapshot {
    fn default() -> Self {
        Self {
            drives: DriveState::new(),
            goals: Vec::new(),
            transitions: Vec::new(),
            next_goal_id: 1,
            next_transition_id: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GoalLedger {
    capacity: usize,
    history_capacity: usize,
    drives: DriveState,
    goals: BTreeMap<u64, Goal>,
    transitions: VecDeque<GoalTransition>,
    transition_ids: BTreeMap<u64, ()>,
    next_goal_id: u64,
    next_transition_id: u64,
}

impl GoalLedger {
    pub fn new(capacity: usize, history_capacity: usize) -> Self {
        Self {
            capacity,
            history_capacity,
            drives: DriveState::new(),
            goals: BTreeMap::new(),
            transitions: VecDeque::with_capacity(history_capacity),
            transition_ids: BTreeMap::new(),
            next_goal_id: 1,
            next_transition_id: 1,
        }
    }

    pub fn drives(&self) -> DriveState {
        self.drives
    }

    pub fn drives_mut(&mut self) -> &mut DriveState {
        &mut self.drives
    }

    pub fn goals(&self) -> impl Iterator<Item = &Goal> {
        self.goals.values()
    }

    pub fn goal(&self, goal_id: u64) -> Option<&Goal> {
        self.goals.get(&goal_id)
    }

    pub fn transitions(&self) -> impl Iterator<Item = &GoalTransition> {
        self.transitions.iter()
    }

    pub fn len(&self) -> usize {
        self.goals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.goals.is_empty()
    }

    pub fn active_len(&self) -> usize {
        self.goals
            .values()
            .filter(|goal| matches!(goal.status, GoalStatus::Active | GoalStatus::Suspended))
            .count()
    }

    pub fn propose(&mut self, draft: GoalDraft, time_ns: u64) -> Result<GoalTransition, GoalError> {
        if draft.priority_bp > 10_000 {
            return Err(GoalError::InvalidPriority(draft.priority_bp));
        }
        if draft.target_bp == 0 || draft.target_bp > 10_000 {
            return Err(GoalError::InvalidTarget(draft.target_bp));
        }
        if draft.origin == GoalOrigin::InternalDrive && draft.evidence == 0 {
            return Err(GoalError::InvalidEvidence);
        }
        if let Some(parent_goal_id) = draft.parent_goal_id {
            if !self.goals.contains_key(&parent_goal_id) {
                return Err(GoalError::InvalidParent(parent_goal_id));
            }
        }
        if self.goals.len() >= self.capacity {
            return Err(GoalError::Capacity(self.capacity));
        }
        if self.next_goal_id == u64::MAX || self.next_transition_id == u64::MAX {
            return Err(GoalError::IdOverflow);
        }

        let goal_id = self.next_goal_id;
        self.next_goal_id += 1;
        let goal = Goal {
            id: goal_id,
            kind: draft.kind,
            origin: draft.origin,
            priority_bp: draft.priority_bp,
            target_bp: draft.target_bp,
            progress_bp: 0,
            status: GoalStatus::Proposed,
            review_at_ns: draft.review_at_ns,
            abandon_after_ns: draft.abandon_after_ns,
            cost_budget_bp: draft.cost_budget_bp,
            cost_spent_bp: 0,
            parent_goal_id: draft.parent_goal_id,
            version: 1,
            created_at_ns: time_ns,
            updated_at_ns: time_ns,
        };
        let transition = GoalTransition {
            id: self.next_transition_id,
            goal_id,
            kind: GoalTransitionKind::Proposed,
            from_status: GoalStatus::Proposed,
            to_status: GoalStatus::Proposed,
            reason_code: draft.reason_code,
            evidence: draft.evidence,
            time_ns,
            goal_version: goal.version,
        };
        self.next_transition_id += 1;
        self.goals.insert(goal_id, goal);
        self.push_transition(transition.clone());
        Ok(transition)
    }

    pub fn activate(
        &mut self,
        goal_id: u64,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Activated,
            time_ns,
            reason_code,
            evidence,
            None,
            None,
        )
    }

    pub fn suspend(
        &mut self,
        goal_id: u64,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Suspended,
            time_ns,
            reason_code,
            evidence,
            None,
            None,
        )
    }

    pub fn resume(
        &mut self,
        goal_id: u64,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Resumed,
            time_ns,
            reason_code,
            evidence,
            None,
            None,
        )
    }

    pub fn record_progress(
        &mut self,
        goal_id: u64,
        delta_bp: u16,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Progressed,
            time_ns,
            reason_code,
            evidence,
            Some(delta_bp),
            None,
        )
    }

    pub fn complete(
        &mut self,
        goal_id: u64,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Completed,
            time_ns,
            reason_code,
            evidence,
            None,
            None,
        )
    }

    pub fn abandon(
        &mut self,
        goal_id: u64,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        self.transition(
            goal_id,
            GoalTransitionKind::Abandoned,
            time_ns,
            reason_code,
            evidence,
            None,
            None,
        )
    }

    pub fn reprioritize(
        &mut self,
        goal_id: u64,
        priority_bp: u16,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, GoalError> {
        if priority_bp > 10_000 {
            return Err(GoalError::InvalidPriority(priority_bp));
        }
        self.transition(
            goal_id,
            GoalTransitionKind::Reprioritized,
            time_ns,
            reason_code,
            evidence,
            None,
            Some(priority_bp),
        )
    }

    fn transition(
        &mut self,
        goal_id: u64,
        kind: GoalTransitionKind,
        time_ns: u64,
        reason_code: u16,
        evidence: u64,
        progress_delta_bp: Option<u16>,
        priority_bp: Option<u16>,
    ) -> Result<GoalTransition, GoalError> {
        let goal = self
            .goals
            .get(&goal_id)
            .ok_or(GoalError::NotFound(goal_id))?;
        let from_status = goal.status;
        if !allowed_transition(from_status, kind) {
            return Err(GoalError::InvalidTransition {
                goal_id,
                from_status,
                kind,
            });
        }
        if time_ns < goal.updated_at_ns {
            return Err(GoalError::InvalidTime {
                goal_id,
                time_ns,
                updated_at_ns: goal.updated_at_ns,
            });
        }
        if self.next_transition_id == u64::MAX {
            return Err(GoalError::IdOverflow);
        }

        let goal = self.goals.get_mut(&goal_id).expect("goal exists");
        let to_status = match kind {
            GoalTransitionKind::Activated => GoalStatus::Active,
            GoalTransitionKind::Suspended => GoalStatus::Suspended,
            GoalTransitionKind::Resumed => GoalStatus::Active,
            GoalTransitionKind::Completed => GoalStatus::Completed,
            GoalTransitionKind::Abandoned => GoalStatus::Abandoned,
            GoalTransitionKind::Progressed | GoalTransitionKind::Reprioritized => goal.status,
            GoalTransitionKind::Proposed => GoalStatus::Proposed,
        };
        if let Some(delta_bp) = progress_delta_bp {
            goal.progress_bp = goal
                .progress_bp
                .saturating_add(delta_bp)
                .min(goal.target_bp);
        }
        if let Some(priority_bp) = priority_bp {
            goal.priority_bp = priority_bp;
        }
        goal.status = to_status;
        goal.version = goal.version.checked_add(1).ok_or(GoalError::IdOverflow)?;
        goal.updated_at_ns = time_ns;
        let transition = GoalTransition {
            id: self.next_transition_id,
            goal_id,
            kind,
            from_status,
            to_status,
            reason_code,
            evidence,
            time_ns,
            goal_version: goal.version,
        };
        self.next_transition_id += 1;
        self.push_transition(transition.clone());
        Ok(transition)
    }

    fn push_transition(&mut self, transition: GoalTransition) {
        if self.history_capacity == 0 {
            return;
        }
        if self.transitions.len() == self.history_capacity {
            if let Some(evicted) = self.transitions.pop_front() {
                self.transition_ids.remove(&evicted.id);
            }
        }
        self.transition_ids.insert(transition.id, ());
        self.transitions.push_back(transition);
    }

    pub fn contains_transition(&self, transition_id: u64) -> bool {
        self.transition_ids.contains_key(&transition_id)
    }

    pub fn snapshot(&self) -> GoalLedgerSnapshot {
        GoalLedgerSnapshot {
            drives: self.drives,
            goals: self.goals.values().cloned().collect(),
            transitions: self.transitions.iter().cloned().collect(),
            next_goal_id: self.next_goal_id,
            next_transition_id: self.next_transition_id,
        }
    }

    pub fn restore(&mut self, snapshot: GoalLedgerSnapshot) -> Result<usize, GoalError> {
        if snapshot.next_goal_id == 0 || snapshot.next_transition_id == 0 {
            return Err(GoalError::CorruptedSnapshot);
        }
        let mut goals = BTreeMap::new();
        let mut max_goal_id = 0;
        for goal in snapshot.goals {
            if goal.id == 0 || goals.insert(goal.id, goal.clone()).is_some() {
                return Err(GoalError::CorruptedSnapshot);
            }
            if goal.priority_bp > 10_000
                || goal.target_bp == 0
                || goal.target_bp > 10_000
                || goal.progress_bp > goal.target_bp
                || goal.version == 0
            {
                return Err(GoalError::CorruptedSnapshot);
            }
            max_goal_id = max_goal_id.max(goal.id);
        }
        if snapshot.next_goal_id <= max_goal_id {
            return Err(GoalError::CorruptedSnapshot);
        }
        let mut transitions = VecDeque::new();
        let mut transition_ids = BTreeMap::new();
        let mut max_transition_id = 0;
        for transition in snapshot.transitions {
            if transition.id == 0
                || transition_ids.insert(transition.id, ()).is_some()
                || !goals.contains_key(&transition.goal_id)
                || transition.goal_version == 0
            {
                return Err(GoalError::CorruptedSnapshot);
            }
            max_transition_id = max_transition_id.max(transition.id);
            transitions.push_back(transition);
        }
        if snapshot.next_transition_id <= max_transition_id {
            return Err(GoalError::CorruptedSnapshot);
        }
        if goals.len() > self.capacity || transitions.len() > self.history_capacity {
            return Err(GoalError::CorruptedSnapshot);
        }

        self.drives = snapshot.drives;
        self.goals = goals;
        self.transitions = transitions;
        self.transition_ids = transition_ids;
        self.next_goal_id = snapshot.next_goal_id;
        self.next_transition_id = snapshot.next_transition_id;
        Ok(self.goals.len())
    }
}

fn allowed_transition(from: GoalStatus, kind: GoalTransitionKind) -> bool {
    matches!(
        (from, kind),
        (GoalStatus::Proposed, GoalTransitionKind::Activated)
            | (GoalStatus::Proposed, GoalTransitionKind::Abandoned)
            | (GoalStatus::Proposed, GoalTransitionKind::Reprioritized)
            | (GoalStatus::Active, GoalTransitionKind::Suspended)
            | (GoalStatus::Active, GoalTransitionKind::Progressed)
            | (GoalStatus::Active, GoalTransitionKind::Completed)
            | (GoalStatus::Active, GoalTransitionKind::Abandoned)
            | (GoalStatus::Active, GoalTransitionKind::Reprioritized)
            | (GoalStatus::Suspended, GoalTransitionKind::Resumed)
            | (GoalStatus::Suspended, GoalTransitionKind::Abandoned)
            | (GoalStatus::Suspended, GoalTransitionKind::Reprioritized)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalError {
    Capacity(usize),
    NotFound(u64),
    InvalidTransition {
        goal_id: u64,
        from_status: GoalStatus,
        kind: GoalTransitionKind,
    },
    InvalidPriority(u16),
    InvalidTarget(u16),
    InvalidEvidence,
    InvalidTime {
        goal_id: u64,
        time_ns: u64,
        updated_at_ns: u64,
    },
    InvalidParent(u64),
    IdOverflow,
    CorruptedSnapshot,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> GoalDraft {
        GoalDraft {
            kind: GoalKind::Resource,
            origin: GoalOrigin::InternalDrive,
            priority_bp: 7_000,
            target_bp: 10_000,
            review_at_ns: 100,
            abandon_after_ns: 1_000,
            cost_budget_bp: 100,
            parent_goal_id: None,
            reason_code: 1,
            evidence: 42,
        }
    }

    #[test]
    fn goal_lifecycle_records_versions_and_reasons() {
        let mut ledger = GoalLedger::new(4, 16);
        let proposed = ledger.propose(draft(), 10).unwrap();
        assert_eq!(proposed.goal_id, 1);
        assert_eq!(ledger.goal(1).unwrap().version, 1);
        ledger.activate(1, 11, 2, 43).unwrap();
        ledger.record_progress(1, 4_000, 12, 3, 44).unwrap();
        let completed = ledger.complete(1, 13, 4, 45).unwrap();
        assert_eq!(completed.to_status, GoalStatus::Completed);
        let goal = ledger.goal(1).unwrap();
        assert_eq!(goal.version, 4);
        assert_eq!(goal.progress_bp, 4_000);
        assert_eq!(ledger.transitions().count(), 4);
    }

    #[test]
    fn internal_drive_requires_nonzero_evidence() {
        let mut ledger = GoalLedger::new(4, 16);
        let mut invalid = draft();
        invalid.evidence = 0;
        assert_eq!(ledger.propose(invalid, 10), Err(GoalError::InvalidEvidence));
        assert_eq!(ledger.goals().count(), 0);
    }

    #[test]
    fn invalid_transition_is_rejected_without_mutation() {
        let mut ledger = GoalLedger::new(4, 16);
        ledger.propose(draft(), 10).unwrap();
        assert_eq!(
            ledger.complete(1, 11, 2, 0),
            Err(GoalError::InvalidTransition {
                goal_id: 1,
                from_status: GoalStatus::Proposed,
                kind: GoalTransitionKind::Completed,
            })
        );
        assert_eq!(ledger.goal(1).unwrap().version, 1);
    }

    #[test]
    fn ledger_capacity_and_history_are_bounded() {
        let mut ledger = GoalLedger::new(1, 2);
        ledger.propose(draft(), 1).unwrap();
        assert_eq!(ledger.propose(draft(), 2), Err(GoalError::Capacity(1)));
        ledger.activate(1, 3, 1, 0).unwrap();
        ledger.record_progress(1, 1, 4, 1, 0).unwrap();
        assert_eq!(ledger.transitions().count(), 2);
        assert!(!ledger.contains_transition(1));
    }

    #[test]
    fn snapshot_round_trip_preserves_ids_and_drives() {
        let mut ledger = GoalLedger::new(4, 16);
        ledger
            .drives_mut()
            .add(crate::drive::DriveKind::Threat, 600);
        ledger.propose(draft(), 1).unwrap();
        ledger.activate(1, 2, 1, 0).unwrap();
        let snapshot = ledger.snapshot();
        let mut restored = GoalLedger::new(4, 16);
        assert_eq!(restored.restore(snapshot).unwrap(), 1);
        assert_eq!(restored.goal(1), ledger.goal(1));
        assert_eq!(restored.drives(), ledger.drives());
        assert_eq!(restored.propose(draft(), 3).unwrap().goal_id, 2);
    }
}
