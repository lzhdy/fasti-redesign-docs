//! Deterministic, in-process L6 model adapter protocol.
//!
//! This module defines the read-only contract between the deterministic
//! runtime and a future model adapter. M40 ships only a placeholder adapter:
//! it never emits proposals, touches stable storage, publishes events, or
//! performs networked or blocking work.

use std::collections::VecDeque;

use crate::endocrine::EndocrineSnapshot;
use crate::l6_proposal::L6ProposalDraft;
use crate::neural::NeuralPlaneSnapshot;
use crate::other_model::{
    OtherEvidenceRef, OtherHypothesisRef, OtherIdentityRef, OtherModelSnapshot,
};
use crate::runtime::RuntimeSnapshot;
use crate::self_model::{SelfActionRef, SelfCapabilityRef, SelfExperienceRef, SelfModelSnapshot};
use crate::social_mirror::{MirrorPropositionRef, MirrorSourceRef, SocialMirrorSnapshot};
use crate::somatic::SomaticSnapshot;

pub const L6_PROTOCOL_VERSION: u16 = 1;
pub const L6_SNAPSHOT_SCHEMA_VERSION: u16 = 1;
pub const L6_PLACEHOLDER_MODEL_VERSION: u64 = 0;
pub const L6_MODEL_VERSION_NOT_APPLICABLE: u64 = 0;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ModelHealth {
    Healthy = 0,
    Degraded = 1,
    Unavailable = 2,
}

