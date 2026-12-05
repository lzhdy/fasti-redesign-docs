//! Out-of-process L6 request/response protocol (M48.1).
//!
//! M40 froze a synchronous in-process contract: ask, and the answer is
//! available in the same call. That contract stays untouched. This module
//! defines the separate, deferred contract that an out-of-process model must
//! obey before any real model can be attached:
//!
//! - every request carries a unique id, the snapshot fingerprint it was built
//!   from, the model version it expects and a logical validity window;
//! - a response must name the original request id, repeat the original
//!   fingerprint and report the expected model version;
//! - a response that arrives after the window, or repeats an already settled
//!   request, or names an unknown request, or mismatches fingerprint/model
//!   version/protocol version, changes nothing at all;
//! - the ledger that decides all of this is bounded and volatile.
//!
//! Nothing here blocks, waits, spawns, opens a connection or touches stable
//! state. Time is logical tick count only. The core never owns an
//! out-of-process handle: the caller injects a port per lane invocation.

use std::collections::VecDeque;

use crate::l6_model::{
    L6ModelFaultReason, L6ModelHealth, L6ModelOutcome, L6ModelStatus, L6ReadOnlySnapshot,
    L6_PLACEHOLDER_MODEL_VERSION,
};
use crate::l6_proposal::L6ProposalDraft;

/// Wire contract version of this deferred protocol. It is deliberately
/// distinct from the synchronous `L6_PROTOCOL_VERSION`.
pub const L6_OUTBOUND_PROTOCOL_VERSION: u16 = 1;

/// Upper bound on requests that may be outstanding at the same time.
pub const L6_MAX_PENDING_REQUESTS: usize = 2;

/// Upper bound on settled request records kept for duplicate detection.
pub const L6_MAX_TERMINAL_RECORDS: usize = 16;

/// Logical validity window, counted in deferred-lane ticks. A request issued
/// on lane tick `T` may be answered up to and including tick `T + 2`.
pub const L6_OUTBOUND_WINDOW_TICKS: u64 = 2;

/// M48.2 upper bound of the coordinator-side envelope-to-request link table.
/// It mirrors the proposal queue capacity and is volatile like the ledger.
pub const L6_MAX_ENVELOPE_LINKS: usize = 32;

/// Default session nonce. A host process must supply its own value so that
/// request ids from two processes cannot collide.
pub const L6_OUTBOUND_DEFAULT_SESSION_NONCE: u64 = 0;

const SEQUENCE_MASK: u64 = 0x0000_0000_ffff_ffff;

/// Closed set of admission outcomes. Only `Admitted` may be followed by any
/// state change; every other value is a pure observation.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6OutboundDisposition {
    /// Correlated, inside the window, versions agree. Content validation and
    /// queueing may follow. It does not mean a candidate was queued.
    Admitted = 0,
    /// The request passed its logical validity window before this response.
    Expired = 1,
    /// The response names a request id this ledger never issued.
    UnknownRequest = 2,
    /// The response repeats a fingerprint that differs from the original.
    FingerprintMismatch = 3,
    /// The response reports a model version other than the expected one.
    ModelVersionMismatch = 4,
    /// The response frame declares an unsupported protocol version.
    ProtocolUnsupported = 5,
    /// The request was already settled; this response is a repeat.
    DuplicateIgnored = 6,
    /// The ledger refused to prepare a new request because it is full.
    CapacityRejected = 7,
}

impl L6OutboundDisposition {
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// The single invariant of this module: only an admitted response may be
    /// allowed to change anything.
    pub const fn may_apply(self) -> bool {
        matches!(self, Self::Admitted)
    }
}

/// Read-only counters. They are observability only and never feed a decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct L6OutboundStats {
    pub lane_ticks: u64,
    pub issued_requests: u64,
    pub admitted_responses: u64,
    pub expired_requests: u64,
    pub duplicate_responses: u64,
    pub unknown_responses: u64,
    pub fingerprint_mismatches: u64,
    pub model_version_mismatches: u64,
    pub protocol_unsupported_responses: u64,
    pub capacity_rejections: u64,
    pub submit_faults: u64,
    pub content_faults: u64,
    /// M48.2 handshakes that bound a nonce and an expected model version.
    pub session_accepts: u64,
    /// M48.2 handshakes refused. Observation only: nothing was bound.
    pub session_rejections: u64,
    /// M48.4.0 probes that actually reached the host. Observation only.
    pub pings_issued: u64,
    /// M48.4.0 probes the host answered.
    pub pings_answered: u64,
    /// M48.4.0 probes the host refused. This never drives the circuit.
    pub pings_refused: u64,
    /// M48.4.0 probes the host left unanswered.
    pub pings_unanswered: u64,
    /// M48.4.0 probes against a port that does not implement probing.
    pub pings_unsupported: u64,
    /// M48.4.0 probe attempts refused locally because no session is bound.
    pub pings_not_bound: u64,
    /// M48.5 issuances refused because the declared request ceiling was
    /// reached. Observation only: nothing was created and nothing was
    /// submitted, so no decision changed and nothing was retried.
    pub budget_rejections: u64,
}

/// M48.2 outcome of one session handshake. Only `Accepted` binds anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6OutboundSessionOutcome {
    /// Bound the nonce and the expected model version.
    Accepted = 0,
    /// The host declared an unsupported protocol version.
    ProtocolUnsupported = 1,
    /// The host offered nonce `0`, which cannot scope request ids.
    NonceRejected = 2,
    /// The host offered model version `0`, which cannot be verified.
    ModelVersionRejected = 3,
    /// Requests are still outstanding, so the session cannot be replaced.
    SessionBusy = 4,
}

