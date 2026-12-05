//! In-memory, bounded L6 proposal envelopes.
//!
//! Proposals are candidate inputs only. This module has no persistence trait,
//! publisher, action gate, runtime writer, or stable-state mutation path.

use std::collections::{BTreeMap, VecDeque};

use crate::decision::ActionKind;
use crate::goal::GoalKind;
use crate::l6_model::L6_PROTOCOL_VERSION;
use crate::memory::MemoryKind;

pub const L6_PROMPT_VERSION: u16 = 1;
pub const L6_MAX_PROPOSALS: usize = 32;
pub const L6_MAX_TERMINAL_AUDIT: usize = 32;
pub const L6_MAX_EVIDENCE_REFS: usize = 8;
pub const L6_MAX_CONFIDENCE_BP: u16 = 10_000;
pub const L6_MIN_SIGNED_BP: i32 = -10_000;
pub const L6_MAX_SIGNED_BP: i32 = 10_000;
pub const L6_MAX_PROPOSAL_TTL_NS: u64 = 1_000_000_000;

pub const L6_ABSTAIN_NO_EVIDENCE: u16 = 0;
pub const L6_ABSTAIN_LOW_CONFIDENCE: u16 = 1;
pub const L6_ABSTAIN_BUDGET: u16 = 2;
pub const L6_ABSTAIN_ADAPTER_UNAVAILABLE: u16 = 3;
pub const L6_ABSTAIN_REASON_MAX: u16 = L6_ABSTAIN_ADAPTER_UNAVAILABLE;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ProposalSourceCategory {
    ScriptedAdapter = 0,
    ReplayAdapter = 1,
    LanguageUserExpression = 2,
    LanguageToolResult = 3,
    LanguageDocument = 4,
    LanguageWebPage = 5,
    LanguageOtherMessage = 6,
    LanguageScriptedTest = 7,
    /// M48.1: a candidate that arrived through the deferred out-of-process
    /// protocol. The default lane never produces this value.
    OutOfProcessAdapter = 8,
}