impl L6ModelHealth {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ModelFaultReason {
    AdapterUnavailable = 0,
    ProtocolUnsupported = 1,
    InvalidRequest = 2,
    SnapshotExpired = 3,
    BudgetExhausted = 4,
    InternalFault = 5,
    Timeout = 6,
}

impl L6ModelFaultReason {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L6ModelStatus {
    pub protocol_version: u16,
    pub model_version: u64,
    pub health: L6ModelHealth,
    pub fault_reason: Option<L6ModelFaultReason>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct L6ReadOnlySnapshot {
    pub snapshot_schema_version: u16,
    pub captured_at_ns: u64,
    pub runtime: RuntimeSnapshot,
    pub self_model: SelfModelSnapshot,
    pub other_model: OtherModelSnapshot,
    pub social_mirror: SocialMirrorSnapshot,
}

impl L6ReadOnlySnapshot {
    pub fn new(
        captured_at_ns: u64,
        runtime: RuntimeSnapshot,
        self_model: SelfModelSnapshot,
        other_model: OtherModelSnapshot,
        social_mirror: SocialMirrorSnapshot,
    ) -> Self {
        Self {
            snapshot_schema_version: L6_SNAPSHOT_SCHEMA_VERSION,
            captured_at_ns,
            runtime,
            self_model,
            other_model,
            social_mirror,
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = StableHasher::new();
        hasher.write_u16(self.snapshot_schema_version);
        hasher.write_u64(self.captured_at_ns);
        self.runtime.stable_hash(&mut hasher);
        self.self_model.stable_hash(&mut hasher);
        self.other_model.stable_hash(&mut hasher);
        self.social_mirror.stable_hash(&mut hasher);
        hasher.finish()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct L6ModelRequest {
    pub protocol_version: u16,
    pub snapshot: L6ReadOnlySnapshot,
    pub logical_deadline_tick: u64,
    pub logical_budget_ticks: u64,
}

impl L6ModelRequest {
    pub fn new(
        snapshot: L6ReadOnlySnapshot,
        logical_deadline_tick: u64,
        logical_budget_ticks: u64,
    ) -> Self {
        Self {
            protocol_version: L6_PROTOCOL_VERSION,
            snapshot,
            logical_deadline_tick,
            logical_budget_ticks,
        }
    }

    pub fn snapshot_fingerprint(&self) -> u64 {
        self.snapshot.fingerprint()
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ModelOutcome {
    Abstain = 0,
    Proposals = 1,
}

impl L6ModelOutcome {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6ModelResponse {
    pub protocol_version: u16,
    pub model_version: u64,
    pub health: L6ModelHealth,
    pub snapshot_fingerprint: u64,
    pub outcome: L6ModelOutcome,
    pub proposal_drafts: Vec<L6ProposalDraft>,
}

impl L6ModelResponse {
    pub fn abstain(request: &L6ModelRequest, model_version: u64, health: L6ModelHealth) -> Self {
        Self {
            protocol_version: request.protocol_version,
            model_version,
            health,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Abstain,
            proposal_drafts: Vec::new(),
        }
    }

    pub fn proposals(
        request: &L6ModelRequest,
        model_version: u64,
        health: L6ModelHealth,
        proposal_drafts: Vec<L6ProposalDraft>,
    ) -> Self {
        Self {
            protocol_version: request.protocol_version,
            model_version,
            health,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Proposals,
            proposal_drafts,
        }
    }
}

pub trait L6ModelPort {
    fn protocol_version(&self) -> u16;
    fn model_version(&self) -> u64;
    fn status(&self) -> L6ModelStatus;

    /// The default runtime must remain a no-op model lane and preserve its
    /// existing deterministic trace when only the placeholder is installed.
    fn is_placeholder(&self) -> bool {
        false
    }

    /// Synchronously evaluate an owned read-only snapshot.
    ///
    /// Implementations must return immediately using logical state. They must
    /// not block on wall-clock I/O or mutate runtime-owned state.
    fn evaluate(&mut self, request: &L6ModelRequest)
        -> Result<L6ModelResponse, L6ModelFaultReason>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceholderL6ModelPort;

impl PlaceholderL6ModelPort {
    pub const fn new() -> Self {
        Self
    }
}

impl L6ModelPort for PlaceholderL6ModelPort {
    fn protocol_version(&self) -> u16 {
        L6_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        L6_PLACEHOLDER_MODEL_VERSION
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: L6_PLACEHOLDER_MODEL_VERSION,
            health: L6ModelHealth::Unavailable,
            fault_reason: Some(L6ModelFaultReason::AdapterUnavailable),
        }
    }

    fn is_placeholder(&self) -> bool {
        true
    }

    fn evaluate(
        &mut self,
        request: &L6ModelRequest,
    ) -> Result<L6ModelResponse, L6ModelFaultReason> {
        if request.protocol_version != L6_PROTOCOL_VERSION {
            return Err(L6ModelFaultReason::ProtocolUnsupported);
        }
        if request.snapshot.snapshot_schema_version != L6_SNAPSHOT_SCHEMA_VERSION {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        Err(L6ModelFaultReason::AdapterUnavailable)
    }
}

/// Deterministic test/replay adapter that returns scripted immediate results.
///
/// It never blocks or performs external work. Each response is consumed in
/// call order; after the script is exhausted it abstains.
#[derive(Clone, Debug)]
pub struct ScriptedL6ModelPort {
    model_version: u64,
    responses: VecDeque<Result<L6ModelResponse, L6ModelFaultReason>>,
}

impl ScriptedL6ModelPort {
    pub fn new(
        model_version: u64,
        responses: VecDeque<Result<L6ModelResponse, L6ModelFaultReason>>,
    ) -> Self {
        Self {
            model_version: model_version.max(1),
            responses,
        }
    }

    pub fn scripted(responses: Vec<Result<L6ModelResponse, L6ModelFaultReason>>) -> Self {
        Self::new(1, VecDeque::from(responses))
    }
}

impl L6ModelPort for ScriptedL6ModelPort {
    fn protocol_version(&self) -> u16 {
        L6_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        self.model_version
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: self.model_version,
            health: L6ModelHealth::Degraded,
            fault_reason: None,
        }
    }

    fn evaluate(
        &mut self,
        request: &L6ModelRequest,
    ) -> Result<L6ModelResponse, L6ModelFaultReason> {
        if request.protocol_version != L6_PROTOCOL_VERSION {
            return Err(L6ModelFaultReason::ProtocolUnsupported);
        }
        if request.snapshot.snapshot_schema_version != L6_SNAPSHOT_SCHEMA_VERSION {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        self.responses.pop_front().unwrap_or_else(|| {
            Ok(L6ModelResponse::abstain(
                request,
                self.model_version,
                L6ModelHealth::Healthy,
            ))
        })
    }
}

struct StableHasher {
    state: u64,
}

impl StableHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_i16(&mut self, value: i16) {
        self.write_u16(value as u16);
    }

    fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    fn write_f32(&mut self, value: f32) {
        self.write_u32(value.to_bits());
    }

    fn write_f64(&mut self, value: f64) {
        self.write_u64(value.to_bits());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn write_sequence_length(&mut self, length: usize) {
        self.write_usize(length);
    }

    fn finish(self) -> u64 {
        self.state
    }
}

trait StableHash {
    fn stable_hash(&self, hasher: &mut StableHasher);
}

impl<T> StableHash for Vec<T>
where
    T: StableHash,
{
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_sequence_length(self.len());
        for item in self {
            item.stable_hash(hasher);
        }
    }
}

impl<T> StableHash for Option<T>
where
    T: StableHash,
{
    fn stable_hash(&self, hasher: &mut StableHasher) {
        match self {
            None => hasher.write_u8(0),
            Some(value) => {
                hasher.write_u8(1);
                value.stable_hash(hasher);
            }
        }
    }
}

impl StableHash for u16 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u16(*self);
    }
}

impl StableHash for u32 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u32(*self);
    }
}

impl StableHash for u64 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(*self);
    }
}

impl StableHash for usize {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_usize(*self);
    }
}

impl StableHash for i16 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_i16(*self);
    }
}