impl L6OutboundSessionOutcome {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn may_bind(self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// M48.2 read-only view of the out-of-process host, derived from counters.
///
/// It never drives the circuit, never changes a decision and never changes
/// what is issued. Precedence is fixed and documented in the work order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6OutboundHostHealth {
    /// Nothing was ever issued and no submission was ever attempted.
    NeverIssued = 0,
    /// The host refused submissions and never admitted a response.
    Refusing = 1,
    /// Requests expired without a single admitted response.
    Unresponsive = 2,
    /// Something is outstanding and no response was admitted yet.
    Awaiting = 3,
    /// Something worked and something failed.
    Degraded = 4,
    /// Admitted responses, no faults, no expirations.
    Healthy = 5,
}

impl L6OutboundHostHealth {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

/// M48.4.0 closed outcome of one active host probe.
///
/// A probe only answers "does the host process answer right now". It grants
/// nothing, revokes nothing, drives no circuit, changes no decision and
/// changes nothing that is issued. The values are fixed and ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L6OutboundPingOutcome {
    /// The host answered the probe.
    Answered = 0,
    /// The host explicitly refused the probe.
    Refused = 1,
    /// The host did not answer. A host implementation must bound its own wait.
    Unanswered = 2,
    /// The port does not implement probing (trait default).
    Unsupported = 3,
    /// No session is bound, so the probe was never sent to the host.
    NotBound = 4,
}

impl L6OutboundPingOutcome {
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// Whether the probe was actually handed to the host.
    pub const fn reached_host(self) -> bool {
        !matches!(self, Self::NotBound)
    }

    /// The closed set has exactly five values; anything else is unknown.
    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Answered),
            1 => Some(Self::Refused),
            2 => Some(Self::Unanswered),
            3 => Some(Self::Unsupported),
            4 => Some(Self::NotBound),
            _ => None,
        }
    }
}

/// One prepared request handed to the out-of-process side.
#[derive(Clone, Debug, PartialEq)]
pub struct L6OutboundRequest {
    pub protocol_version: u16,
    pub request_id: u64,
    pub snapshot: L6ReadOnlySnapshot,
    pub snapshot_fingerprint: u64,
    pub issued_tick: u64,
    pub deadline_tick: u64,
    /// `0` means "not applicable": the version is then not checked.
    pub expected_model_version: u64,
}

/// One response frame returned by the out-of-process side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6OutboundResponse {
    pub protocol_version: u16,
    pub request_id: u64,
    pub snapshot_fingerprint: u64,
    pub model_version: u64,
    pub health: L6ModelHealth,
    pub outcome: L6ModelOutcome,
    pub proposal_drafts: Vec<L6ProposalDraft>,
}

impl L6OutboundResponse {
    pub fn abstain(request: &L6OutboundRequest, model_version: u64, health: L6ModelHealth) -> Self {
        Self {
            protocol_version: request.protocol_version,
            request_id: request.request_id,
            snapshot_fingerprint: request.snapshot_fingerprint,
            model_version,
            health,
            outcome: L6ModelOutcome::Abstain,
            proposal_drafts: Vec::new(),
        }
    }

    pub fn proposals(
        request: &L6OutboundRequest,
        model_version: u64,
        health: L6ModelHealth,
        proposal_drafts: Vec<L6ProposalDraft>,
    ) -> Self {
        Self {
            protocol_version: request.protocol_version,
            request_id: request.request_id,
            snapshot_fingerprint: request.snapshot_fingerprint,
            model_version,
            health,
            outcome: L6ModelOutcome::Proposals,
            proposal_drafts,
        }
    }
}

/// Result of admitting one response frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L6OutboundAdmission {
    pub disposition: L6OutboundDisposition,
    pub request_id: u64,
    /// Original fingerprint of the correlated request; `0` when the response
    /// could not be correlated at all.
    pub snapshot_fingerprint: u64,
    /// Expected model version recorded at issue time; `0` when unknown.
    pub expected_model_version: u64,
}

/// Outcome of handing one response frame to the coordinator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L6OutboundResponseReport {
    pub disposition: L6OutboundDisposition,
    pub submitted_envelope_ids: Vec<u64>,
    /// Set only when an admitted response failed content validation.
    pub fault: Option<L6ModelFaultReason>,
}

/// One deferred-lane invocation report. Pure observability.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct L6OutboundLaneReport {
    pub lane_tick: u64,
    pub expired_requests: u64,
    pub admitted_responses: u64,
    pub dropped_responses: u64,
    pub submitted_envelope_ids: Vec<u64>,
    pub issued_request_id: Option<u64>,
    pub submit_fault: Option<L6ModelFaultReason>,
}

/// The port an out-of-process host implements.
///
/// Both `submit` and `poll` must return immediately using logical state only.
/// Neither may wait on a wall clock, mutate runtime-owned state, or reach
/// stable storage.
pub trait L6OutboundModelPort {
    fn protocol_version(&self) -> u16;
    fn model_version(&self) -> u64;
    fn status(&self) -> L6ModelStatus;

    fn is_placeholder(&self) -> bool {
        false
    }

    /// Hand one prepared request to the out-of-process side.
    fn submit(&mut self, request: &L6OutboundRequest) -> Result<(), L6ModelFaultReason>;

    /// Drain every response that has already arrived.
    fn poll(&mut self, now_tick: u64) -> Vec<L6OutboundResponse>;

    /// M48.4.0 active host probe. It must return immediately: a host that
    /// needs a round trip must bound its own wait and report `Unanswered`.
    /// Only the logical tick is passed, never a wall clock. The default
    /// implementation reports that probing is not implemented.
    fn ping(&mut self, _now_tick: u64) -> L6OutboundPingOutcome {
        L6OutboundPingOutcome::Unsupported
    }
}

