//! M24 deterministic action sandbox.
//!
//! The sandbox models four bounded homeostatic zones and applies a small,
//! deterministic set of action effects. It deliberately performs no I/O and
//! uses no randomness so that identical inputs produce identical outcomes.

use crate::decision::ActionKind;
use crate::goal::GoalKind;

pub const SANDBOX_ZONE_COUNT: usize = 4;

const MAX_ZONE_LEVEL_BP: u16 = 10_000;
const GOAL_RESOLUTION_BONUS_BP: u16 = 2_000;
pub const SANDBOX_SLEEP_RESOURCE_RECOVERY_BP: u16 = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxZoneKind {
    Resource = 0,
    Threat = 1,
    Uncertainty = 2,
    Maintenance = 3,
}

impl SandboxZoneKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Resource),
            1 => Some(Self::Threat),
            2 => Some(Self::Uncertainty),
            3 => Some(Self::Maintenance),
            _ => None,
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SandboxZone {
    pub kind: SandboxZoneKind,
    pub level_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxEventKind {
    Resource = 0,
    Threat = 1,
    Uncertainty = 2,
    Maintenance = 3,
}

impl SandboxEventKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Resource),
            1 => Some(Self::Threat),
            2 => Some(Self::Uncertainty),
            3 => Some(Self::Maintenance),
            _ => None,
        }
    }

    const fn zone(self) -> SandboxZoneKind {
        match self {
            Self::Resource => SandboxZoneKind::Resource,
            Self::Threat => SandboxZoneKind::Threat,
            Self::Uncertainty => SandboxZoneKind::Uncertainty,
            Self::Maintenance => SandboxZoneKind::Maintenance,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeterministicSandbox {
    zones: [SandboxZone; SANDBOX_ZONE_COUNT],
    next_outcome_id: u64,
    last_action_id: Option<u32>,
}

impl DeterministicSandbox {
    pub fn new() -> Self {
        Self::with_levels(10_000, 0, 0, 0)
    }

    pub fn with_levels(
        resource_bp: u16,
        threat_bp: u16,
        uncertainty_bp: u16,
        maintenance_bp: u16,
    ) -> Self {
        Self {
            zones: [
                SandboxZone {
                    kind: SandboxZoneKind::Resource,
                    level_bp: clamp_zone(resource_bp),
                },
                SandboxZone {
                    kind: SandboxZoneKind::Threat,
                    level_bp: clamp_zone(threat_bp),
                },
                SandboxZone {
                    kind: SandboxZoneKind::Uncertainty,
                    level_bp: clamp_zone(uncertainty_bp),
                },
                SandboxZone {
                    kind: SandboxZoneKind::Maintenance,
                    level_bp: clamp_zone(maintenance_bp),
                },
            ],
            next_outcome_id: 1,
            last_action_id: None,
        }
    }

    pub const fn zones(&self) -> &[SandboxZone; SANDBOX_ZONE_COUNT] {
        &self.zones
    }

    pub fn zone(&self, kind: SandboxZoneKind) -> SandboxZone {
        self.zones[kind.index()]
    }

    pub const fn next_outcome_id(&self) -> u64 {
        self.next_outcome_id
    }

    pub const fn last_action_id(&self) -> Option<u32> {
        self.last_action_id
    }

    /// Adds `amount_bp` to the selected zone with saturation at 10000 and
    /// returns a deterministic token describing the applied event.
    pub fn inject_event(&mut self, kind: SandboxEventKind, amount_bp: u16, now_ns: u64) -> u64 {
        let zone_kind = kind.zone();
        let before_bp = self.zone(zone_kind).level_bp;
        let after_bp = before_bp.saturating_add(amount_bp).min(MAX_ZONE_LEVEL_BP);
        self.zones[zone_kind.index()].level_bp = after_bp;
        evidence_token(
            now_ns,
            kind.code() as u64,
            u64::from(amount_bp),
            u64::from(before_bp),
            u64::from(after_bp),
        )
    }

    /// Bounded internal Resource recovery during a Sleep control window.
    ///
    /// This deliberately creates no SandboxOutcome, advances no action id and
    /// emits no learning sample.
    pub fn recover_resource_during_sleep(&mut self, now_ns: u64) -> u64 {
        self.inject_event(
            SandboxEventKind::Resource,
            SANDBOX_SLEEP_RESOURCE_RECOVERY_BP,
            now_ns,
        )
    }

    pub fn execute(
        &mut self,
        action_id: u32,
        kind: ActionKind,
        goal_id: Option<u64>,
        goal_kind: Option<GoalKind>,
        now_ns: u64,
    ) -> Result<SandboxOutcome, SandboxError> {
        if self.last_action_id.is_some_and(|last| action_id <= last) {
            return Err(SandboxError::DuplicateAction);
        }

        match kind {
            ActionKind::Observe
            | ActionKind::AdvanceGoal
            | ActionKind::MitigateThreat
            | ActionKind::Maintain => {}
            ActionKind::Wait
            | ActionKind::Sleep
            | ActionKind::RequestConfirmation
            | ActionKind::AbandonGoal => return Err(SandboxError::UnsupportedAction),
        }

        if !kind.supports_goal(goal_kind) {
            return Err(SandboxError::InvalidGoal);
        }

        let outcome_id = self.next_outcome_id;
        let mut goal_progress_delta_bp = 0;
        let (
            success,
            reward_bp,
            threat_delta_bp,
            uncertainty_delta_bp,
            maintenance_delta_bp,
            resource_delta_bp,
            energy_cost_bp,
        ) = match kind {
            ActionKind::Observe => {
                let actual_delta = apply_signed_delta(
                    &mut self.zones[SandboxZoneKind::Uncertainty.index()].level_bp,
                    -2_500,
                );
                if goal_kind == Some(GoalKind::Exploration) {
                    goal_progress_delta_bp = actual_delta.unsigned_abs();
                    if self.zone(SandboxZoneKind::Uncertainty).level_bp == 0 {
                        goal_progress_delta_bp =
                            goal_progress_delta_bp.saturating_add(GOAL_RESOLUTION_BONUS_BP);
                    }
                }
                (true, 600, 0, actual_delta, 0, 0, 300)
            }
            ActionKind::AdvanceGoal => {
                let resource_bp = &mut self.zones[SandboxZoneKind::Resource.index()].level_bp;
                if *resource_bp >= 1_000 {
                    *resource_bp -= 1_000;
                    goal_progress_delta_bp = 2_500;
                    (true, 800, 0, 0, 0, -1_000, 500)
                } else {
                    (false, -500, 0, 0, 0, 0, 500)
                }
            }
            ActionKind::MitigateThreat => {
                let actual_delta = apply_signed_delta(
                    &mut self.zones[SandboxZoneKind::Threat.index()].level_bp,
                    -3_000,
                );
                if goal_kind == Some(GoalKind::Safety) {
                    goal_progress_delta_bp = actual_delta.unsigned_abs();
                    if self.zone(SandboxZoneKind::Threat).level_bp == 0 {
                        goal_progress_delta_bp =
                            goal_progress_delta_bp.saturating_add(GOAL_RESOLUTION_BONUS_BP);
                    }
                }
                (true, 900, actual_delta, 0, 0, 0, 1_000)
            }
            ActionKind::Maintain => {
                let actual_delta = apply_signed_delta(
                    &mut self.zones[SandboxZoneKind::Maintenance.index()].level_bp,
                    -3_000,
                );
                if goal_kind == Some(GoalKind::Maintenance) {
                    goal_progress_delta_bp = actual_delta.unsigned_abs();
                    if self.zone(SandboxZoneKind::Maintenance).level_bp == 0 {
                        goal_progress_delta_bp =
                            goal_progress_delta_bp.saturating_add(GOAL_RESOLUTION_BONUS_BP);
                    }
                }
                (true, 700, 0, 0, actual_delta, 0, 800)
            }
            ActionKind::Wait
            | ActionKind::Sleep
            | ActionKind::RequestConfirmation
            | ActionKind::AbandonGoal => unreachable!("validated above"),
        };

        let resource_bp = self.zone(SandboxZoneKind::Resource).level_bp;
        let threat_bp = self.zone(SandboxZoneKind::Threat).level_bp;
        let uncertainty_bp = self.zone(SandboxZoneKind::Uncertainty).level_bp;
        let maintenance_bp = self.zone(SandboxZoneKind::Maintenance).level_bp;
        let evidence = evidence_token(
            now_ns,
            (u64::from(kind.code()) << 32) | u64::from(action_id),
            goal_id.unwrap_or(0),
            zone_fingerprint(resource_bp, threat_bp, uncertainty_bp, maintenance_bp),
            i64::from(reward_bp) as u64,
        );

        self.next_outcome_id = self.next_outcome_id.saturating_add(1);
        self.last_action_id = Some(action_id);

        Ok(SandboxOutcome {
            outcome_id,
            action_id,
            action_kind: kind,
            goal_id,
            time_ns: now_ns,
            success,
            reward_bp,
            goal_progress_delta_bp,
            threat_delta_bp,
            uncertainty_delta_bp,
            maintenance_delta_bp,
            resource_delta_bp,
            evidence,
            energy_cost_bp,
        })
    }
}

impl Default for DeterministicSandbox {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SandboxOutcome {
    pub outcome_id: u64,
    pub action_id: u32,
    pub action_kind: ActionKind,
    pub goal_id: Option<u64>,
    pub time_ns: u64,
    pub success: bool,
    pub reward_bp: i16,
    pub goal_progress_delta_bp: u16,
    pub threat_delta_bp: i16,
    pub uncertainty_delta_bp: i16,
    pub maintenance_delta_bp: i16,
    pub resource_delta_bp: i16,
    pub evidence: u64,
    pub energy_cost_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxError {
    DuplicateAction,
    UnsupportedAction,
    InvalidGoal,
}

const fn clamp_zone(level_bp: u16) -> u16 {
    if level_bp > MAX_ZONE_LEVEL_BP {
        MAX_ZONE_LEVEL_BP
    } else {
        level_bp
    }
}

fn apply_signed_delta(level_bp: &mut u16, delta_bp: i16) -> i16 {
    let before = *level_bp;
    *level_bp = if delta_bp >= 0 {
        before
            .saturating_add(delta_bp as u16)
            .min(MAX_ZONE_LEVEL_BP)
    } else {
        before.saturating_sub(delta_bp.unsigned_abs() as u16)
    };
    (i32::from(*level_bp) - i32::from(before)) as i16
}

fn zone_fingerprint(
    resource_bp: u16,
    threat_bp: u16,
    uncertainty_bp: u16,
    maintenance_bp: u16,
) -> u64 {
    (u64::from(resource_bp) << 48)
        | (u64::from(threat_bp) << 32)
        | (u64::from(uncertainty_bp) << 16)
        | u64::from(maintenance_bp)
}

fn evidence_token(now_ns: u64, action: u64, context: u64, state: u64, result: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for value in [now_ns, action, context, state, result] {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_start_with_expected_defaults_and_are_bounded() {
        let sandbox = DeterministicSandbox::new();
        assert_eq!(
            sandbox.zones(),
            &[
                SandboxZone {
                    kind: SandboxZoneKind::Resource,
                    level_bp: 10_000,
                },
                SandboxZone {
                    kind: SandboxZoneKind::Threat,
                    level_bp: 0,
                },
                SandboxZone {
                    kind: SandboxZoneKind::Uncertainty,
                    level_bp: 0,
                },
                SandboxZone {
                    kind: SandboxZoneKind::Maintenance,
                    level_bp: 0,
                },
            ]
        );

        let bounded = DeterministicSandbox::with_levels(u16::MAX, 10_001, 4_000, 7_500);
        assert_eq!(bounded.zone(SandboxZoneKind::Resource).level_bp, 10_000);
        assert_eq!(bounded.zone(SandboxZoneKind::Threat).level_bp, 10_000);
        assert_eq!(bounded.zone(SandboxZoneKind::Uncertainty).level_bp, 4_000);
        assert_eq!(bounded.zone(SandboxZoneKind::Maintenance).level_bp, 7_500);
    }

    #[test]
    fn event_injection_is_deterministic_and_saturates() {
        let mut first = DeterministicSandbox::new();
        let mut second = DeterministicSandbox::new();

        let first_evidence = first.inject_event(SandboxEventKind::Threat, 8_000, 42);
        let second_evidence = second.inject_event(SandboxEventKind::Threat, 8_000, 42);
        assert_eq!(first_evidence, second_evidence);
        assert_ne!(first_evidence, 0);
        assert_eq!(first.zone(SandboxZoneKind::Threat).level_bp, 8_000);

        first.inject_event(SandboxEventKind::Threat, 8_000, 43);
        assert_eq!(first.zone(SandboxZoneKind::Threat).level_bp, 10_000);
        assert_eq!(first.next_outcome_id(), 1);
    }

    #[test]
    fn sleep_resource_recovery_is_bounded_and_creates_no_action_outcome() {
        let mut sandbox = DeterministicSandbox::with_levels(9_000, 0, 0, 0);
        let before_outcome_id = sandbox.next_outcome_id();
        let before_last_action = sandbox.last_action_id();

        let evidence = sandbox.recover_resource_during_sleep(123);
        assert_ne!(evidence, 0);
        assert_eq!(
            sandbox.zone(SandboxZoneKind::Resource).level_bp,
            10_000,
            "resource recovery must saturate at the zone upper bound"
        );
        assert_eq!(sandbox.next_outcome_id(), before_outcome_id);
        assert_eq!(sandbox.last_action_id(), before_last_action);

        let mut replay = DeterministicSandbox::with_levels(9_000, 0, 0, 0);
        assert_eq!(replay.recover_resource_during_sleep(123), evidence);
    }

    #[test]
    fn event_and_zone_codes_round_trip_and_events_target_the_matching_zone() {
        let events = [
            (SandboxEventKind::Resource, SandboxZoneKind::Resource),
            (SandboxEventKind::Threat, SandboxZoneKind::Threat),
            (SandboxEventKind::Uncertainty, SandboxZoneKind::Uncertainty),
            (SandboxEventKind::Maintenance, SandboxZoneKind::Maintenance),
        ];
        let mut sandbox = DeterministicSandbox::new();
        for (event, zone) in events {
            assert_eq!(SandboxEventKind::from_code(event.code()), Some(event));
            assert_eq!(SandboxZoneKind::from_code(zone.code()), Some(zone));
            sandbox.inject_event(event, 100, 1);
            assert_eq!(
                sandbox.zone(zone).level_bp,
                if zone == SandboxZoneKind::Resource {
                    10_000
                } else {
                    100
                }
            );
        }
        assert_eq!(SandboxEventKind::from_code(4), None);
        assert_eq!(SandboxZoneKind::from_code(4), None);
    }

    #[test]
    fn observe_reduces_uncertainty_and_reports_actual_delta() {
        let mut sandbox = DeterministicSandbox::with_levels(10_000, 0, 1_000, 0);
        let outcome = sandbox
            .execute(7, ActionKind::Observe, None, None, 100)
            .expect("observe executes");

        assert!(outcome.success);
        assert_eq!(outcome.outcome_id, 1);
        assert_eq!(outcome.reward_bp, 600);
        assert_eq!(outcome.energy_cost_bp, 300);
        assert_eq!(outcome.uncertainty_delta_bp, -1_000);
        assert_eq!(sandbox.zone(SandboxZoneKind::Uncertainty).level_bp, 0);
        assert_eq!(sandbox.last_action_id(), Some(7));
        assert_eq!(sandbox.next_outcome_id(), 2);
    }

    #[test]
    fn advance_goal_consumes_resource_and_advances_progress() {
        let mut sandbox = DeterministicSandbox::new();
        let outcome = sandbox
            .execute(
                8,
                ActionKind::AdvanceGoal,
                Some(99),
                Some(GoalKind::Exploration),
                200,
            )
            .expect("advance executes");

        assert!(outcome.success);
        assert_eq!(outcome.goal_id, Some(99));
        assert_eq!(outcome.goal_progress_delta_bp, 2_500);
        assert_eq!(outcome.resource_delta_bp, -1_000);
        assert_eq!(outcome.reward_bp, 800);
        assert_eq!(outcome.energy_cost_bp, 500);
        assert_eq!(sandbox.zone(SandboxZoneKind::Resource).level_bp, 9_000);
    }

    #[test]
    fn mitigation_and_maintenance_apply_bounded_effects() {
        let mut sandbox = DeterministicSandbox::with_levels(10_000, 2_000, 0, 1_000);
        let mitigation = sandbox
            .execute(1, ActionKind::MitigateThreat, None, None, 300)
            .expect("mitigation executes");
        assert_eq!(mitigation.threat_delta_bp, -2_000);
        assert_eq!(mitigation.reward_bp, 900);
        assert_eq!(mitigation.energy_cost_bp, 1_000);

        let maintenance = sandbox
            .execute(2, ActionKind::Maintain, None, None, 400)
            .expect("maintenance executes");
        assert_eq!(maintenance.maintenance_delta_bp, -1_000);
        assert_eq!(maintenance.reward_bp, 700);
        assert_eq!(maintenance.energy_cost_bp, 800);
        assert_eq!(sandbox.zone(SandboxZoneKind::Threat).level_bp, 0);
        assert_eq!(sandbox.zone(SandboxZoneKind::Maintenance).level_bp, 0);
    }

    #[test]
    fn advance_goal_fails_without_consuming_resource() {
        let mut sandbox = DeterministicSandbox::with_levels(999, 0, 0, 0);
        let outcome = sandbox
            .execute(
                1,
                ActionKind::AdvanceGoal,
                Some(1),
                Some(GoalKind::Capability),
                500,
            )
            .expect("resource shortage produces an outcome");

        assert!(!outcome.success);
        assert_eq!(outcome.reward_bp, -500);
        assert_eq!(outcome.goal_progress_delta_bp, 0);
        assert_eq!(outcome.resource_delta_bp, 0);
        assert_eq!(sandbox.zone(SandboxZoneKind::Resource).level_bp, 999);
        assert_eq!(sandbox.last_action_id(), Some(1));
    }

    #[test]
    fn duplicate_and_regressing_actions_are_rejected() {
        let mut sandbox = DeterministicSandbox::new();
        sandbox
            .execute(10, ActionKind::Observe, None, None, 600)
            .expect("first action executes");

        assert_eq!(
            sandbox.execute(10, ActionKind::Observe, None, None, 601),
            Err(SandboxError::DuplicateAction)
        );
        assert_eq!(
            sandbox.execute(9, ActionKind::Observe, None, None, 602),
            Err(SandboxError::DuplicateAction)
        );
        assert_eq!(sandbox.next_outcome_id(), 2);
    }

    #[test]
    fn unsupported_actions_and_missing_goals_do_not_advance_state() {
        let mut sandbox = DeterministicSandbox::new();
        for kind in [
            ActionKind::Wait,
            ActionKind::Sleep,
            ActionKind::RequestConfirmation,
            ActionKind::AbandonGoal,
        ] {
            assert_eq!(
                sandbox.execute(1, kind, None, None, 700),
                Err(SandboxError::UnsupportedAction)
            );
        }
        assert_eq!(
            sandbox.execute(
                1,
                ActionKind::AdvanceGoal,
                None,
                Some(GoalKind::Safety),
                701
            ),
            Err(SandboxError::InvalidGoal)
        );
        assert_eq!(
            sandbox.execute(1, ActionKind::AdvanceGoal, Some(1), None, 702),
            Err(SandboxError::InvalidGoal)
        );
        assert_eq!(sandbox.next_outcome_id(), 1);
        assert_eq!(sandbox.last_action_id(), None);
    }

    #[test]
    fn mismatched_goal_kinds_are_rejected_without_state_changes() {
        let mut sandbox = DeterministicSandbox::with_levels(10_000, 3_000, 3_000, 3_000);
        let cases = [
            (1, ActionKind::Observe, Some(1), Some(GoalKind::Safety)),
            (
                2,
                ActionKind::MitigateThreat,
                Some(2),
                Some(GoalKind::Resource),
            ),
            (
                3,
                ActionKind::Maintain,
                Some(3),
                Some(GoalKind::Exploration),
            ),
            (
                4,
                ActionKind::AdvanceGoal,
                Some(4),
                Some(GoalKind::Maintenance),
            ),
        ];
        for (action_id, kind, goal_id, goal_kind) in cases {
            assert_eq!(
                sandbox.execute(action_id, kind, goal_id, goal_kind, action_id as u64 * 10),
                Err(SandboxError::InvalidGoal)
            );
        }
        assert_eq!(sandbox.next_outcome_id(), 1);
        assert_eq!(sandbox.last_action_id(), None);
        assert_eq!(sandbox.zone(SandboxZoneKind::Threat).level_bp, 3_000);
        assert_eq!(sandbox.zone(SandboxZoneKind::Uncertainty).level_bp, 3_000);
        assert_eq!(sandbox.zone(SandboxZoneKind::Maintenance).level_bp, 3_000);
    }

    #[test]
    fn linked_safety_maintenance_and_exploration_close_their_goals() {
        let mut safety = DeterministicSandbox::with_levels(10_000, 3_000, 0, 0);
        let safety_outcome = safety
            .execute(
                1,
                ActionKind::MitigateThreat,
                Some(1),
                Some(GoalKind::Safety),
                100,
            )
            .expect("safety action executes");
        assert_eq!(safety_outcome.threat_delta_bp, -3_000);
        assert_eq!(safety_outcome.goal_progress_delta_bp, 5_000);
        assert_eq!(safety.zone(SandboxZoneKind::Threat).level_bp, 0);

        let mut maintenance = DeterministicSandbox::with_levels(10_000, 0, 0, 3_000);
        let maintenance_outcome = maintenance
            .execute(
                1,
                ActionKind::Maintain,
                Some(2),
                Some(GoalKind::Maintenance),
                200,
            )
            .expect("maintenance action executes");
        assert_eq!(maintenance_outcome.maintenance_delta_bp, -3_000);
        assert_eq!(maintenance_outcome.goal_progress_delta_bp, 5_000);
        assert_eq!(maintenance.zone(SandboxZoneKind::Maintenance).level_bp, 0);

        let mut exploration = DeterministicSandbox::with_levels(10_000, 0, 2_500, 0);
        let exploration_outcome = exploration
            .execute(
                1,
                ActionKind::Observe,
                Some(3),
                Some(GoalKind::Exploration),
                300,
            )
            .expect("exploration action executes");
        assert_eq!(exploration_outcome.uncertainty_delta_bp, -2_500);
        assert_eq!(exploration_outcome.goal_progress_delta_bp, 4_500);
        assert_eq!(exploration.zone(SandboxZoneKind::Uncertainty).level_bp, 0);
    }
}