impl StableHash for i32 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_i32(*self);
    }
}

impl StableHash for f32 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_f32(*self);
    }
}

impl StableHash for f64 {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_f64(*self);
    }
}

impl StableHash for bool {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_bool(*self);
    }
}

impl StableHash for SomaticSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_f32(self.energy);
        hasher.write_f32(self.integrity);
        hasher.write_f32(self.fatigue);
        // Routine tick housekeeping advances baseline sleep pressure even when
        // no semantic event is handled. It therefore must not invalidate an L6
        // candidate that is promoted within the same logical processing window.
        hasher.write_u16(self.current_action);
        hasher.write_u16(self.reflex_state);
        hasher.write_u64(self.reflex_updated_ns);
    }
}

impl StableHash for EndocrineSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_f64(self.hpa);
        hasher.write_f64(self.hpt);
        hasher.write_f64(self.social);
    }
}

impl StableHash for NeuralPlaneSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u16(self.modulators.dopamine_bp);
        hasher.write_u16(self.modulators.serotonin_bp);
        hasher.write_u16(self.modulators.norepinephrine_bp);
        hasher.write_u16(self.modulators.acetylcholine_bp);
        hasher.write_u16(self.autonomic.sympathetic_bp);
        hasher.write_u16(self.autonomic.parasympathetic_bp);
        hasher.write_u16(self.autonomic.arousal_bp);
        hasher.write_usize(self.subscriber_count);
        hasher.write_u64(self.signals_published);
        hasher.write_u64(self.handler_faults);
        hasher.write_u64(self.salience_signals);
        hasher.write_u64(self.reflex_count);
        hasher.write_u64(self.last_reflex_ns);
    }
}

impl StableHash for RuntimeSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.time_ns);
        self.somatic.stable_hash(hasher);
        self.neural.stable_hash(hasher);
        self.endocrine.stable_hash(hasher);
        hasher.write_f64(self.hpa);
        hasher.write_f32(self.motivation_pressure);
        hasher.write_usize(self.memory_len);
        hasher.write_usize(self.output_len);
        // Audit ring length and no-progress housekeeping count are routine
        // telemetry. They can change immediately after the L6 snapshot is taken
        // but before Runtime promotion; excluding them preserves stale detection
        // for semantic state without making every pending candidate permanently
        // stale due to the Runtime's own bookkeeping.
        hasher.write_usize(self.goal_len);
        hasher.write_usize(self.active_goal_len);
        hasher.write_usize(self.goal_transition_len);
        hasher.write_u32(self.drive_total_pressure);
        hasher.write_usize(self.attention_focus_len);
        hasher.write_usize(self.attention_queue_len);
        hasher.write_u16(self.last_decision_code);
        hasher.write_u64(self.decision_nodes);
        hasher.write_bool(self.decision_truncated);
        hasher.write_bool(self.last_decision_explored);
        hasher.write_u64(self.decision_explorations);
        hasher.write_u64(self.decision_clarifications);
        match self.sandbox_zones {
            None => hasher.write_u8(0),
            Some(zones) => {
                hasher.write_u8(1);
                for zone in zones {
                    hasher.write_u16(zone);
                }
            }
        }
        hasher.write_usize(self.learning_entries);
        hasher.write_u64(self.learning_updates);
        hasher.write_u16(self.learning_progress_bp);
    }
}