/// The default lane: no model is attached, so nothing is issued and nothing
/// is ever answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceholderL6OutboundPort;

impl PlaceholderL6OutboundPort {
    pub const fn new() -> Self {
        Self
    }
}

impl L6OutboundModelPort for PlaceholderL6OutboundPort {
    fn protocol_version(&self) -> u16 {
        L6_OUTBOUND_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        L6_PLACEHOLDER_MODEL_VERSION
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_OUTBOUND_PROTOCOL_VERSION,
            model_version: L6_PLACEHOLDER_MODEL_VERSION,
            health: L6ModelHealth::Unavailable,
            fault_reason: Some(L6ModelFaultReason::AdapterUnavailable),
        }
    }

    fn is_placeholder(&self) -> bool {
        true
    }

    fn submit(&mut self, request: &L6OutboundRequest) -> Result<(), L6ModelFaultReason> {
        if request.protocol_version != L6_OUTBOUND_PROTOCOL_VERSION {
            return Err(L6ModelFaultReason::ProtocolUnsupported);
        }
        if request.snapshot.snapshot_schema_version != crate::l6_model::L6_SNAPSHOT_SCHEMA_VERSION {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        Err(L6ModelFaultReason::AdapterUnavailable)
    }

    fn poll(&mut self, _now_tick: u64) -> Vec<L6OutboundResponse> {
        Vec::new()
    }
}

/// Deterministic replay port: responses are released on scripted lane ticks.
///
/// It never waits and never performs external work. It is the fixture that
/// lets the protocol be exercised without any real model.
#[derive(Clone, Debug)]
pub struct ScriptedL6OutboundPort {
    model_version: u64,
    script: VecDeque<(u64, L6OutboundResponse)>,
    submit_fault: Option<L6ModelFaultReason>,
    submitted: VecDeque<L6OutboundRequest>,
}

impl ScriptedL6OutboundPort {
    pub fn new(model_version: u64, script: VecDeque<(u64, L6OutboundResponse)>) -> Self {
        Self {
            model_version: model_version.max(1),
            script,
            submit_fault: None,
            submitted: VecDeque::new(),
        }
    }

    pub fn scripted(script: Vec<(u64, L6OutboundResponse)>) -> Self {
        Self::new(1, VecDeque::from(script))
    }

    /// Accepts every request and never answers: the crashed-host fixture.
    pub fn silent(model_version: u64) -> Self {
        Self::new(model_version, VecDeque::new())
    }

    /// Refuses every request with the given immediate fault.
    pub fn failing(model_version: u64, reason: L6ModelFaultReason) -> Self {
        let mut port = Self::new(model_version, VecDeque::new());
        port.submit_fault = Some(reason);
        port
    }

    /// Requests this port accepted, oldest first, bounded by the terminal
    /// record bound.
    pub fn submitted(&self) -> Vec<L6OutboundRequest> {
        self.submitted.iter().cloned().collect()
    }
}