impl L6ProposalSourceCategory {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ProposalKind {
    Goal = 0,
    Action = 1,
    Memory = 2,
    SelfRevision = 3,
    Abstain = 4,
}

impl L6ProposalKind {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ProposalDisposition {
    Pending = 0,
    Held = 1,
    Rejected = 2,
    Expired = 3,
    Countered = 4,
    RolledBack = 5,
    Accepted = 6,
}

impl L6ProposalDisposition {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Pending,
            1 => Self::Held,
            2 => Self::Rejected,
            3 => Self::Expired,
            4 => Self::Countered,
            5 => Self::RolledBack,
            6 => Self::Accepted,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ProposalScope {
    CurrentTick,
    ActiveGoal(u64),
    Evidence(u64),
    MaintenanceWindow(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum L6ProposalPayload {
    Goal {
        goal_kind_code: u16,
        origin_evidence_id: u64,
        target_value: u32,
        urgency_bp: u16,
    },
    Action {
        action_kind_code: u16,
        goal_id: u64,
        expected_reward_bp: i32,
        risk_bp: u16,
    },
    Memory {
        memory_kind_code: u16,
        content_token: u64,
        strength_bp: u16,
        relation_key: u64,
    },
    SelfRevision {
        target_area_code: u16,
        target_ref_key: u64,
        proposed_delta_bp: u16,
    },
    Abstain {
        reason_code: u16,
    },
}

impl L6ProposalPayload {
    pub const fn kind(&self) -> L6ProposalKind {
        match self {
            Self::Goal { .. } => L6ProposalKind::Goal,
            Self::Action { .. } => L6ProposalKind::Action,
            Self::Memory { .. } => L6ProposalKind::Memory,
            Self::SelfRevision { .. } => L6ProposalKind::SelfRevision,
            Self::Abstain { .. } => L6ProposalKind::Abstain,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6ProposalDraft {
    pub source: L6ProposalSourceCategory,
    pub prompt_version: u16,
    pub model_version: u64,
    pub input_snapshot_fingerprint: u64,
    pub evidence_refs: Vec<u64>,
    pub parent_event_id: u32,
    pub confidence_bp: u16,
    pub scope: L6ProposalScope,
    pub ttl_ns: u64,
    pub payload: L6ProposalPayload,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6ProposalEnvelope {
    pub envelope_id: u64,
    pub rollback_id: u64,
    pub source: L6ProposalSourceCategory,
    pub protocol_version: u16,
    pub prompt_version: u16,
    pub model_version: u64,
    pub input_snapshot_fingerprint: u64,
    pub evidence_refs: Vec<u64>,
    pub parent_event_id: u32,
    pub confidence_bp: u16,
    pub scope: L6ProposalScope,
    pub created_at_ns: u64,
    pub ttl_ns: u64,
    pub expires_at_ns: u64,
    pub disposition: L6ProposalDisposition,
    pub payload: L6ProposalPayload,
}

impl L6ProposalEnvelope {
    pub const fn kind(&self) -> L6ProposalKind {
        self.payload.kind()
    }

    pub const fn is_terminal(&self) -> bool {
        matches!(
            self.disposition,
            L6ProposalDisposition::Rejected
                | L6ProposalDisposition::Expired
                | L6ProposalDisposition::Countered
                | L6ProposalDisposition::RolledBack
                | L6ProposalDisposition::Accepted
        )
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6ProposalError {
    InvalidRequest = 0,
    CapacityRejected = 1,
    UnknownEnvelope = 2,
    UnknownRollback = 3,
    AcceptForbidden = 4,
    AlreadyTerminal = 5,
}

impl L6ProposalError {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6ExpiryReport {
    pub expired_envelope_ids: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct BoundedL6ProposalQueue {
    next_envelope_id: u64,
    next_rollback_id: u64,
    order: VecDeque<u64>,
    proposals: BTreeMap<u64, L6ProposalEnvelope>,
    rollback_index: BTreeMap<u64, u64>,
}

impl Default for BoundedL6ProposalQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl BoundedL6ProposalQueue {
    pub const fn capacity() -> usize {
        L6_MAX_PROPOSALS
    }

    pub fn new() -> Self {
        Self {
            next_envelope_id: 1,
            next_rollback_id: 1,
            order: VecDeque::new(),
            proposals: BTreeMap::new(),
            rollback_index: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.proposals.len()
    }

    pub fn active_len(&self) -> usize {
        self.proposals
            .values()
            .filter(|envelope| !envelope.is_terminal())
            .count()
    }

    fn terminal_len(&self) -> usize {
        self.proposals
            .values()
            .filter(|envelope| envelope.is_terminal())
            .count()
    }

    fn evict_oldest_terminal(&mut self) -> Result<(), L6ProposalError> {
        let position = self
            .order
            .iter()
            .position(|envelope_id| {
                self.proposals
                    .get(envelope_id)
                    .map(L6ProposalEnvelope::is_terminal)
                    .unwrap_or(false)
            })
            .ok_or(L6ProposalError::InvalidRequest)?;
        let envelope_id = self
            .order
            .remove(position)
            .ok_or(L6ProposalError::InvalidRequest)?;
        self.proposals.remove(&envelope_id);
        self.rollback_index.retain(|_, id| *id != envelope_id);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.proposals.is_empty()
    }

    pub fn get(&self, envelope_id: u64) -> Option<&L6ProposalEnvelope> {
        self.proposals.get(&envelope_id)
    }

    pub fn get_by_rollback(&self, rollback_id: u64) -> Option<&L6ProposalEnvelope> {
        let envelope_id = self.rollback_index.get(&rollback_id)?;
        self.proposals.get(envelope_id)
    }

    pub fn iter_ordered(&self) -> impl Iterator<Item = &L6ProposalEnvelope> {
        self.order
            .iter()
            .filter_map(|envelope_id| self.proposals.get(envelope_id))
    }

    pub fn pending_ids(&self) -> Vec<u64> {
        self.iter_ordered()
            .filter(|envelope| envelope.disposition == L6ProposalDisposition::Pending)
            .map(|envelope| envelope.envelope_id)
            .collect()
    }

    pub fn submit(&mut self, now_ns: u64, draft: L6ProposalDraft) -> Result<u64, L6ProposalError> {
        self.validate_draft(&draft)?;
        self.sweep_expired(now_ns);
        if self.active_len() >= L6_MAX_PROPOSALS {
            return Err(L6ProposalError::CapacityRejected);
        }
        while self.terminal_len() > L6_MAX_TERMINAL_AUDIT {
            self.evict_oldest_terminal()?;
        }
        if self.next_envelope_id == u64::MAX || self.next_rollback_id == u64::MAX {
            return Err(L6ProposalError::InvalidRequest);
        }

        let envelope_id = self.next_envelope_id;
        let rollback_id = self.next_rollback_id;
        self.next_envelope_id = self.next_envelope_id.saturating_add(1);
        self.next_rollback_id = self.next_rollback_id.saturating_add(1);
        let expires_at_ns = now_ns
            .checked_add(draft.ttl_ns)
            .ok_or(L6ProposalError::InvalidRequest)?;

        let envelope = L6ProposalEnvelope {
            envelope_id,
            rollback_id,
            source: draft.source,
            protocol_version: L6_PROTOCOL_VERSION,
            prompt_version: draft.prompt_version,
            model_version: draft.model_version,
            input_snapshot_fingerprint: draft.input_snapshot_fingerprint,
            evidence_refs: draft.evidence_refs,
            parent_event_id: draft.parent_event_id,
            confidence_bp: draft.confidence_bp,
            scope: draft.scope,
            created_at_ns: now_ns,
            ttl_ns: draft.ttl_ns,
            expires_at_ns,
            disposition: L6ProposalDisposition::Pending,
            payload: draft.payload,
        };
        self.proposals.insert(envelope_id, envelope);
        self.rollback_index.insert(rollback_id, envelope_id);
        self.order.push_back(envelope_id);
        Ok(envelope_id)
    }

    pub fn sweep_expired(&mut self, now_ns: u64) -> L6ExpiryReport {
        let mut expired_envelope_ids = Vec::new();
        for envelope_id in &self.order {
            let Some(envelope) = self.proposals.get_mut(envelope_id) else {
                continue;
            };
            if envelope.expires_at_ns <= now_ns
                && matches!(
                    envelope.disposition,
                    L6ProposalDisposition::Pending | L6ProposalDisposition::Held
                )
            {
                envelope.disposition = L6ProposalDisposition::Expired;
                expired_envelope_ids.push(*envelope_id);
            }
        }
        L6ExpiryReport {
            expired_envelope_ids,
        }
    }

    pub fn hold(&mut self, envelope_id: u64) -> Result<(), L6ProposalError> {
        self.transition(envelope_id, L6ProposalDisposition::Held)
    }

    pub fn reject(&mut self, envelope_id: u64) -> Result<(), L6ProposalError> {
        self.transition(envelope_id, L6ProposalDisposition::Rejected)
    }

    pub fn counter(&mut self, envelope_id: u64) -> Result<(), L6ProposalError> {
        self.transition(envelope_id, L6ProposalDisposition::Countered)
    }

    pub fn rollback_by_id(&mut self, rollback_id: u64) -> Result<u64, L6ProposalError> {
        let envelope_id = *self
            .rollback_index
            .get(&rollback_id)
            .ok_or(L6ProposalError::UnknownRollback)?;
        let envelope = self
            .proposals
            .get_mut(&envelope_id)
            .ok_or(L6ProposalError::UnknownEnvelope)?;
        match envelope.disposition {
            L6ProposalDisposition::Pending
            | L6ProposalDisposition::Held
            | L6ProposalDisposition::Countered
            | L6ProposalDisposition::Accepted => {
                envelope.disposition = L6ProposalDisposition::RolledBack;
                Ok(envelope_id)
            }
            _ => Err(L6ProposalError::AlreadyTerminal),
        }
    }

    pub fn accept(&mut self, _envelope_id: u64) -> Result<(), L6ProposalError> {
        Err(L6ProposalError::AcceptForbidden)
    }

    pub(crate) fn accept_for_runtime(&mut self, envelope_id: u64) -> Result<(), L6ProposalError> {
        let envelope = self
            .proposals
            .get_mut(&envelope_id)
            .ok_or(L6ProposalError::UnknownEnvelope)?;
        match envelope.disposition {
            L6ProposalDisposition::Pending => {
                envelope.disposition = L6ProposalDisposition::Accepted;
                Ok(())
            }
            _ => Err(L6ProposalError::AlreadyTerminal),
        }
    }

    fn transition(
        &mut self,
        envelope_id: u64,
        target: L6ProposalDisposition,
    ) -> Result<(), L6ProposalError> {
        let envelope = self
            .proposals
            .get_mut(&envelope_id)
            .ok_or(L6ProposalError::UnknownEnvelope)?;
        match (envelope.disposition, target) {
            (L6ProposalDisposition::Pending, L6ProposalDisposition::Held)
            | (
                L6ProposalDisposition::Pending | L6ProposalDisposition::Held,
                L6ProposalDisposition::Rejected | L6ProposalDisposition::Countered,
            ) => {
                envelope.disposition = target;
                Ok(())
            }
            _ => Err(L6ProposalError::AlreadyTerminal),
        }
    }

    fn validate_draft(&self, draft: &L6ProposalDraft) -> Result<(), L6ProposalError> {
        if draft.prompt_version != L6_PROMPT_VERSION
            || draft.model_version == 0
            || draft.confidence_bp > L6_MAX_CONFIDENCE_BP
            || draft.ttl_ns == 0
            || draft.ttl_ns > L6_MAX_PROPOSAL_TTL_NS
            || draft.evidence_refs.len() > L6_MAX_EVIDENCE_REFS
        {
            return Err(L6ProposalError::InvalidRequest);
        }
        validate_scope(draft.scope)?;
        validate_evidence_refs(&draft.evidence_refs)?;
        validate_payload(&draft.payload)?;
        Ok(())
    }
}

fn validate_scope(scope: L6ProposalScope) -> Result<(), L6ProposalError> {
    let valid = match scope {
        L6ProposalScope::CurrentTick => true,
        L6ProposalScope::ActiveGoal(id)
        | L6ProposalScope::Evidence(id)
        | L6ProposalScope::MaintenanceWindow(id) => id != 0,
    };
    if valid {
        Ok(())
    } else {
        Err(L6ProposalError::InvalidRequest)
    }
}

fn validate_evidence_refs(evidence_refs: &[u64]) -> Result<(), L6ProposalError> {
    for (index, evidence_id) in evidence_refs.iter().enumerate() {
        if *evidence_id == 0 || evidence_refs[..index].contains(evidence_id) {
            return Err(L6ProposalError::InvalidRequest);
        }
    }
    Ok(())
}

fn bounded_bp(value: u16) -> bool {
    value <= L6_MAX_CONFIDENCE_BP
}

fn bounded_signed_bp(value: i32) -> bool {
    (L6_MIN_SIGNED_BP..=L6_MAX_SIGNED_BP).contains(&value)
}

fn validate_payload(payload: &L6ProposalPayload) -> Result<(), L6ProposalError> {
    let valid = match payload {
        L6ProposalPayload::Goal {
            goal_kind_code,
            origin_evidence_id,
            target_value,
            urgency_bp,
        } => {
            GoalKind::from_code(*goal_kind_code).is_some()
                && *origin_evidence_id != 0
                && *target_value != 0
                && bounded_bp(*urgency_bp)
        }
        L6ProposalPayload::Action {
            action_kind_code,
            goal_id,
            expected_reward_bp,
            risk_bp,
        } => {
            ActionKind::from_code(*action_kind_code).is_some()
                && *goal_id != 0
                && bounded_signed_bp(*expected_reward_bp)
                && bounded_bp(*risk_bp)
        }
        L6ProposalPayload::Memory {
            memory_kind_code,
            content_token,
            strength_bp,
            ..
        } => {
            MemoryKind::try_from_code(*memory_kind_code).is_ok()
                && *content_token != 0
                && bounded_bp(*strength_bp)
        }
        L6ProposalPayload::SelfRevision {
            target_area_code,
            target_ref_key,
            proposed_delta_bp,
        } => *target_area_code <= 3 && *target_ref_key != 0 && bounded_bp(*proposed_delta_bp),
        L6ProposalPayload::Abstain { reason_code } => *reason_code <= L6_ABSTAIN_REASON_MAX,
    };
    if valid {
        Ok(())
    } else {
        Err(L6ProposalError::InvalidRequest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal_draft() -> L6ProposalDraft {
        L6ProposalDraft {
            source: L6ProposalSourceCategory::ScriptedAdapter,
            prompt_version: L6_PROMPT_VERSION,
            model_version: 1,
            input_snapshot_fingerprint: 12_345,
            evidence_refs: vec![10, 11],
            parent_event_id: 7,
            confidence_bp: 8_200,
            scope: L6ProposalScope::ActiveGoal(42),
            ttl_ns: 100,
            payload: L6ProposalPayload::Goal {
                goal_kind_code: 3,
                origin_evidence_id: 10,
                target_value: 5,
                urgency_bp: 2_000,
            },
        }
    }

    #[test]
    fn bounds_are_frozen_by_tests() {
        assert_eq!(L6_MAX_PROPOSALS, 32);
        assert_eq!(L6_MAX_TERMINAL_AUDIT, 32);
        assert_eq!(L6_MAX_EVIDENCE_REFS, 8);
        assert_eq!(L6_MAX_CONFIDENCE_BP, 10_000);
        assert_eq!(L6_MAX_PROPOSAL_TTL_NS, 1_000_000_000);
    }

    #[test]
    fn queue_assigns_deterministic_ids_and_preserves_insertion_order() {
        let mut queue = BoundedL6ProposalQueue::new();
        let first = queue.submit(10, goal_draft()).unwrap();
        let mut second_draft = goal_draft();
        second_draft.payload = L6ProposalPayload::Abstain {
            reason_code: L6_ABSTAIN_NO_EVIDENCE,
        };
        second_draft.ttl_ns = 50;
        let second = queue.submit(20, second_draft).unwrap();

        assert_eq!((first, second), (1, 2));
        assert_eq!(queue.pending_ids(), vec![1, 2]);
        let first_envelope = queue.get(first).unwrap();
        assert_eq!(first_envelope.rollback_id, 1);
        assert_eq!(first_envelope.created_at_ns, 10);
        assert_eq!(first_envelope.expires_at_ns, 110);
        assert_eq!(first_envelope.kind(), L6ProposalKind::Goal);
        assert_eq!(
            queue
                .iter_ordered()
                .map(|item| item.envelope_id)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn full_queue_rejects_without_overwriting_or_evicting_terminal_entries() {
        let mut queue = BoundedL6ProposalQueue::new();
        for index in 0..L6_MAX_PROPOSALS as u64 {
            let mut draft = goal_draft();
            draft.input_snapshot_fingerprint = index + 1;
            queue.submit(0, draft).unwrap();
        }
        assert_eq!(queue.len(), L6_MAX_PROPOSALS);
        assert_eq!(
            queue.submit(99, goal_draft()),
            Err(L6ProposalError::CapacityRejected)
        );
        assert_eq!(queue.get(1).unwrap().envelope_id, 1);
    }

    #[test]
    fn ttl_sweep_only_changes_candidate_disposition() {
        let mut queue = BoundedL6ProposalQueue::new();
        let id = queue.submit(0, goal_draft()).unwrap();
        assert_eq!(queue.sweep_expired(99).expired_envelope_ids, vec![]);
        assert_eq!(queue.sweep_expired(100).expired_envelope_ids, vec![id]);
        assert_eq!(
            queue.get(id).unwrap().disposition,
            L6ProposalDisposition::Expired
        );
        assert_eq!(queue.hold(id), Err(L6ProposalError::AlreadyTerminal));
    }

    #[test]
    fn expired_entries_free_capacity_but_remain_auditable() {
        let mut queue = BoundedL6ProposalQueue::new();
        for index in 0..L6_MAX_PROPOSALS as u64 {
            let mut draft = goal_draft();
            draft.input_snapshot_fingerprint = index + 1;
            queue.submit(0, draft).unwrap();
        }
        assert_eq!(
            queue.submit(99, goal_draft()),
            Err(L6ProposalError::CapacityRejected)
        );
        let report = queue.sweep_expired(100);
        assert_eq!(report.expired_envelope_ids.len(), L6_MAX_PROPOSALS);
        let new_id = queue.submit(101, goal_draft()).unwrap();
        assert_eq!(new_id, (L6_MAX_PROPOSALS + 1) as u64);
        assert!(queue.get(1).is_some());
    }

    #[test]
    fn dispositions_are_closed_and_acceptance_remains_forbidden() {
        let mut queue = BoundedL6ProposalQueue::new();
        let id = queue.submit(0, goal_draft()).unwrap();
        assert_eq!(queue.hold(id), Ok(()));
        assert_eq!(queue.counter(id), Ok(()));
        let rollback_id = queue.get(id).unwrap().rollback_id;
        assert_eq!(queue.rollback_by_id(rollback_id), Ok(id));
        assert_eq!(
            queue.get(id).unwrap().disposition,
            L6ProposalDisposition::RolledBack
        );
        assert_eq!(queue.accept(id), Err(L6ProposalError::AcceptForbidden));
        assert_eq!(
            queue.get(id).unwrap().disposition,
            L6ProposalDisposition::RolledBack
        );
    }

    #[test]
    fn rollback_lookup_is_explicit_and_unknown_ids_are_rejected() {
        let mut queue = BoundedL6ProposalQueue::new();
        let id = queue.submit(0, goal_draft()).unwrap();
        let rollback_id = queue.get(id).unwrap().rollback_id;
        assert_eq!(queue.get_by_rollback(rollback_id).unwrap().envelope_id, id);
        assert_eq!(
            queue.rollback_by_id(999),
            Err(L6ProposalError::UnknownRollback)
        );
        assert_eq!(queue.reject(999), Err(L6ProposalError::UnknownEnvelope));
    }

    #[test]
    fn zero_based_whitelisted_goal_action_and_memory_codes_remain_valid() {
        let mut queue = BoundedL6ProposalQueue::new();
        let mut resource_draft = goal_draft();
        resource_draft.payload = L6ProposalPayload::Goal {
            goal_kind_code: GoalKind::Resource.code(),
            origin_evidence_id: 10,
            target_value: 5,
            urgency_bp: 2_000,
        };
        assert!(queue.submit(0, resource_draft).is_ok());

        let mut observe_draft = goal_draft();
        observe_draft.payload = L6ProposalPayload::Action {
            action_kind_code: ActionKind::Observe.code(),
            goal_id: 10,
            expected_reward_bp: 0,
            risk_bp: 0,
        };
        assert!(queue.submit(0, observe_draft).is_ok());

        let mut episodic_draft = goal_draft();
        episodic_draft.payload = L6ProposalPayload::Memory {
            memory_kind_code: MemoryKind::Episodic.code(),
            content_token: 10,
            strength_bp: 2_000,
            relation_key: 0,
        };
        assert!(queue.submit(0, episodic_draft).is_ok());
    }

    #[test]
    fn invalid_evidence_confidence_ttl_and_payloads_are_rejected() {
        let mut queue = BoundedL6ProposalQueue::new();
        let mut duplicate_evidence = goal_draft();
        duplicate_evidence.evidence_refs = vec![1, 1];
        assert_eq!(
            queue.submit(0, duplicate_evidence),
            Err(L6ProposalError::InvalidRequest)
        );

        let mut too_many_refs = goal_draft();
        too_many_refs.evidence_refs = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        assert_eq!(
            queue.submit(0, too_many_refs),
            Err(L6ProposalError::InvalidRequest)
        );

        let mut bad_confidence = goal_draft();
        bad_confidence.confidence_bp = 10_001;
        assert_eq!(
            queue.submit(0, bad_confidence),
            Err(L6ProposalError::InvalidRequest)
        );

        let mut bad_ttl = goal_draft();
        bad_ttl.ttl_ns = L6_MAX_PROPOSAL_TTL_NS + 1;
        assert_eq!(
            queue.submit(0, bad_ttl),
            Err(L6ProposalError::InvalidRequest)
        );

        let mut bad_payload = goal_draft();
        bad_payload.payload = L6ProposalPayload::Action {
            action_kind_code: 99,
            goal_id: 1,
            expected_reward_bp: 0,
            risk_bp: 0,
        };
        assert_eq!(
            queue.submit(0, bad_payload),
            Err(L6ProposalError::InvalidRequest)
        );

        let mut bad_scope = goal_draft();
        bad_scope.scope = L6ProposalScope::ActiveGoal(0);
        assert_eq!(
            queue.submit(0, bad_scope),
            Err(L6ProposalError::InvalidRequest)
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn restart_starts_with_an_empty_in_memory_candidate_area() {
        let mut first_runtime = BoundedL6ProposalQueue::new();
        first_runtime.submit(0, goal_draft()).unwrap();
        assert_eq!(first_runtime.len(), 1);
        let restarted_runtime = BoundedL6ProposalQueue::new();
        assert!(restarted_runtime.is_empty());
        assert_eq!(restarted_runtime.pending_ids(), Vec::<u64>::new());
    }
}