impl StableHash for SelfActionRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u16(self.action_kind_code);
        hasher.write_u64(self.goal_id);
        hasher.write_u32(self.action_event_id);
        hasher.write_u64(self.outcome_id);
        hasher.write_u64(self.time_ns);
    }
}

impl StableHash for SelfCapabilityRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u16(self.action_kind_code);
        hasher.write_u16(self.goal_kind_code);
        hasher.write_u32(self.context_key);
        hasher.write_u32(self.attempts);
        hasher.write_i32(self.expected_reward_bp);
        hasher.write_u64(self.updated_at_ns);
    }
}

impl StableHash for SelfExperienceRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.evidence_id);
        hasher.write_u32(self.parent_event_id);
        hasher.write_u64(self.time_ns);
        hasher.write_u16(self.kind_code);
    }
}

impl StableHash for SelfModelSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        // Version/reason bookkeeping advances on empty progress-witness ticks.
        // Freshness hashes cover evidence-backed semantic contents, not these
        // routine revision counters.
        self.active_goal_ids.stable_hash(hasher);
        self.current_action.stable_hash(hasher);
        self.capability_refs.stable_hash(hasher);
        self.experience_refs.stable_hash(hasher);
    }
}

impl StableHash for OtherIdentityRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.relation_key);
        hasher.write_u16(self.observer_id);
        hasher.write_u16(self.role_code);
        hasher.write_u64(self.first_seen_ns);
        hasher.write_u64(self.last_seen_ns);
        hasher.write_u32(self.evidence_count);
        hasher.write_u64(self.last_evidence_id);
        hasher.write_u32(self.last_parent_event_id);
    }
}

impl StableHash for OtherEvidenceRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.relation_key);
        hasher.write_u64(self.evidence_id);
        hasher.write_u32(self.parent_event_id);
        hasher.write_u64(self.time_ns);
        hasher.write_u16(self.layer_code);
        hasher.write_u64(self.content_token);
        hasher.write_u16(self.threat_bp);
    }
}

impl StableHash for OtherHypothesisRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.relation_key);
        hasher.write_u16(self.hypothesis_code);
        hasher.write_u16(self.status_code);
        hasher.write_u32(self.support_count);
        hasher.write_u32(self.counter_count);
        hasher.write_u16(self.confidence_bp);
        hasher.write_u64(self.support_evidence_id);
        hasher.write_u64(self.counter_evidence_id);
        hasher.write_u64(self.version);
        hasher.write_u64(self.updated_at_ns);
    }
}

impl StableHash for OtherModelSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.continuity_version);
        hasher.write_u64(self.revision_version);
        self.identities.stable_hash(hasher);
        self.hypotheses.stable_hash(hasher);
        self.recent_evidence.stable_hash(hasher);
    }
}

impl StableHash for MirrorSourceRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.relation_key);
        hasher.write_u16(self.observer_id);
        hasher.write_u16(self.source_grade_code);
        hasher.write_u16(self.evidence_layer_code);
        hasher.write_u32(self.support_count);
        hasher.write_u32(self.counter_count);
        hasher.write_u16(self.source_weight_bp);
        hasher.write_u16(self.confidence_bp);
        hasher.write_u64(self.last_evidence_id);
        hasher.write_u32(self.last_parent_event_id);
        self.source_evidence_ids.stable_hash(hasher);
    }
}

impl StableHash for MirrorPropositionRef {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.proposition_id);
        hasher.write_u16(self.area_code);
        hasher.write_u64(self.target_ref_key);
        hasher.write_u64(self.content_token);
        hasher.write_i16(self.direction_bp);
        hasher.write_u16(self.proposed_delta_bp);
        hasher.write_u16(self.disposition_code);
        hasher.write_u16(self.base_disposition_code);
        hasher.write_u16(self.reason_code);
        hasher.write_u16(self.conflict_code);
        hasher.write_u16(self.bias_flag_mask);
        hasher.write_u64(self.version);
        hasher.write_u64(self.prior_version);
        hasher.write_u64(self.evidence_id);
        hasher.write_u32(self.parent_event_id);
        hasher.write_u64(self.updated_at_ns);
        self.source.stable_hash(hasher);
    }
}