impl L6OutboundModelPort for ScriptedL6OutboundPort {
    fn protocol_version(&self) -> u16 {
        L6_OUTBOUND_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        self.model_version
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_OUTBOUND_PROTOCOL_VERSION,
            model_version: self.model_version,
            health: L6ModelHealth::Degraded,
            fault_reason: None,
        }
    }

    fn submit(&mut self, request: &L6OutboundRequest) -> Result<(), L6ModelFaultReason> {
        if let Some(reason) = self.submit_fault {
            return Err(reason);
        }
        if request.protocol_version != L6_OUTBOUND_PROTOCOL_VERSION {
            return Err(L6ModelFaultReason::ProtocolUnsupported);
        }
        if request.snapshot.snapshot_schema_version != crate::l6_model::L6_SNAPSHOT_SCHEMA_VERSION {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        if self.submitted.len() >= L6_MAX_TERMINAL_RECORDS {
            self.submitted.pop_front();
        }
        self.submitted.push_back(request.clone());
        Ok(())
    }

    fn poll(&mut self, now_tick: u64) -> Vec<L6OutboundResponse> {
        let mut ready = Vec::new();
        while let Some((release_tick, _)) = self.script.front() {
            if *release_tick > now_tick {
                break;
            }
            let (_, response) = self.script.pop_front().expect("scripted entry");
            ready.push(response);
        }
        ready
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingRequest {
    request_id: u64,
    snapshot_fingerprint: u64,
    issued_tick: u64,
    deadline_tick: u64,
    expected_model_version: u64,
}

/// M48.2: one settled request as the ledger still remembers it. The issued
/// fingerprint is what makes an out-of-process candidate verifiable later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L6OutboundTerminalRecord {
    pub request_id: u64,
    pub disposition: L6OutboundDisposition,
    pub snapshot_fingerprint: u64,
    pub expected_model_version: u64,
}

/// Bounded, volatile correlation ledger.
///
/// It owns no stable state, no queue, no circuit and no audit ring. Its only
/// authority is to decide whether a response frame may be applied at all.
#[derive(Clone, Debug)]
pub struct L6OutboundLedger {
    session_nonce: u64,
    /// M48.2 expected model version bound by a handshake; `0` means unbound.
    session_model_version: u64,
    /// M48.5 concurrency the host declared, clamped to
    /// `[1, L6_MAX_PENDING_REQUESTS]`. `None` means undeclared, which keeps
    /// the frozen M48.1 behaviour. A declaration can only narrow issuance,
    /// never widen it.
    host_concurrency: Option<usize>,
    /// M48.5 ceiling on cumulative issued requests for this volatile ledger.
    /// `None` means undeclared, which keeps the frozen M48.1 behaviour.
    max_issued_requests: Option<u64>,
    next_sequence: u64,
    lane_tick: u64,
    pending: Vec<PendingRequest>,
    terminal: VecDeque<L6OutboundTerminalRecord>,
    stats: L6OutboundStats,
}

impl Default for L6OutboundLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl L6OutboundLedger {
    pub fn new() -> Self {
        Self::with_session_nonce(L6_OUTBOUND_DEFAULT_SESSION_NONCE)
    }

    pub fn with_session_nonce(session_nonce: u64) -> Self {
        Self {
            session_nonce,
            session_model_version: 0,
            host_concurrency: None,
            max_issued_requests: None,
            next_sequence: 0,
            lane_tick: 0,
            pending: Vec::new(),
            terminal: VecDeque::new(),
            stats: L6OutboundStats::default(),
        }
    }

    /// M48.5 declare how many requests the host can serve at once. The value
    /// is clamped to `[1, L6_MAX_PENDING_REQUESTS]`, so a declaration can only
    /// narrow issuance and can never widen it past the frozen M48.1 bound.
    /// A host that serves one request at a time must declare `1`.
    pub fn set_host_concurrency(&mut self, concurrency: usize) -> usize {
        let clamped = concurrency.clamp(1, L6_MAX_PENDING_REQUESTS);
        self.host_concurrency = Some(clamped);
        clamped
    }

    /// M48.5 what the host declared, or `None` when nothing was declared.
    pub fn host_concurrency(&self) -> Option<usize> {
        self.host_concurrency
    }

    /// M48.5 effective pending bound: the frozen constant unless the host
    /// declared a smaller concurrency.
    pub fn pending_cap(&self) -> usize {
        match self.host_concurrency {
            Some(declared) => declared.min(L6_MAX_PENDING_REQUESTS),
            None => L6_MAX_PENDING_REQUESTS,
        }
    }

    /// M48.5 declare a ceiling on cumulative issued requests for this volatile
    /// ledger. `0` is a valid ceiling and stops issuance immediately. Because
    /// the ledger is volatile, this is a per-process session budget; a long
    /// range budget belongs to the host, which is the only side that knows
    /// what a request costs.
    pub fn set_max_issued_requests(&mut self, ceiling: u64) -> u64 {
        self.max_issued_requests = Some(ceiling);
        ceiling
    }

    /// M48.5 the declared ceiling, or `None` when nothing was declared.
    pub fn max_issued_requests(&self) -> Option<u64> {
        self.max_issued_requests
    }

    pub fn session_nonce(&self) -> u64 {
        self.session_nonce
    }

    /// M48.2 expected model version bound by the last accepted handshake.
    /// `0` means "not bound": issuance then falls back to the port's own
    /// declared version, which is the M48.1 behaviour.
    pub fn session_model_version(&self) -> u64 {
        self.session_model_version
    }

    pub fn set_session_nonce(&mut self, session_nonce: u64) {
        self.session_nonce = session_nonce;
    }

    /// M48.2 handshake. Fixed order: protocol version, nonce, model version,
    /// outstanding requests. Only `Accepted` binds anything; every refusal is
    /// an observation and leaves nonce, sequence, pending and terminal
    /// records untouched. The sequence is never reset.
    pub fn begin_session(
        &mut self,
        protocol_version: u16,
        model_version: u64,
        session_nonce: u64,
    ) -> L6OutboundSessionOutcome {
        let outcome = if protocol_version != L6_OUTBOUND_PROTOCOL_VERSION {
            L6OutboundSessionOutcome::ProtocolUnsupported
        } else if session_nonce == 0 {
            L6OutboundSessionOutcome::NonceRejected
        } else if model_version == 0 {
            L6OutboundSessionOutcome::ModelVersionRejected
        } else if !self.pending.is_empty() {
            L6OutboundSessionOutcome::SessionBusy
        } else {
            L6OutboundSessionOutcome::Accepted
        };
        if outcome.may_bind() {
            self.session_nonce = session_nonce;
            self.session_model_version = model_version;
            self.stats.session_accepts = self.stats.session_accepts.saturating_add(1);
        } else {
            self.stats.session_rejections = self.stats.session_rejections.saturating_add(1);
        }
        outcome
    }

    /// M48.2 read-only host health, derived from counters and the outstanding
    /// set. Calling it changes nothing.
    /// M48.4.0 record one probe outcome. Only the probe counters move: the
    /// pending set, the terminal ring, the sequence, the nonce, the expected
    /// model version and every other counter stay exactly as they were.
    pub fn record_ping(&mut self, outcome: L6OutboundPingOutcome) {
        if outcome.reached_host() {
            self.stats.pings_issued = self.stats.pings_issued.saturating_add(1);
        }
        match outcome {
            L6OutboundPingOutcome::Answered => {
                self.stats.pings_answered = self.stats.pings_answered.saturating_add(1)
            }
            L6OutboundPingOutcome::Refused => {
                self.stats.pings_refused = self.stats.pings_refused.saturating_add(1)
            }
            L6OutboundPingOutcome::Unanswered => {
                self.stats.pings_unanswered = self.stats.pings_unanswered.saturating_add(1)
            }
            L6OutboundPingOutcome::Unsupported => {
                self.stats.pings_unsupported = self.stats.pings_unsupported.saturating_add(1)
            }
            L6OutboundPingOutcome::NotBound => {
                self.stats.pings_not_bound = self.stats.pings_not_bound.saturating_add(1)
            }
        }
    }

    pub fn host_health(&self) -> L6OutboundHostHealth {
        let stats = self.stats;
        // M48.2 §9.1: a host that refuses every submission never reaches
        // `issued_requests`, so "nothing was ever issued" alone would hide it.
        // NeverIssued therefore also requires that no submission was attempted.
        if stats.issued_requests == 0 && stats.submit_faults == 0 {
            L6OutboundHostHealth::NeverIssued
        } else if stats.submit_faults > 0 && stats.admitted_responses == 0 {
            L6OutboundHostHealth::Refusing
        } else if stats.expired_requests > 0 && stats.admitted_responses == 0 {
            L6OutboundHostHealth::Unresponsive
        } else if !self.pending.is_empty() && stats.admitted_responses == 0 {
            L6OutboundHostHealth::Awaiting
        } else if stats.content_faults > 0 || stats.expired_requests > 0 || stats.submit_faults > 0
        {
            L6OutboundHostHealth::Degraded
        } else {
            L6OutboundHostHealth::Healthy
        }
    }

    pub fn stats(&self) -> L6OutboundStats {
        self.stats
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn terminal_len(&self) -> usize {
        self.terminal.len()
    }

    pub fn pending_request_ids(&self) -> Vec<u64> {
        self.pending.iter().map(|entry| entry.request_id).collect()
    }

    /// Settled disposition of a request id, if it is still remembered.
    pub fn terminal_disposition_of(&self, request_id: u64) -> Option<L6OutboundDisposition> {
        self.terminal
            .iter()
            .find(|record| record.request_id == request_id)
            .map(|record| record.disposition)
    }

    /// M48.2 full settled record of a request id, if it is still remembered.
    /// A `None` result means "already forgotten", not "never issued".
    pub fn terminal_record_of(&self, request_id: u64) -> Option<L6OutboundTerminalRecord> {
        self.terminal
            .iter()
            .find(|record| record.request_id == request_id)
            .copied()
    }

    /// Start one deferred-lane invocation and return its logical tick.
    pub fn begin_lane(&mut self) -> u64 {
        self.lane_tick = self.lane_tick.saturating_add(1);
        self.stats.lane_ticks = self.stats.lane_ticks.saturating_add(1);
        self.lane_tick
    }

    /// Settle every pending request whose window has passed. Nothing else is
    /// touched: no queue, no circuit, no audit, no stable state.
    pub fn expire(&mut self, now_tick: u64) -> u64 {
        let mut expired = 0;
        let mut retained = Vec::with_capacity(self.pending.len());
        let mut settled = Vec::new();
        for entry in std::mem::take(&mut self.pending) {
            if now_tick > entry.deadline_tick {
                settled.push(entry);
                expired += 1;
            } else {
                retained.push(entry);
            }
        }
        self.pending = retained;
        for entry in settled {
            self.remember(entry, L6OutboundDisposition::Expired);
            self.stats.expired_requests = self.stats.expired_requests.saturating_add(1);
        }
        expired
    }

    /// Prepare one request without tracking it. The caller must call
    /// [`L6OutboundLedger::track`] only after the port accepted it.
    pub fn prepare_request(
        &mut self,
        now_tick: u64,
        snapshot: L6ReadOnlySnapshot,
        expected_model_version: u64,
    ) -> Result<L6OutboundRequest, L6OutboundDisposition> {
        if let Some(ceiling) = self.max_issued_requests {
            if self.stats.issued_requests >= ceiling {
                self.stats.budget_rejections = self.stats.budget_rejections.saturating_add(1);
                return Err(L6OutboundDisposition::CapacityRejected);
            }
        }
        if self.pending.len() >= self.pending_cap() {
            self.stats.capacity_rejections = self.stats.capacity_rejections.saturating_add(1);
            return Err(L6OutboundDisposition::CapacityRejected);
        }
        self.next_sequence = self.next_sequence.saturating_add(1);
        let request_id = (self.session_nonce << 32) | (self.next_sequence & SEQUENCE_MASK);
        let snapshot_fingerprint = snapshot.fingerprint();
        Ok(L6OutboundRequest {
            protocol_version: L6_OUTBOUND_PROTOCOL_VERSION,
            request_id,
            snapshot,
            snapshot_fingerprint,
            issued_tick: now_tick,
            deadline_tick: now_tick.saturating_add(L6_OUTBOUND_WINDOW_TICKS),
            expected_model_version,
        })
    }

    /// Record a request the out-of-process side accepted.
    pub fn track(&mut self, request: &L6OutboundRequest) {
        self.pending.push(PendingRequest {
            request_id: request.request_id,
            snapshot_fingerprint: request.snapshot_fingerprint,
            issued_tick: request.issued_tick,
            deadline_tick: request.deadline_tick,
            expected_model_version: request.expected_model_version,
        });
        self.stats.issued_requests = self.stats.issued_requests.saturating_add(1);
    }

    /// The port refused the request: nothing is outstanding.
    pub fn note_submit_fault(&mut self) {
        self.stats.submit_faults = self.stats.submit_faults.saturating_add(1);
    }

    /// A correlated, in-window response failed content validation.
    pub fn note_content_fault(&mut self) {
        self.stats.content_faults = self.stats.content_faults.saturating_add(1);
    }

    /// Decide whether one response frame may be applied.
    ///
    /// Order is fixed: protocol version, correlation, window, fingerprint,
    /// model version. Only the final `Admitted` outcome settles the request as
    /// admitted; every other outcome is an observation and leaves the semantic
    /// state untouched.
    pub fn admit(&mut self, now_tick: u64, response: &L6OutboundResponse) -> L6OutboundAdmission {
        let observation =
            |disposition: L6OutboundDisposition, request_id: u64| L6OutboundAdmission {
                disposition,
                request_id,
                snapshot_fingerprint: 0,
                expected_model_version: 0,
            };

        if response.protocol_version != L6_OUTBOUND_PROTOCOL_VERSION {
            self.stats.protocol_unsupported_responses =
                self.stats.protocol_unsupported_responses.saturating_add(1);
            return observation(
                L6OutboundDisposition::ProtocolUnsupported,
                response.request_id,
            );
        }

        if self
            .terminal
            .iter()
            .any(|record| record.request_id == response.request_id)
        {
            self.stats.duplicate_responses = self.stats.duplicate_responses.saturating_add(1);
            return observation(L6OutboundDisposition::DuplicateIgnored, response.request_id);
        }

        let Some(index) = self
            .pending
            .iter()
            .position(|entry| entry.request_id == response.request_id)
        else {
            self.stats.unknown_responses = self.stats.unknown_responses.saturating_add(1);
            return observation(L6OutboundDisposition::UnknownRequest, response.request_id);
        };

        let entry = self.pending[index];
        if now_tick > entry.deadline_tick {
            self.pending.remove(index);
            self.remember(entry, L6OutboundDisposition::Expired);
            self.stats.expired_requests = self.stats.expired_requests.saturating_add(1);
            return observation(L6OutboundDisposition::Expired, response.request_id);
        }

        if response.snapshot_fingerprint != entry.snapshot_fingerprint {
            self.stats.fingerprint_mismatches = self.stats.fingerprint_mismatches.saturating_add(1);
            return observation(
                L6OutboundDisposition::FingerprintMismatch,
                response.request_id,
            );
        }

        if entry.expected_model_version != 0
            && response.model_version != entry.expected_model_version
        {
            self.stats.model_version_mismatches =
                self.stats.model_version_mismatches.saturating_add(1);
            return observation(
                L6OutboundDisposition::ModelVersionMismatch,
                response.request_id,
            );
        }

        self.pending.remove(index);
        self.remember(entry, L6OutboundDisposition::Admitted);
        self.stats.admitted_responses = self.stats.admitted_responses.saturating_add(1);
        L6OutboundAdmission {
            disposition: L6OutboundDisposition::Admitted,
            request_id: entry.request_id,
            snapshot_fingerprint: entry.snapshot_fingerprint,
            expected_model_version: entry.expected_model_version,
        }
    }

    fn remember(&mut self, entry: PendingRequest, disposition: L6OutboundDisposition) {
        if self.terminal.len() >= L6_MAX_TERMINAL_RECORDS {
            self.terminal.pop_front();
        }
        self.terminal.push_back(L6OutboundTerminalRecord {
            request_id: entry.request_id,
            disposition,
            snapshot_fingerprint: entry.snapshot_fingerprint,
            expected_model_version: entry.expected_model_version,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::other_model::OtherModel;
    use crate::runtime::Runtime;
    use crate::self_model::SelfModel;
    use crate::social_mirror::SocialMirrorModel;

    fn snapshot(captured_at_ns: u64) -> L6ReadOnlySnapshot {
        L6ReadOnlySnapshot::new(
            captured_at_ns,
            Runtime::new(1, 2, 3).snapshot(),
            SelfModel::new().snapshot(),
            OtherModel::new().snapshot(),
            SocialMirrorModel::new().snapshot(),
        )
    }

    fn tracked_request(ledger: &mut L6OutboundLedger, tick: u64) -> L6OutboundRequest {
        let request = ledger
            .prepare_request(tick, snapshot(tick), 7)
            .expect("capacity available");
        ledger.track(&request);
        request
    }

    #[test]
    fn request_ids_are_unique_monotonic_and_nonce_scoped() {
        let mut ledger = L6OutboundLedger::new();
        let first = tracked_request(&mut ledger, 1);
        let second = tracked_request(&mut ledger, 1);
        assert!(second.request_id > first.request_id);
        assert_eq!(first.request_id >> 32, 0);

        let mut other = L6OutboundLedger::with_session_nonce(9);
        let foreign = other
            .prepare_request(1, snapshot(1), 0)
            .expect("capacity available");
        assert_eq!(foreign.request_id >> 32, 9);
        assert_ne!(foreign.request_id, first.request_id);
        assert_ne!(foreign.request_id, second.request_id);
    }

    #[test]
    fn request_binds_fingerprint_window_and_expected_version() {
        let mut ledger = L6OutboundLedger::new();
        let request = tracked_request(&mut ledger, 4);
        assert_eq!(request.protocol_version, L6_OUTBOUND_PROTOCOL_VERSION);
        assert_eq!(request.snapshot_fingerprint, request.snapshot.fingerprint());
        assert_eq!(request.issued_tick, 4);
        assert_eq!(request.deadline_tick, 4 + L6_OUTBOUND_WINDOW_TICKS);
        assert_eq!(request.expected_model_version, 7);
        assert_eq!(ledger.pending_len(), 1);
    }

    #[test]
    fn correlated_in_window_response_is_admitted_once() {
        let mut ledger = L6OutboundLedger::new();
        let request = tracked_request(&mut ledger, 1);
        let response = L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);

        let admission = ledger.admit(2, &response);
        assert_eq!(admission.disposition, L6OutboundDisposition::Admitted);
        assert!(admission.disposition.may_apply());
        assert_eq!(admission.snapshot_fingerprint, request.snapshot_fingerprint);
        assert_eq!(admission.expected_model_version, 7);
        assert_eq!(ledger.pending_len(), 0);
        assert_eq!(
            ledger.terminal_disposition_of(request.request_id),
            Some(L6OutboundDisposition::Admitted)
        );

        let repeat = ledger.admit(2, &response);
        assert_eq!(repeat.disposition, L6OutboundDisposition::DuplicateIgnored);
        assert!(!repeat.disposition.may_apply());
        assert_eq!(ledger.stats().admitted_responses, 1);
        assert_eq!(ledger.stats().duplicate_responses, 1);
    }

    #[test]
    fn late_response_is_expired_and_never_applied() {
        let mut ledger = L6OutboundLedger::new();
        let request = tracked_request(&mut ledger, 1);
        let response = L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);
        let late_tick = request.deadline_tick + 1;

        let admission = ledger.admit(late_tick, &response);
        assert_eq!(admission.disposition, L6OutboundDisposition::Expired);
        assert!(!admission.disposition.may_apply());
        assert_eq!(ledger.pending_len(), 0);
        assert_eq!(
            ledger.terminal_disposition_of(request.request_id),
            Some(L6OutboundDisposition::Expired)
        );

        let again = ledger.admit(late_tick, &response);
        assert_eq!(again.disposition, L6OutboundDisposition::DuplicateIgnored);
        assert_eq!(ledger.stats().admitted_responses, 0);
        assert_eq!(ledger.stats().expired_requests, 1);
    }

    #[test]
    fn expire_settles_only_outstanding_requests() {
        let mut ledger = L6OutboundLedger::new();
        let first = tracked_request(&mut ledger, 1);
        let second = tracked_request(&mut ledger, 2);
        assert_eq!(ledger.pending_len(), 2);

        let expired = ledger.expire(first.deadline_tick + 1);
        assert_eq!(expired, 1);
        assert_eq!(ledger.pending_request_ids(), vec![second.request_id]);
        assert_eq!(
            ledger.terminal_disposition_of(first.request_id),
            Some(L6OutboundDisposition::Expired)
        );
        assert_eq!(ledger.terminal_disposition_of(second.request_id), None);
    }

    #[test]
    fn unknown_fingerprint_and_version_mismatches_are_observations() {
        let mut ledger = L6OutboundLedger::new();
        let request = tracked_request(&mut ledger, 1);

        let mut unknown = L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);
        unknown.request_id = request.request_id.wrapping_add(1_000);
        assert_eq!(
            ledger.admit(2, &unknown).disposition,
            L6OutboundDisposition::UnknownRequest
        );

        let mut wrong_fingerprint =
            L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);
        wrong_fingerprint.snapshot_fingerprint = request.snapshot_fingerprint.wrapping_add(1);
        assert_eq!(
            ledger.admit(2, &wrong_fingerprint).disposition,
            L6OutboundDisposition::FingerprintMismatch
        );

        let wrong_version = L6OutboundResponse::abstain(&request, 8, L6ModelHealth::Healthy);
        assert_eq!(
            ledger.admit(2, &wrong_version).disposition,
            L6OutboundDisposition::ModelVersionMismatch
        );

        let mut wrong_protocol = L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);
        wrong_protocol.protocol_version = L6_OUTBOUND_PROTOCOL_VERSION.wrapping_add(1);
        assert_eq!(
            ledger.admit(2, &wrong_protocol).disposition,
            L6OutboundDisposition::ProtocolUnsupported
        );

        assert_eq!(ledger.pending_len(), 1);
        assert_eq!(ledger.stats().admitted_responses, 0);
        assert_eq!(ledger.terminal_len(), 0);
    }

    #[test]
    fn ledger_is_bounded_and_refuses_to_overflow() {
        let mut ledger = L6OutboundLedger::new();
        for tick in 0..(L6_MAX_PENDING_REQUESTS as u64) {
            tracked_request(&mut ledger, tick);
        }
        assert_eq!(
            ledger
                .prepare_request(9, snapshot(9), 0)
                .expect_err("pending is full"),
            L6OutboundDisposition::CapacityRejected
        );
        assert_eq!(ledger.stats().capacity_rejections, 1);
        assert_eq!(ledger.pending_len(), L6_MAX_PENDING_REQUESTS);

        ledger.expire(u64::MAX);
        assert_eq!(ledger.pending_len(), 0);
        for tick in 0..(L6_MAX_TERMINAL_RECORDS as u64 + 4) {
            let request = ledger
                .prepare_request(tick, snapshot(tick), 0)
                .expect("capacity after expiry");
            ledger.track(&request);
            ledger.expire(request.deadline_tick + 1);
        }
        assert!(ledger.terminal_len() <= L6_MAX_TERMINAL_RECORDS);
    }

    #[test]
    fn placeholder_port_refuses_everything_and_answers_nothing() {
        let mut port = PlaceholderL6OutboundPort::new();
        let mut ledger = L6OutboundLedger::new();
        let request = ledger
            .prepare_request(1, snapshot(1), 0)
            .expect("capacity available");

        assert!(port.is_placeholder());
        assert_eq!(port.status().health, L6ModelHealth::Unavailable);
        assert_eq!(
            port.submit(&request),
            Err(L6ModelFaultReason::AdapterUnavailable)
        );
        assert!(port.poll(1).is_empty());
    }

    #[test]
    fn scripted_port_releases_responses_on_their_tick_only() {
        let mut ledger = L6OutboundLedger::new();
        let request = ledger
            .prepare_request(1, snapshot(1), 3)
            .expect("capacity available");
        let response = L6OutboundResponse::abstain(&request, 3, L6ModelHealth::Healthy);
        let mut port = ScriptedL6OutboundPort::new(3, VecDeque::from(vec![(4, response)]));

        assert_eq!(port.submit(&request), Ok(()));
        assert_eq!(port.submitted().len(), 1);
        assert!(port.poll(3).is_empty());
        assert_eq!(port.poll(4).len(), 1);
        assert!(port.poll(5).is_empty());
    }

    #[test]
    fn silent_and_failing_ports_model_a_dead_host() {
        let mut ledger = L6OutboundLedger::new();
        let request = ledger
            .prepare_request(1, snapshot(1), 0)
            .expect("capacity available");

        let mut silent = ScriptedL6OutboundPort::silent(2);
        assert_eq!(silent.submit(&request), Ok(()));
        assert!(silent.poll(9).is_empty());

        let mut failing = ScriptedL6OutboundPort::failing(2, L6ModelFaultReason::InternalFault);
        assert_eq!(
            failing.submit(&request),
            Err(L6ModelFaultReason::InternalFault)
        );
        assert!(failing.submitted().is_empty());
    }

    #[test]
    fn terminal_records_keep_the_issued_fingerprint_and_version() {
        let mut ledger = L6OutboundLedger::new();
        let request = tracked_request(&mut ledger, 1);
        let response = L6OutboundResponse::abstain(&request, 7, L6ModelHealth::Healthy);

        assert_eq!(
            ledger.admit(2, &response).disposition,
            L6OutboundDisposition::Admitted
        );
        let record = ledger
            .terminal_record_of(request.request_id)
            .expect("settled request is remembered");
        assert_eq!(record.request_id, request.request_id);
        assert_eq!(record.disposition, L6OutboundDisposition::Admitted);
        assert_eq!(record.snapshot_fingerprint, request.snapshot_fingerprint);
        assert_eq!(record.expected_model_version, 7);
        assert_eq!(ledger.terminal_record_of(request.request_id + 1), None);

        let mut other = L6OutboundLedger::new();
        let expired = tracked_request(&mut other, 1);
        other.expire(expired.deadline_tick + 1);
        let record = other
            .terminal_record_of(expired.request_id)
            .expect("expired request is remembered");
        assert_eq!(record.disposition, L6OutboundDisposition::Expired);
        assert_eq!(record.snapshot_fingerprint, expired.snapshot_fingerprint);
    }

    #[test]
    fn a_handshake_binds_only_when_every_check_passes() {
        let mut ledger = L6OutboundLedger::new();

        assert_eq!(
            ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION + 1, 7, 5),
            L6OutboundSessionOutcome::ProtocolUnsupported
        );
        assert_eq!(
            ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 0),
            L6OutboundSessionOutcome::NonceRejected
        );
        assert_eq!(
            ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION, 0, 5),
            L6OutboundSessionOutcome::ModelVersionRejected
        );
        assert_eq!(ledger.session_nonce(), 0);
        assert_eq!(ledger.session_model_version(), 0);
        assert_eq!(ledger.stats().session_rejections, 3);
        assert_eq!(ledger.stats().session_accepts, 0);

        let outstanding = tracked_request(&mut ledger, 1);
        assert_eq!(
            ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 5),
            L6OutboundSessionOutcome::SessionBusy
        );
        assert_eq!(ledger.pending_len(), 1);
        assert_eq!(ledger.session_nonce(), 0);

        ledger.expire(outstanding.deadline_tick + 1);
        let accepted = ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 5);
        assert_eq!(accepted, L6OutboundSessionOutcome::Accepted);
        assert!(accepted.may_bind());
        assert_eq!(ledger.session_nonce(), 5);
        assert_eq!(ledger.session_model_version(), 7);
        assert_eq!(ledger.stats().session_accepts, 1);
    }

    #[test]
    fn a_handshake_never_resets_the_sequence() {
        let mut ledger = L6OutboundLedger::new();
        let first = tracked_request(&mut ledger, 1);
        ledger.expire(first.deadline_tick + 1);

        assert_eq!(
            ledger.begin_session(L6_OUTBOUND_PROTOCOL_VERSION, 4, 9),
            L6OutboundSessionOutcome::Accepted
        );
        let second = tracked_request(&mut ledger, 2);
        assert_eq!(second.request_id >> 32, 9);
        assert_ne!(second.request_id, first.request_id);
        assert!(second.request_id > first.request_id);
    }

    #[test]
    fn host_health_is_derived_and_changes_nothing() {
        let mut ledger = L6OutboundLedger::new();
        assert_eq!(ledger.host_health(), L6OutboundHostHealth::NeverIssued);

        let outstanding = tracked_request(&mut ledger, 1);
        let before = ledger.stats();
        assert_eq!(ledger.host_health(), L6OutboundHostHealth::Awaiting);
        assert_eq!(ledger.stats(), before);
        assert_eq!(ledger.pending_len(), 1);

        let response = L6OutboundResponse::abstain(&outstanding, 7, L6ModelHealth::Healthy);
        assert_eq!(
            ledger.admit(2, &response).disposition,
            L6OutboundDisposition::Admitted
        );
        assert_eq!(ledger.host_health(), L6OutboundHostHealth::Healthy);

        let stale = tracked_request(&mut ledger, 3);
        ledger.expire(stale.deadline_tick + 1);
        assert_eq!(ledger.host_health(), L6OutboundHostHealth::Degraded);

        let mut refusing = L6OutboundLedger::new();
        let refused = tracked_request(&mut refusing, 1);
        refusing.expire(refused.deadline_tick + 1);
        refusing.note_submit_fault();
        assert_eq!(refusing.host_health(), L6OutboundHostHealth::Refusing);

        let mut silent = L6OutboundLedger::new();
        let ignored = tracked_request(&mut silent, 1);
        silent.expire(ignored.deadline_tick + 1);
        assert_eq!(silent.host_health(), L6OutboundHostHealth::Unresponsive);
    }
}
