//! Deterministic in-process coordination state for the L6 model lane.
//!
//! This coordinator owns only volatile model-lane state and candidate
//! envelopes. It has no stable-state writer, execution path, or wall-clock
//! waiting. Timeout and recovery are immediate logical state transitions.

use crate::l6_model::{
    L6ModelFaultReason, L6ModelHealth, L6ModelOutcome, L6ModelRequest, L6ModelResponse,
    L6ReadOnlySnapshot, L6_PROTOCOL_VERSION,
};
use crate::l6_outbound::{
    L6OutboundDisposition, L6OutboundHostHealth, L6OutboundLedger, L6OutboundModelPort,
    L6OutboundPingOutcome, L6OutboundRequest, L6OutboundResponse, L6OutboundResponseReport,
    L6OutboundSessionOutcome, L6OutboundStats, L6OutboundTerminalRecord, L6_MAX_ENVELOPE_LINKS,
};
use crate::l6_proposal::{
    BoundedL6ProposalQueue, L6ExpiryReport, L6ProposalDraft, L6ProposalError,
    L6ProposalSourceCategory, L6_PROMPT_VERSION,
};

pub const L6_CIRCUIT_FAILURE_THRESHOLD: u32 = 3;
pub const L6_CIRCUIT_COOLDOWN_NS: u64 = 300_000_000;
pub const L6_LOGICAL_CALL_BUDGET_TICKS: u64 = 1;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum L6CircuitState {
    #[default]
    Closed = 0,
    Open = 1,
    HalfOpen = 2,
}