impl StableHash for SocialMirrorSnapshot {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_u64(self.continuity_version);
        hasher.write_u64(self.revision_version);
        hasher.write_u32(self.active_count);
        hasher.write_u32(self.held_count);
        hasher.write_u32(self.rejected_count);
        hasher.write_u32(self.conflict_count);
        hasher.write_sequence_length(self.fault_reason_counts.len());
        for count in self.fault_reason_counts {
            hasher.write_u64(count);
        }
        self.propositions.stable_hash(hasher);
        self.recent_revisions.stable_hash(hasher);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::other_model::OtherModel;
    use crate::runtime::Runtime;
    use crate::self_model::SelfModel;
    use crate::social_mirror::SocialMirrorModel;

    fn test_snapshot(captured_at_ns: u64) -> L6ReadOnlySnapshot {
        let runtime = Runtime::new(1, 2, 3).snapshot();
        L6ReadOnlySnapshot::new(
            captured_at_ns,
            runtime,
            SelfModel::new().snapshot(),
            OtherModel::new().snapshot(),
            SocialMirrorModel::new().snapshot(),
        )
    }

    #[test]
    fn placeholder_reports_unavailable_and_rejects_evaluation() {
        let mut port = PlaceholderL6ModelPort::new();
        let request = L6ModelRequest::new(test_snapshot(1_234), 42, 8);

        assert_eq!(port.protocol_version(), L6_PROTOCOL_VERSION);
        assert_eq!(port.model_version(), L6_PLACEHOLDER_MODEL_VERSION);
        assert_eq!(port.status().health, L6ModelHealth::Unavailable);
        assert_eq!(
            port.status().fault_reason,
            Some(L6ModelFaultReason::AdapterUnavailable)
        );
        assert_eq!(
            port.evaluate(&request),
            Err(L6ModelFaultReason::AdapterUnavailable)
        );
        assert_eq!(
            port.evaluate(&request),
            Err(L6ModelFaultReason::AdapterUnavailable)
        );
    }

    #[test]
    fn placeholder_rejects_contract_version_mismatches_before_unavailability() {
        let mut port = PlaceholderL6ModelPort::new();
        let mut protocol_request = L6ModelRequest::new(test_snapshot(1_235), 42, 8);
        protocol_request.protocol_version = L6_PROTOCOL_VERSION.wrapping_add(1);
        assert_eq!(
            port.evaluate(&protocol_request),
            Err(L6ModelFaultReason::ProtocolUnsupported)
        );

        let mut schema_request = L6ModelRequest::new(test_snapshot(1_236), 42, 8);
        schema_request.snapshot.snapshot_schema_version =
            L6_SNAPSHOT_SCHEMA_VERSION.wrapping_add(1);
        assert_eq!(
            port.evaluate(&schema_request),
            Err(L6ModelFaultReason::InvalidRequest)
        );
    }

    #[test]
    fn read_only_snapshot_is_owned_cloneable_and_deterministically_fingerprinted() {
        let snapshot = test_snapshot(7_777);
        let cloned = snapshot.clone();

        assert_eq!(snapshot, cloned);
        assert_eq!(snapshot.fingerprint(), cloned.fingerprint());
        assert_eq!(snapshot.snapshot_schema_version, L6_SNAPSHOT_SCHEMA_VERSION);
    }

    #[test]
    fn fingerprint_detects_scalar_and_ordering_changes() {
        let baseline = test_snapshot(100);
        let mut changed_timestamp = baseline.clone();
        changed_timestamp.captured_at_ns = 101;

        let mut reordered_goals = baseline.clone();
        reordered_goals.self_model.active_goal_ids = vec![2, 1];
        let mut ordered_goals = baseline.clone();
        ordered_goals.self_model.active_goal_ids = vec![1, 2];

        assert_ne!(baseline.fingerprint(), changed_timestamp.fingerprint());
        assert_ne!(reordered_goals.fingerprint(), ordered_goals.fingerprint());
    }

    #[test]
    fn request_and_abstain_response_preserve_snapshot_identity() {
        let request = L6ModelRequest::new(test_snapshot(888), 100, 10);
        let response = L6ModelResponse::abstain(
            &request,
            L6_PLACEHOLDER_MODEL_VERSION,
            L6ModelHealth::Degraded,
        );

        assert_eq!(request.protocol_version, L6_PROTOCOL_VERSION);
        assert_eq!(response.protocol_version, L6_PROTOCOL_VERSION);
        assert_eq!(
            response.snapshot_fingerprint,
            request.snapshot.fingerprint()
        );
        assert_eq!(response.outcome, L6ModelOutcome::Abstain);
    }
}
