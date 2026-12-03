use crate::decision::ActionKind;
use crate::goal::{GoalDraft, GoalKind, GoalOrigin};

pub const MOTIVATION_REASON_DRIVE_PRESSURE: u16 = 1;
pub const MOTIVATION_REASON_WORLD_SIGNAL: u16 = 2;
pub const MOTIVATION_REASON_ACTION_OUTCOME: u16 = 3;
pub const MOTIVATION_REASON_MAINTENANCE_DEBT: u16 = 4;
pub const MOTIVATION_REASON_IDLE_EXPLORATION: u16 = 5;

pub const MOTIVATION_DRIVE_THRESHOLD_BP: u16 = 3_000;
pub const MOTIVATION_DEFAULT_TARGET_BP: u16 = 5_000;
pub const MOTIVATION_DEFAULT_REVIEW_NS: u64 = 5_000_000_000;
pub const MOTIVATION_DEFAULT_ABANDON_NS: u64 = 120_000_000_000;
pub const MOTIVATION_DEFAULT_COST_BUDGET_BP: u32 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivationTrigger {
    DrivePressure = 1,
    WorldSignal = 2,
    ActionOutcome = 3,
    MaintenanceDebt = 4,
    IdleExploration = 5,
}

impl MotivationTrigger {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn reason_code(self) -> u16 {
        match self {
            Self::DrivePressure => MOTIVATION_REASON_DRIVE_PRESSURE,
            Self::WorldSignal => MOTIVATION_REASON_WORLD_SIGNAL,
            Self::ActionOutcome => MOTIVATION_REASON_ACTION_OUTCOME,
            Self::MaintenanceDebt => MOTIVATION_REASON_MAINTENANCE_DEBT,
            Self::IdleExploration => MOTIVATION_REASON_IDLE_EXPLORATION,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotivationEvidenceSnapshot {
    pub trigger: MotivationTrigger,
    pub reason_code: u16,
    pub resource_bp: u16,
    pub threat_bp: u16,
    pub uncertainty_bp: u16,
    pub maintenance_bp: u16,
}

impl MotivationEvidenceSnapshot {
    pub fn new(
        trigger: MotivationTrigger,
        resource_bp: u16,
        threat_bp: u16,
        uncertainty_bp: u16,
        maintenance_bp: u16,
    ) -> Option<Self> {
        if [resource_bp, threat_bp, uncertainty_bp, maintenance_bp]
            .into_iter()
            .any(|value| value > 10_000)
        {
            return None;
        }
        Some(Self {
            reason_code: trigger.reason_code(),
            trigger,
            resource_bp,
            threat_bp,
            uncertainty_bp,
            maintenance_bp,
        })
    }

    pub fn encode_zone_evidence(&self) -> u64 {
        encode_motivation_zone_evidence(
            self.resource_bp,
            self.threat_bp,
            self.uncertainty_bp,
            self.maintenance_bp,
        )
    }

    pub fn decode_zone_evidence(
        trigger: MotivationTrigger,
        evidence: u64,
    ) -> Option<MotivationEvidenceSnapshot> {
        let zones = decode_motivation_zone_evidence(evidence)?;
        Self::new(trigger, zones.0, zones.1, zones.2, zones.3)
    }
}

pub fn encode_motivation_zone_evidence(
    resource_bp: u16,
    threat_bp: u16,
    uncertainty_bp: u16,
    maintenance_bp: u16,
) -> u64 {
    u64::from(threat_bp)
        | (u64::from(uncertainty_bp) << 16)
        | (u64::from(maintenance_bp) << 32)
        | (u64::from(resource_bp) << 48)
}

pub fn decode_motivation_zone_evidence(evidence: u64) -> Option<(u16, u16, u16, u16)> {
    let threat_bp = evidence as u16;
    let uncertainty_bp = (evidence >> 16) as u16;
    let maintenance_bp = (evidence >> 32) as u16;
    let resource_bp = (evidence >> 48) as u16;
    if [resource_bp, threat_bp, uncertainty_bp, maintenance_bp]
        .into_iter()
        .any(|value| value > 10_000)
    {
        return None;
    }
    Some((resource_bp, threat_bp, uncertainty_bp, maintenance_bp))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotivationGoalRequest {
    pub now_ns: u64,
    pub resource_bp: u16,
    pub threat_bp: u16,
    pub uncertainty_bp: u16,
    pub maintenance_bp: u16,
    pub idle_sequence: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotivationProposal {
    pub draft: GoalDraft,
    pub evidence: MotivationEvidenceSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotivationOutcomeRequest {
    pub now_ns: u64,
    pub goal_id: Option<u64>,
    pub action_kind: ActionKind,
    pub success: bool,
    pub goal_progress_delta_bp: u16,
    pub resource_bp: u16,
    pub outcome_evidence: u64,
    pub has_resource_goal: bool,
    pub parent_exists: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotivationGoalRevision {
    pub progress_delta_bp: u16,
    pub follow_up: Option<GoalDraft>,
}

pub struct MotivationPlanner;

impl MotivationPlanner {
    pub fn plan_goal(request: MotivationGoalRequest) -> Option<MotivationProposal> {
        if [
            request.resource_bp,
            request.threat_bp,
            request.uncertainty_bp,
            request.maintenance_bp,
        ]
        .into_iter()
        .any(|value| value > 10_000)
        {
            return None;
        }

        let (kind, origin, priority, trigger) =
            if request.threat_bp >= MOTIVATION_DRIVE_THRESHOLD_BP {
                (
                    GoalKind::Safety,
                    GoalOrigin::WorldEvent,
                    9_000,
                    MotivationTrigger::WorldSignal,
                )
            } else if request.maintenance_bp >= MOTIVATION_DRIVE_THRESHOLD_BP {
                (
                    GoalKind::Maintenance,
                    GoalOrigin::Maintenance,
                    8_000,
                    MotivationTrigger::MaintenanceDebt,
                )
            } else if request.uncertainty_bp >= MOTIVATION_DRIVE_THRESHOLD_BP {
                (
                    GoalKind::Exploration,
                    GoalOrigin::WorldEvent,
                    7_000,
                    MotivationTrigger::WorldSignal,
                )
            } else if request.resource_bp < MOTIVATION_DRIVE_THRESHOLD_BP {
                (
                    GoalKind::Resource,
                    GoalOrigin::InternalDrive,
                    8_500,
                    MotivationTrigger::DrivePressure,
                )
            } else {
                let kinds = [
                    GoalKind::Exploration,
                    GoalKind::Capability,
                    GoalKind::Resource,
                ];
                (
                    kinds[request.idle_sequence % kinds.len()],
                    GoalOrigin::IdleExploration,
                    6_000,
                    MotivationTrigger::IdleExploration,
                )
            };

        let evidence = MotivationEvidenceSnapshot::new(
            trigger,
            request.resource_bp,
            request.threat_bp,
            request.uncertainty_bp,
            request.maintenance_bp,
        )
        .expect("bounded zone values validated above");
        let draft = GoalDraft {
            kind,
            origin,
            priority_bp: priority,
            target_bp: MOTIVATION_DEFAULT_TARGET_BP,
            review_at_ns: request.now_ns.saturating_add(MOTIVATION_DEFAULT_REVIEW_NS),
            abandon_after_ns: request.now_ns.saturating_add(MOTIVATION_DEFAULT_ABANDON_NS),
            cost_budget_bp: MOTIVATION_DEFAULT_COST_BUDGET_BP,
            parent_goal_id: None,
            reason_code: trigger.reason_code(),
            evidence: evidence.encode_zone_evidence(),
        };
        Some(MotivationProposal { draft, evidence })
    }

    pub fn revise_goal_from_outcome(request: MotivationOutcomeRequest) -> MotivationGoalRevision {
        let progress_delta_bp = if request.success {
            request.goal_progress_delta_bp
        } else {
            0
        };
        let needs_resource_follow_up = !request.success
            && request.action_kind == ActionKind::AdvanceGoal
            && request.goal_id.is_some()
            && request.resource_bp < MOTIVATION_DRIVE_THRESHOLD_BP
            && !request.has_resource_goal
            && request.parent_exists;
        let follow_up = needs_resource_follow_up.then(|| GoalDraft {
            kind: GoalKind::Resource,
            origin: GoalOrigin::ActionOutcome,
            priority_bp: 8_500,
            target_bp: MOTIVATION_DEFAULT_TARGET_BP,
            review_at_ns: request.now_ns.saturating_add(MOTIVATION_DEFAULT_REVIEW_NS),
            abandon_after_ns: request.now_ns.saturating_add(MOTIVATION_DEFAULT_ABANDON_NS),
            cost_budget_bp: MOTIVATION_DEFAULT_COST_BUDGET_BP,
            parent_goal_id: request.goal_id,
            reason_code: MOTIVATION_REASON_ACTION_OUTCOME,
            evidence: request.outcome_evidence,
        });
        MotivationGoalRevision {
            progress_delta_bp,
            follow_up,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotivationState {
    pressure: f32,
}

impl Default for MotivationState {
    fn default() -> Self {
        Self { pressure: 0.0 }
    }
}

impl MotivationState {
    pub const fn pressure(&self) -> f32 {
        self.pressure
    }

    pub fn add_pressure(&mut self, amount: f32) -> Result<(), MotivationError> {
        if !amount.is_finite() || amount < 0.0 {
            return Err(MotivationError { amount });
        }
        self.pressure = (self.pressure + amount).min(1.0);
        Ok(())
    }

    pub fn release_pressure(&mut self, amount: f32) -> Result<f32, MotivationError> {
        if !amount.is_finite() || amount < 0.0 {
            return Err(MotivationError { amount });
        }
        let released = self.pressure.min(amount);
        self.pressure -= released;
        Ok(released)
    }

    pub fn propose_interrupt(&mut self, urgency: f32) -> Result<bool, MotivationError> {
        if !urgency.is_finite() || !(0.0..=1.0).contains(&urgency) {
            return Err(MotivationError { amount: urgency });
        }
        let effective = self.pressure.max(urgency);
        if effective < 0.5 {
            return Ok(false);
        }
        self.pressure = (self.pressure - 0.2).max(0.0);
        Ok(true)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotivationError {
    pub amount: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_is_bounded() {
        let mut state = MotivationState::default();
        state.add_pressure(0.8).unwrap();
        state.add_pressure(0.8).unwrap();
        assert_eq!(state.pressure(), 1.0);
    }

    #[test]
    fn pressure_release_is_bounded() {
        let mut state = MotivationState::default();
        state.add_pressure(0.3).unwrap();
        assert_eq!(state.release_pressure(0.5).unwrap(), 0.3);
        assert_eq!(state.pressure(), 0.0);
        assert!(state.release_pressure(-0.1).is_err());
    }

    #[test]
    fn low_urgency_does_not_interrupt() {
        let mut state = MotivationState::default();
        assert!(!state.propose_interrupt(0.2).unwrap());
    }

    #[test]
    fn internal_resource_deficit_has_explicit_evidence() {
        let proposal = MotivationPlanner::plan_goal(MotivationGoalRequest {
            now_ns: 10,
            resource_bp: 2_000,
            threat_bp: 0,
            uncertainty_bp: 0,
            maintenance_bp: 0,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(proposal.draft.kind, GoalKind::Resource);
        assert_eq!(proposal.draft.origin, GoalOrigin::InternalDrive);
        assert_ne!(proposal.draft.evidence, 0);
        assert_eq!(
            MotivationEvidenceSnapshot::decode_zone_evidence(
                MotivationTrigger::DrivePressure,
                proposal.draft.evidence
            )
            .unwrap()
            .resource_bp,
            2_000
        );
    }

    #[test]
    fn idle_fallback_is_not_labeled_internal_drive() {
        let proposal = MotivationPlanner::plan_goal(MotivationGoalRequest {
            now_ns: 10,
            resource_bp: 10_000,
            threat_bp: 0,
            uncertainty_bp: 0,
            maintenance_bp: 0,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(proposal.draft.origin, GoalOrigin::IdleExploration);
        assert_eq!(
            proposal.draft.reason_code,
            MOTIVATION_REASON_IDLE_EXPLORATION
        );
    }

    #[test]
    fn planner_classifies_world_maintenance_and_uncertainty_thresholds() {
        let threat = MotivationPlanner::plan_goal(MotivationGoalRequest {
            now_ns: 0,
            resource_bp: 10_000,
            threat_bp: 3_000,
            uncertainty_bp: 10_000,
            maintenance_bp: 10_000,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(threat.draft.kind, GoalKind::Safety);
        assert_eq!(threat.draft.origin, GoalOrigin::WorldEvent);

        let maintenance = MotivationPlanner::plan_goal(MotivationGoalRequest {
            now_ns: 0,
            resource_bp: 10_000,
            threat_bp: 0,
            uncertainty_bp: 10_000,
            maintenance_bp: 3_000,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(maintenance.draft.kind, GoalKind::Maintenance);
        assert_eq!(maintenance.draft.origin, GoalOrigin::Maintenance);

        let uncertainty = MotivationPlanner::plan_goal(MotivationGoalRequest {
            now_ns: 0,
            resource_bp: 10_000,
            threat_bp: 0,
            uncertainty_bp: 3_000,
            maintenance_bp: 0,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(uncertainty.draft.kind, GoalKind::Exploration);
        assert_eq!(uncertainty.draft.origin, GoalOrigin::WorldEvent);
    }

    #[test]
    fn zone_evidence_round_trips_at_bounds() {
        let evidence = encode_motivation_zone_evidence(10_000, 9_000, 8_000, 7_000);
        assert_eq!(
            decode_motivation_zone_evidence(evidence),
            Some((10_000, 9_000, 8_000, 7_000))
        );
        assert!(decode_motivation_zone_evidence(u64::from(u16::MAX) << 48).is_none());
    }

    #[test]
    fn successful_outcome_does_not_create_follow_up() {
        let revision = MotivationPlanner::revise_goal_from_outcome(MotivationOutcomeRequest {
            now_ns: 100,
            goal_id: Some(7),
            action_kind: ActionKind::AdvanceGoal,
            success: true,
            goal_progress_delta_bp: 2_500,
            resource_bp: 10_000,
            outcome_evidence: 99,
            has_resource_goal: false,
            parent_exists: true,
        });
        assert_eq!(revision.progress_delta_bp, 2_500);
        assert_eq!(revision.follow_up, None);
    }

    #[test]
    fn existing_resource_goal_blocks_duplicate_follow_up() {
        let revision = MotivationPlanner::revise_goal_from_outcome(MotivationOutcomeRequest {
            now_ns: 100,
            goal_id: Some(7),
            action_kind: ActionKind::AdvanceGoal,
            success: false,
            goal_progress_delta_bp: 0,
            resource_bp: 500,
            outcome_evidence: 99,
            has_resource_goal: true,
            parent_exists: true,
        });
        assert_eq!(revision.follow_up, None);
    }

    #[test]
    fn failed_advance_goal_creates_action_outcome_follow_up() {
        let revision = MotivationPlanner::revise_goal_from_outcome(MotivationOutcomeRequest {
            now_ns: 100,
            goal_id: Some(7),
            action_kind: ActionKind::AdvanceGoal,
            success: false,
            goal_progress_delta_bp: 0,
            resource_bp: 500,
            outcome_evidence: 99,
            has_resource_goal: false,
            parent_exists: true,
        });
        let follow_up = revision.follow_up.unwrap();
        assert_eq!(revision.progress_delta_bp, 0);
        assert_eq!(follow_up.origin, GoalOrigin::ActionOutcome);
        assert_eq!(follow_up.parent_goal_id, Some(7));
        assert_eq!(follow_up.evidence, 99);
    }
}