impl L6CircuitState {
    pub const fn code(self) -> u8 {
        self as u8
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6DegradationPosture {
    ContinueDeterministic = 0,
    Wait = 1,
    RequestClarification = 2,
    SafeStop = 3,
    Abstain = 4,
}

impl L6DegradationPosture {
    pub const fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6CallDecision {
    Call,
    OpenSkip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L6CallBudget {
    pub l6_tick: u64,
    pub logical_deadline_tick: u64,
    pub logical_budget_ticks: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6CallReport {
    pub decision: L6CallDecision,
    pub posture: L6DegradationPosture,
    pub submitted_envelope_ids: Vec<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct L6RuntimeStats {
    pub l6_ticks: u64,
    pub evaluations: u64,
    pub successful_evaluations: u64,
    pub abstentions: u64,
    pub proposals_submitted: u64,
    pub capacity_rejections: u64,
    pub invalid_responses: u64,
    pub timeouts: u64,
    pub adapter_unavailable: u64,
    pub protocol_unsupported: u64,
    pub invalid_requests: u64,
    pub snapshot_expired: u64,
    pub budget_exhausted: u64,
    pub internal_faults: u64,
    pub open_circuit_skips: u64,
    pub circuit_openings: u64,
    pub half_open_probes: u64,
    pub circuit_recoveries: u64,
    pub degradation_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct L6CircuitBreaker {
    state: L6CircuitState,
    consecutive_failures: u32,
    opened_at_ns: u64,
    probe_in_flight: bool,
}

impl Default for L6CircuitBreaker {
    fn default() -> Self {
        Self {
            state: L6CircuitState::Closed,
            consecutive_failures: 0,
            opened_at_ns: 0,
            probe_in_flight: false,
        }
    }
}

impl L6CircuitBreaker {
    fn before_call(&mut self, now_ns: u64) -> L6CallDecision {
        match self.state {
            L6CircuitState::Closed => L6CallDecision::Call,
            L6CircuitState::Open => {
                if now_ns >= self.opened_at_ns.saturating_add(L6_CIRCUIT_COOLDOWN_NS) {
                    self.state = L6CircuitState::HalfOpen;
                    self.probe_in_flight = true;
                    L6CallDecision::Call
                } else {
                    L6CallDecision::OpenSkip
                }
            }
            L6CircuitState::HalfOpen => {
                if self.probe_in_flight {
                    L6CallDecision::OpenSkip
                } else {
                    self.probe_in_flight = true;
                    L6CallDecision::Call
                }
            }
        }
    }

    fn on_success(&mut self) -> bool {
        let recovered = self.state == L6CircuitState::HalfOpen;
        self.state = L6CircuitState::Closed;
        self.consecutive_failures = 0;
        self.opened_at_ns = 0;
        self.probe_in_flight = false;
        recovered
    }

    fn on_failure(&mut self, now_ns: u64) -> bool {
        self.probe_in_flight = false;
        if self.state == L6CircuitState::HalfOpen {
            self.state = L6CircuitState::Open;
            self.opened_at_ns = now_ns;
            self.consecutive_failures = L6_CIRCUIT_FAILURE_THRESHOLD;
            return true;
        }

        let was_open = self.state == L6CircuitState::Open;
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if self.consecutive_failures >= L6_CIRCUIT_FAILURE_THRESHOLD {
            self.state = L6CircuitState::Open;
            self.opened_at_ns = now_ns;
        }
        !was_open && self.state == L6CircuitState::Open
    }
}

#[derive(Clone, Debug)]
pub struct L6RuntimeCoordinator {
    queue: BoundedL6ProposalQueue,
    circuit: L6CircuitBreaker,
    stats: L6RuntimeStats,
    /// M48.1 deferred out-of-process correlation ledger. Volatile, bounded and
    /// never a writer: it only decides whether a response may be applied.
    outbound: L6OutboundLedger,
    /// M48.2 envelope-id to request-id links for admitted out-of-process
    /// candidates. Volatile, bounded, and never a writer.
    outbound_links: Vec<(u64, u64)>,
}

impl Default for L6RuntimeCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl L6RuntimeCoordinator {
    pub fn new() -> Self {
        Self {
            queue: BoundedL6ProposalQueue::new(),
            circuit: L6CircuitBreaker::default(),
            stats: L6RuntimeStats::default(),
            outbound: L6OutboundLedger::new(),
            outbound_links: Vec::new(),
        }
    }

    pub fn queue(&self) -> &BoundedL6ProposalQueue {
        &self.queue
    }

    pub fn outbound_stats(&self) -> L6OutboundStats {
        self.outbound.stats()
    }

    pub fn outbound_ledger(&self) -> &L6OutboundLedger {
        &self.outbound
    }

    pub(crate) fn outbound_ledger_mut(&mut self) -> &mut L6OutboundLedger {
        &mut self.outbound
    }

    /// M48.2 request id that produced one admitted out-of-process envelope.
    pub(crate) fn outbound_request_of_envelope(&self, envelope_id: u64) -> Option<u64> {
        self.outbound_links
            .iter()
            .find(|(envelope, _)| *envelope == envelope_id)
            .map(|(_, request_id)| *request_id)
    }

    /// M48.2 settled record of one request id, if the ledger still has it.
    pub(crate) fn outbound_terminal_record(
        &self,
        request_id: u64,
    ) -> Option<L6OutboundTerminalRecord> {
        self.outbound.terminal_record_of(request_id)
    }

    /// M48.2 session handshake. Only an accepted handshake binds anything.
    pub(crate) fn outbound_begin_session(
        &mut self,
        protocol_version: u16,
        model_version: u64,
        session_nonce: u64,
    ) -> L6OutboundSessionOutcome {
        self.outbound
            .begin_session(protocol_version, model_version, session_nonce)
    }

    /// M48.2 expected model version bound by the last accepted handshake.
    pub(crate) fn outbound_session_model_version(&self) -> u64 {
        self.outbound.session_model_version()
    }

    /// M48.2 read-only host health. It changes nothing.
    /// M48.4.0 active host probe. Without a bound session the host is never
    /// called and the outcome is `NotBound`. A probe changes nothing but its
    /// own counters: no pending budget, no terminal record, no envelope, no
    /// audit event, no circuit, no health state, no issuance.
    pub(crate) fn outbound_probe_host(
        &mut self,
        port: &mut dyn L6OutboundModelPort,
        now_tick: u64,
    ) -> L6OutboundPingOutcome {
        if self.outbound.session_nonce() == 0 {
            let outcome = L6OutboundPingOutcome::NotBound;
            self.outbound.record_ping(outcome);
            return outcome;
        }
        let outcome = port.ping(now_tick);
        self.outbound.record_ping(outcome);
        outcome
    }

    /// M48.5 declare the host concurrency. Clamped to
    /// `[1, L6_MAX_PENDING_REQUESTS]`, so it can only narrow issuance.
    pub(crate) fn outbound_set_host_concurrency(&mut self, concurrency: usize) -> usize {
        self.outbound.set_host_concurrency(concurrency)
    }

    pub(crate) fn outbound_host_concurrency(&self) -> Option<usize> {
        self.outbound.host_concurrency()
    }

    pub(crate) fn outbound_pending_cap(&self) -> usize {
        self.outbound.pending_cap()
    }

    /// M48.5 declare the cumulative issuance ceiling for this volatile ledger.
    pub(crate) fn outbound_set_max_issued_requests(&mut self, ceiling: u64) -> u64 {
        self.outbound.set_max_issued_requests(ceiling)
    }

    pub(crate) fn outbound_max_issued_requests(&self) -> Option<u64> {
        self.outbound.max_issued_requests()
    }

    pub(crate) fn outbound_host_health(&self) -> L6OutboundHostHealth {
        self.outbound.host_health()
    }

    fn link_outbound_envelope(&mut self, envelope_id: u64, request_id: u64) {
        if self.outbound_links.len() >= L6_MAX_ENVELOPE_LINKS {
            self.outbound_links.remove(0);
        }
        self.outbound_links.push((envelope_id, request_id));
    }

    pub(crate) fn outbound_begin_lane(&mut self) -> u64 {
        self.outbound.begin_lane()
    }

    pub(crate) fn outbound_expire(&mut self, now_tick: u64) -> u64 {
        self.outbound.expire(now_tick)
    }

    pub(crate) fn outbound_prepare_request(
        &mut self,
        now_tick: u64,
        snapshot: L6ReadOnlySnapshot,
        expected_model_version: u64,
    ) -> Result<L6OutboundRequest, L6OutboundDisposition> {
        self.outbound
            .prepare_request(now_tick, snapshot, expected_model_version)
    }

    pub(crate) fn outbound_track(&mut self, request: &L6OutboundRequest) {
        self.outbound.track(request);
    }

    /// The port refused the request. This is an attributable fault, so it
    /// drives the circuit; nothing stays outstanding.
    pub(crate) fn outbound_note_submit_fault(
        &mut self,
        now_ns: u64,
        reason: L6ModelFaultReason,
    ) -> L6CallReport {
        self.outbound.note_submit_fault();
        self.record_fault(now_ns, reason)
    }

    /// Admit one deferred response frame and, only when it is admitted, run
    /// the same content rules and queue path as the synchronous lane.
    pub(crate) fn record_outbound_response(
        &mut self,
        now_ns: u64,
        now_tick: u64,
        response: L6OutboundResponse,
    ) -> L6OutboundResponseReport {
        let admission = self.outbound.admit(now_tick, &response);
        if !admission.disposition.may_apply() {
            return L6OutboundResponseReport {
                disposition: admission.disposition,
                submitted_envelope_ids: Vec::new(),
                fault: None,
            };
        }

        if response.health == L6ModelHealth::Unavailable {
            self.outbound.note_content_fault();
            let _ = self.record_fault(now_ns, L6ModelFaultReason::AdapterUnavailable);
            return L6OutboundResponseReport {
                disposition: admission.disposition,
                submitted_envelope_ids: Vec::new(),
                fault: Some(L6ModelFaultReason::AdapterUnavailable),
            };
        }

        let valid_outcome = match response.outcome {
            L6ModelOutcome::Abstain => response.proposal_drafts.is_empty(),
            L6ModelOutcome::Proposals => !response.proposal_drafts.is_empty(),
        };
        if !valid_outcome || response.proposal_drafts.len() > BoundedL6ProposalQueue::capacity() {
            self.outbound.note_content_fault();
            let _ = self.record_fault(now_ns, L6ModelFaultReason::InvalidRequest);
            return L6OutboundResponseReport {
                disposition: admission.disposition,
                submitted_envelope_ids: Vec::new(),
                fault: Some(L6ModelFaultReason::InvalidRequest),
            };
        }

        let model_version = if admission.expected_model_version != 0 {
            admission.expected_model_version
        } else {
            response.model_version
        };

        if response.proposal_drafts.is_empty() {
            let recovered = self.circuit.on_success();
            if recovered {
                self.stats.circuit_recoveries = self.stats.circuit_recoveries.saturating_add(1);
            }
            self.stats.successful_evaluations = self.stats.successful_evaluations.saturating_add(1);
            self.stats.abstentions = self.stats.abstentions.saturating_add(1);
            return L6OutboundResponseReport {
                disposition: admission.disposition,
                submitted_envelope_ids: Vec::new(),
                fault: None,
            };
        }

        let mut submitted_envelope_ids = Vec::new();
        let mut invalid_draft = false;
        for mut draft in response.proposal_drafts {
            Self::stamp_draft_with_source(
                &mut draft,
                L6ProposalSourceCategory::OutOfProcessAdapter,
                model_version,
                admission.snapshot_fingerprint,
            );
            match self.queue.submit(now_ns, draft) {
                Ok(envelope_id) => {
                    self.link_outbound_envelope(envelope_id, admission.request_id);
                    submitted_envelope_ids.push(envelope_id);
                    self.stats.proposals_submitted =
                        self.stats.proposals_submitted.saturating_add(1);
                }
                Err(L6ProposalError::CapacityRejected) => {
                    self.stats.capacity_rejections =
                        self.stats.capacity_rejections.saturating_add(1);
                    self.stats.degradation_count = self.stats.degradation_count.saturating_add(1);
                    break;
                }
                Err(_) => {
                    self.stats.invalid_responses = self.stats.invalid_responses.saturating_add(1);
                    invalid_draft = true;
                    break;
                }
            }
        }
        if invalid_draft {
            let _ = self.record_fault(now_ns, L6ModelFaultReason::InvalidRequest);
            return L6OutboundResponseReport {
                disposition: admission.disposition,
                submitted_envelope_ids,
                fault: Some(L6ModelFaultReason::InvalidRequest),
            };
        }

        let recovered = self.circuit.on_success();
        if recovered {
            self.stats.circuit_recoveries = self.stats.circuit_recoveries.saturating_add(1);
        }
        self.stats.successful_evaluations = self.stats.successful_evaluations.saturating_add(1);

        L6OutboundResponseReport {
            disposition: admission.disposition,
            submitted_envelope_ids,
            fault: None,
        }
    }

    pub(crate) fn accept_memory_for_runtime(
        &mut self,
        envelope_id: u64,
    ) -> Result<(), L6ProposalError> {
        self.queue.accept_for_runtime(envelope_id)
    }

    pub(crate) fn hold_memory_for_runtime(
        &mut self,
        envelope_id: u64,
    ) -> Result<(), L6ProposalError> {
        self.queue.hold(envelope_id)
    }

    pub(crate) fn reject_memory_for_runtime(
        &mut self,
        envelope_id: u64,
    ) -> Result<(), L6ProposalError> {
        self.queue.reject(envelope_id)
    }

    pub(crate) fn counter_memory_for_runtime(
        &mut self,
        envelope_id: u64,
    ) -> Result<(), L6ProposalError> {
        self.queue.counter(envelope_id)
    }

    pub(crate) fn rollback_memory_for_runtime(
        &mut self,
        rollback_id: u64,
    ) -> Result<u64, L6ProposalError> {
        self.queue.rollback_by_id(rollback_id)
    }

    pub(crate) fn sweep_expired_for_runtime(&mut self, now_ns: u64) -> L6ExpiryReport {
        self.queue.sweep_expired(now_ns)
    }

    pub fn record_language_success(&mut self) {
        let recovered = self.circuit.on_success();
        if recovered {
            self.stats.circuit_recoveries = self.stats.circuit_recoveries.saturating_add(1);
        }
        self.stats.successful_evaluations = self.stats.successful_evaluations.saturating_add(1);
    }

    pub fn record_language_fault(
        &mut self,
        now_ns: u64,
        reason: L6ModelFaultReason,
    ) -> L6CallReport {
        self.record_fault(now_ns, reason)
    }

    pub fn submit_language_draft(
        &mut self,
        now_ns: u64,
        model_version: u64,
        snapshot_fingerprint: u64,
        mut draft: L6ProposalDraft,
    ) -> Result<u64, L6ProposalError> {
        // Language provenance is authority for the source category. Runtime
        // still overwrites version/model/snapshot fields that adapters must not
        // control.
        draft.prompt_version = L6_PROMPT_VERSION;
        draft.model_version = model_version;
        draft.input_snapshot_fingerprint = snapshot_fingerprint;
        self.queue.submit(now_ns, draft)
    }

    pub fn circuit_state(&self) -> L6CircuitState {
        self.circuit.state
    }

    pub fn stats(&self) -> L6RuntimeStats {
        self.stats
    }

    pub fn prepare_call(&mut self, now_ns: u64) -> Option<L6CallBudget> {
        self.queue.sweep_expired(now_ns);
        self.stats.l6_ticks = self.stats.l6_ticks.saturating_add(1);
        match self.circuit.before_call(now_ns) {
            L6CallDecision::OpenSkip => {
                self.stats.open_circuit_skips = self.stats.open_circuit_skips.saturating_add(1);
                self.stats.degradation_count = self.stats.degradation_count.saturating_add(1);
                None
            }
            L6CallDecision::Call => {
                if self.circuit.state == L6CircuitState::HalfOpen {
                    self.stats.half_open_probes = self.stats.half_open_probes.saturating_add(1);
                }
                self.stats.evaluations = self.stats.evaluations.saturating_add(1);
                let l6_tick = self.stats.l6_ticks;
                Some(L6CallBudget {
                    l6_tick,
                    logical_deadline_tick: l6_tick.saturating_add(L6_LOGICAL_CALL_BUDGET_TICKS),
                    logical_budget_ticks: L6_LOGICAL_CALL_BUDGET_TICKS,
                })
            }
        }
    }

    pub fn record_open_skip_report(&self) -> L6CallReport {
        L6CallReport {
            decision: L6CallDecision::OpenSkip,
            posture: L6DegradationPosture::ContinueDeterministic,
            submitted_envelope_ids: Vec::new(),
        }
    }

    pub fn record_response(
        &mut self,
        now_ns: u64,
        model_version: u64,
        request: &L6ModelRequest,
        response: Result<L6ModelResponse, L6ModelFaultReason>,
    ) -> L6CallReport {
        match response {
            Ok(response) => {
                if let Some(report) = self.validate_response(now_ns, request, &response) {
                    return report;
                }

                if response.proposal_drafts.is_empty() {
                    let recovered = self.circuit.on_success();
                    if recovered {
                        self.stats.circuit_recoveries =
                            self.stats.circuit_recoveries.saturating_add(1);
                    }
                    self.stats.successful_evaluations =
                        self.stats.successful_evaluations.saturating_add(1);
                    self.stats.abstentions = self.stats.abstentions.saturating_add(1);
                    return L6CallReport {
                        decision: L6CallDecision::Call,
                        posture: L6DegradationPosture::Abstain,
                        submitted_envelope_ids: Vec::new(),
                    };
                }

                let mut submitted_envelope_ids = Vec::new();
                let mut invalid_draft = false;
                for mut draft in response.proposal_drafts {
                    Self::stamp_draft(&mut draft, model_version, request);
                    match self.queue.submit(now_ns, draft) {
                        Ok(envelope_id) => {
                            submitted_envelope_ids.push(envelope_id);
                            self.stats.proposals_submitted =
                                self.stats.proposals_submitted.saturating_add(1);
                        }
                        Err(L6ProposalError::CapacityRejected) => {
                            self.stats.capacity_rejections =
                                self.stats.capacity_rejections.saturating_add(1);
                            self.stats.degradation_count =
                                self.stats.degradation_count.saturating_add(1);
                            break;
                        }
                        Err(_) => {
                            self.stats.invalid_responses =
                                self.stats.invalid_responses.saturating_add(1);
                            invalid_draft = true;
                            break;
                        }
                    }
                }
                if invalid_draft {
                    return self.record_fault(now_ns, L6ModelFaultReason::InvalidRequest);
                }

                let recovered = self.circuit.on_success();
                if recovered {
                    self.stats.circuit_recoveries = self.stats.circuit_recoveries.saturating_add(1);
                }
                self.stats.successful_evaluations =
                    self.stats.successful_evaluations.saturating_add(1);

                L6CallReport {
                    decision: L6CallDecision::Call,
                    posture: L6DegradationPosture::ContinueDeterministic,
                    submitted_envelope_ids,
                }
            }
            Err(reason) => self.record_fault(now_ns, reason),
        }
    }

    fn validate_response(
        &mut self,
        now_ns: u64,
        request: &L6ModelRequest,
        response: &L6ModelResponse,
    ) -> Option<L6CallReport> {
        if response.health == L6ModelHealth::Unavailable {
            return Some(self.record_fault(now_ns, L6ModelFaultReason::AdapterUnavailable));
        }

        let valid_outcome = match response.outcome {
            crate::l6_model::L6ModelOutcome::Abstain => response.proposal_drafts.is_empty(),
            crate::l6_model::L6ModelOutcome::Proposals => !response.proposal_drafts.is_empty(),
        };
        let valid = response.protocol_version == L6_PROTOCOL_VERSION
            && response.snapshot_fingerprint == request.snapshot_fingerprint()
            && response.proposal_drafts.len() <= BoundedL6ProposalQueue::capacity()
            && valid_outcome;
        if valid {
            return None;
        }
        Some(self.record_fault(now_ns, L6ModelFaultReason::InvalidRequest))
    }

    fn record_fault(&mut self, now_ns: u64, reason: L6ModelFaultReason) -> L6CallReport {
        let opened = self.circuit.on_failure(now_ns);
        if opened {
            self.stats.circuit_openings = self.stats.circuit_openings.saturating_add(1);
        }
        self.stats.degradation_count = self.stats.degradation_count.saturating_add(1);
        match reason {
            L6ModelFaultReason::AdapterUnavailable => {
                self.stats.adapter_unavailable = self.stats.adapter_unavailable.saturating_add(1)
            }
            L6ModelFaultReason::ProtocolUnsupported => {
                self.stats.protocol_unsupported = self.stats.protocol_unsupported.saturating_add(1)
            }
            L6ModelFaultReason::InvalidRequest => {
                self.stats.invalid_requests = self.stats.invalid_requests.saturating_add(1)
            }
            L6ModelFaultReason::SnapshotExpired => {
                self.stats.snapshot_expired = self.stats.snapshot_expired.saturating_add(1)
            }
            L6ModelFaultReason::BudgetExhausted => {
                self.stats.budget_exhausted = self.stats.budget_exhausted.saturating_add(1)
            }
            L6ModelFaultReason::InternalFault => {
                self.stats.internal_faults = self.stats.internal_faults.saturating_add(1)
            }
            L6ModelFaultReason::Timeout => {
                self.stats.timeouts = self.stats.timeouts.saturating_add(1)
            }
        }
        L6CallReport {
            decision: L6CallDecision::Call,
            posture: L6DegradationPosture::ContinueDeterministic,
            submitted_envelope_ids: Vec::new(),
        }
    }

    fn stamp_draft(draft: &mut L6ProposalDraft, model_version: u64, request: &L6ModelRequest) {
        Self::stamp_draft_with_source(
            draft,
            L6ProposalSourceCategory::ScriptedAdapter,
            model_version,
            request.snapshot_fingerprint(),
        );
    }

    fn stamp_draft_with_source(
        draft: &mut L6ProposalDraft,
        source: L6ProposalSourceCategory,
        model_version: u64,
        input_snapshot_fingerprint: u64,
    ) {
        draft.source = source;
        draft.prompt_version = L6_PROMPT_VERSION;
        draft.model_version = model_version;
        draft.input_snapshot_fingerprint = input_snapshot_fingerprint;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_model::{L6ModelOutcome, L6ReadOnlySnapshot};
    use crate::l6_proposal::{
        L6ProposalPayload, L6ProposalScope, L6_ABSTAIN_NO_EVIDENCE, L6_MAX_PROPOSAL_TTL_NS,
    };
    use crate::other_model::OtherModel;
    use crate::runtime::Runtime;
    use crate::self_model::SelfModel;
    use crate::social_mirror::SocialMirrorModel;

    fn request_at(now_ns: u64) -> L6ModelRequest {
        let runtime_snapshot = Runtime::new(1, 2, 3).snapshot();
        let snapshot = L6ReadOnlySnapshot::new(
            now_ns,
            runtime_snapshot,
            SelfModel::new().snapshot(),
            OtherModel::new().snapshot(),
            SocialMirrorModel::new().snapshot(),
        );
        L6ModelRequest::new(snapshot, 2, L6_LOGICAL_CALL_BUDGET_TICKS)
    }

    fn abstain_response(request: &L6ModelRequest) -> L6ModelResponse {
        L6ModelResponse {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: 1,
            health: L6ModelHealth::Healthy,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Abstain,
            proposal_drafts: Vec::new(),
        }
    }

    fn proposal_draft() -> L6ProposalDraft {
        L6ProposalDraft {
            source: L6ProposalSourceCategory::ReplayAdapter,
            prompt_version: 99,
            model_version: 99,
            input_snapshot_fingerprint: 0,
            evidence_refs: vec![10],
            parent_event_id: 0,
            confidence_bp: 7_000,
            scope: L6ProposalScope::CurrentTick,
            ttl_ns: L6_MAX_PROPOSAL_TTL_NS,
            payload: L6ProposalPayload::Abstain {
                reason_code: L6_ABSTAIN_NO_EVIDENCE,
            },
        }
    }

    #[test]
    fn circuit_opens_after_three_logical_failures_and_allows_one_half_open_probe() {
        let mut coordinator = L6RuntimeCoordinator::new();
        let request = request_at(0);
        for _ in 0..L6_CIRCUIT_FAILURE_THRESHOLD {
            let budget = coordinator.prepare_call(0).expect("closed circuit calls");
            assert_eq!(budget.logical_budget_ticks, L6_LOGICAL_CALL_BUDGET_TICKS);
            coordinator.record_response(0, 1, &request, Err(L6ModelFaultReason::Timeout));
        }
        assert_eq!(coordinator.circuit_state(), L6CircuitState::Open);
        assert_eq!(coordinator.stats().circuit_openings, 1);
        assert!(coordinator.prepare_call(100).is_none());
        assert_eq!(coordinator.stats().open_circuit_skips, 1);

        assert!(coordinator.prepare_call(L6_CIRCUIT_COOLDOWN_NS).is_some());
        assert_eq!(coordinator.circuit_state(), L6CircuitState::HalfOpen);
        assert_eq!(coordinator.stats().half_open_probes, 1);
        let report = coordinator.record_response(
            L6_CIRCUIT_COOLDOWN_NS,
            1,
            &request,
            Ok(abstain_response(&request)),
        );
        assert_eq!(report.posture, L6DegradationPosture::Abstain);
        assert_eq!(coordinator.circuit_state(), L6CircuitState::Closed);
        assert_eq!(coordinator.stats().circuit_recoveries, 1);
    }

    #[test]
    fn invalid_proposal_drafts_are_faults_and_can_open_the_circuit() {
        let mut coordinator = L6RuntimeCoordinator::new();
        let request = request_at(0);
        let mut invalid_draft = proposal_draft();
        invalid_draft.ttl_ns = 0;
        for now_ns in 0..3u64 {
            coordinator.prepare_call(now_ns).expect("call budget");
            let response = L6ModelResponse {
                protocol_version: L6_PROTOCOL_VERSION,
                model_version: 1,
                health: L6ModelHealth::Healthy,
                snapshot_fingerprint: request.snapshot_fingerprint(),
                outcome: L6ModelOutcome::Proposals,
                proposal_drafts: vec![invalid_draft.clone()],
            };
            coordinator.record_response(now_ns, 1, &request, Ok(response));
        }
        assert_eq!(coordinator.stats().invalid_responses, 3);
        assert_eq!(coordinator.stats().invalid_requests, 3);
        assert_eq!(coordinator.circuit_state(), L6CircuitState::Open);
        assert_eq!(coordinator.stats().invalid_responses, 3);
        assert_eq!(coordinator.stats().invalid_requests, 3);
        assert!(coordinator.queue().is_empty());
    }

    #[test]
    fn unavailable_health_in_an_ok_response_is_an_adapter_fault() {
        let mut coordinator = L6RuntimeCoordinator::new();
        let request = request_at(0);
        coordinator.prepare_call(0).expect("call budget");
        let response = L6ModelResponse::abstain(&request, 1, L6ModelHealth::Unavailable);
        let report = coordinator.record_response(0, 1, &request, Ok(response));

        assert_eq!(report.posture, L6DegradationPosture::ContinueDeterministic);
        assert_eq!(coordinator.stats().adapter_unavailable, 1);
        assert_eq!(coordinator.stats().invalid_requests, 0);
        assert_eq!(coordinator.stats().abstentions, 0);
        assert!(coordinator.queue().is_empty());
        assert_eq!(coordinator.circuit_state(), L6CircuitState::Closed);
    }

    #[test]
    fn full_candidate_capacity_is_reported_as_deterministic_degradation() {
        let mut coordinator = L6RuntimeCoordinator::new();
        let request = request_at(0);
        coordinator.prepare_call(0).expect("call budget");
        let first_response = L6ModelResponse {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: 1,
            health: L6ModelHealth::Healthy,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Proposals,
            proposal_drafts: vec![proposal_draft(); BoundedL6ProposalQueue::capacity()],
        };
        let first_report = coordinator.record_response(0, 1, &request, Ok(first_response));
        assert_eq!(
            first_report.submitted_envelope_ids.len(),
            BoundedL6ProposalQueue::capacity()
        );

        coordinator.prepare_call(1).expect("call budget");
        let second_response = L6ModelResponse {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: 1,
            health: L6ModelHealth::Healthy,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Proposals,
            proposal_drafts: vec![proposal_draft()],
        };
        coordinator.record_response(1, 1, &request, Ok(second_response));
        assert_eq!(
            coordinator.queue().active_len(),
            BoundedL6ProposalQueue::capacity()
        );
        assert_eq!(coordinator.stats().proposals_submitted, 32);
        assert_eq!(coordinator.stats().capacity_rejections, 1);
        assert_eq!(coordinator.stats().degradation_count, 1);
        assert_eq!(coordinator.circuit_state(), L6CircuitState::Closed);
    }

    #[test]
    fn runtime_overwrites_controlled_draft_fields_before_queueing() {
        let mut coordinator = L6RuntimeCoordinator::new();
        let request = request_at(100);
        let budget = coordinator.prepare_call(100).expect("call budget");
        let response = L6ModelResponse {
            protocol_version: L6_PROTOCOL_VERSION,
            model_version: 1,
            health: L6ModelHealth::Healthy,
            snapshot_fingerprint: request.snapshot_fingerprint(),
            outcome: L6ModelOutcome::Proposals,
            proposal_drafts: vec![proposal_draft()],
        };
        let report = coordinator.record_response(100, 7, &request, Ok(response));
        assert_eq!(report.submitted_envelope_ids, vec![1]);
        let envelope = coordinator.queue().get(1).expect("envelope");
        assert_eq!(envelope.source, L6ProposalSourceCategory::ScriptedAdapter);
        assert_eq!(envelope.prompt_version, L6_PROMPT_VERSION);
        assert_eq!(envelope.model_version, 7);
        assert_eq!(
            envelope.input_snapshot_fingerprint,
            request.snapshot_fingerprint()
        );
        assert_eq!(coordinator.stats().proposals_submitted, 1);
        let _ = budget;
    }
}
