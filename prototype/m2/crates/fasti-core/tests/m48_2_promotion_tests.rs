//! M48.2 acceptance and static boundary contracts for out-of-process candidate
//! promotion, the audited session handshake and the read-only host health view.
//!
//! No real model is attached, no connection is opened, no wall clock is read
//! and no psychological property is claimed. The only questions answered here
//! are: which out-of-process candidates may become memory, what evidence is
//! recorded, and what a host may bind or observe.

use fasti_core::port_contracts::{all_port_contracts, PortStatus};
use fasti_core::{
    FileGoalStore, FileLearningStore, FileMemoryStore, L6ModelFaultReason, L6ModelHealth,
    L6ModelRequest, L6ModelResponse, L6ModelStatus, L6OutboundHostHealth, L6OutboundModelPort,
    L6OutboundRequest, L6OutboundResponse, L6OutboundSessionOutcome, L6OutboundStats,
    L6ProposalDisposition, L6ProposalDraft, L6ProposalPayload, L6ProposalScope,
    L6ProposalSourceCategory, L6ReadOnlySnapshot, MemoryKind, Runtime, RuntimeMemoryPromotionError,
    ScriptedL6ModelPort, KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT, L6_MAX_ENVELOPE_LINKS,
    L6_OUTBOUND_PROTOCOL_VERSION, L6_PROMPT_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const LANE_PERIOD_NS: u64 = 100_000_000;
const EVIDENCE_ID: u64 = 42;
const PARENT_EVENT_ID: u32 = 7;

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m48-2-{label}-{}-{counter}",
        std::process::id()
    ))
}

fn source_file(relative: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(relative),
    )
    .unwrap_or_else(|err| panic!("read {relative}: {err}"))
}

fn production_source(relative: &str) -> String {
    source_file(relative)
        .split("#[cfg(test)]")
        .next()
        .expect("production source")
        .to_owned()
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_identifier(haystack: &str, identifier: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = identifier.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    (0..=haystack.len() - needle.len()).any(|start| {
        &haystack[start..start + needle.len()] == needle
            && (start == 0 || !is_word_byte(haystack[start - 1]))
            && (start + needle.len() == haystack.len()
                || !is_word_byte(haystack[start + needle.len()]))
    })
}

type FileRuntime = Runtime<FileMemoryStore, FileGoalStore, FileLearningStore>;

fn file_runtime(root: &Path) -> FileRuntime {
    fs::create_dir_all(root).unwrap();
    Runtime::with_all_stores(
        32,
        64,
        16,
        FileMemoryStore::new(root.join("memory.fasti")).unwrap(),
        FileGoalStore::new(root.join("goal.fasti")).unwrap(),
        FileLearningStore::new(root.join("learning.fasti")).unwrap(),
    )
}

fn memory_draft(content_token: u64, ttl_ns: u64) -> L6ProposalDraft {
    L6ProposalDraft {
        source: L6ProposalSourceCategory::ReplayAdapter,
        prompt_version: L6_PROMPT_VERSION,
        model_version: 1,
        input_snapshot_fingerprint: 0,
        evidence_refs: vec![EVIDENCE_ID],
        parent_event_id: PARENT_EVENT_ID,
        confidence_bp: 6_500,
        scope: L6ProposalScope::Evidence(EVIDENCE_ID),
        ttl_ns,
        payload: L6ProposalPayload::Memory {
            memory_kind_code: MemoryKind::Episodic.code(),
            content_token,
            strength_bp: 5_000,
            relation_key: 0,
        },
    }
}

/// Deterministic out-of-process host fixture. It answers every accepted
/// request `delay_ticks` deferred-lane ticks later with one memory draft whose
/// content token is unique per request. It never waits and never does external
/// work.
#[derive(Debug)]
struct AnsweringPort {
    model_version: u64,
    delay_ticks: u64,
    silent: bool,
    submit_fault: Option<L6ModelFaultReason>,
    fixed_token: Option<u64>,
    next_token: u64,
    current_tick: u64,
    issued: Vec<(u64, L6OutboundRequest)>,
    answered: Vec<u64>,
    submitted: Vec<L6OutboundRequest>,
}

impl AnsweringPort {
    fn new(model_version: u64) -> Self {
        Self {
            model_version: model_version.max(1),
            delay_ticks: 1,
            silent: false,
            submit_fault: None,
            fixed_token: None,
            next_token: 700,
            current_tick: 0,
            issued: Vec::new(),
            answered: Vec::new(),
            submitted: Vec::new(),
        }
    }

    fn silent(model_version: u64) -> Self {
        let mut port = Self::new(model_version);
        port.silent = true;
        port
    }

    fn failing(model_version: u64, reason: L6ModelFaultReason) -> Self {
        let mut port = Self::new(model_version);
        port.submit_fault = Some(reason);
        port
    }

    /// Answer every request with the same content token, so a second candidate
    /// repeats an experience that is already in memory.
    fn repeating(model_version: u64, content_token: u64) -> Self {
        let mut port = Self::new(model_version);
        port.fixed_token = Some(content_token);
        port
    }

    fn submitted(&self) -> Vec<L6OutboundRequest> {
        self.submitted.clone()
    }
}

impl L6OutboundModelPort for AnsweringPort {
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
        self.submitted.push(request.clone());
        self.issued.push((self.current_tick, request.clone()));
        Ok(())
    }

    fn poll(&mut self, now_tick: u64) -> Vec<L6OutboundResponse> {
        self.current_tick = now_tick;
        if self.silent {
            return Vec::new();
        }
        let due: Vec<L6OutboundRequest> = self
            .issued
            .iter()
            .filter(|(issued_tick, request)| {
                !self.answered.contains(&request.request_id)
                    && now_tick >= issued_tick.saturating_add(self.delay_ticks)
            })
            .map(|(_, request)| request.clone())
            .collect();
        let mut frames = Vec::new();
        for request in due {
            self.answered.push(request.request_id);
            let token = self.fixed_token.unwrap_or(self.next_token);
            self.next_token = self.next_token.saturating_add(1);
            frames.push(L6OutboundResponse::proposals(
                &request,
                self.model_version,
                L6ModelHealth::Healthy,
                vec![memory_draft(token, 1_000_000_000)],
            ));
        }
        frames
    }
}

fn tick_outbound<P: L6OutboundModelPort>(runtime: &mut FileRuntime, port: &mut P, ticks: u64) {
    for tick in 0..ticks {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, port);
    }
}

/// Tick until at least one out-of-process envelope is pending, then return its
/// envelope id together with the request that produced it.
fn first_outbound_envelope(
    runtime: &mut FileRuntime,
    port: &mut AnsweringPort,
) -> (u64, L6OutboundRequest) {
    for tick in 0..16 {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, port);
        if let Some(envelope_id) = runtime.l6_proposal_queue().pending_ids().first().copied() {
            let request = port
                .submitted()
                .into_iter()
                .next()
                .expect("a request was submitted");
            return (envelope_id, request);
        }
    }
    panic!("no out-of-process envelope became pending");
}

fn promotion_fingerprint(runtime: &FileRuntime, now_ns: u64) -> u64 {
    L6ReadOnlySnapshot::new(
        now_ns,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    )
    .fingerprint()
}

fn dual_fingerprint_events(runtime: &FileRuntime) -> Vec<(u64, u64, u64, u64)> {
    runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT)
        .map(|event| {
            (
                event.payload.word(0),
                event.payload.word(1),
                event.payload.word(2),
                event.payload.word(3),
            )
        })
        .collect()
}

#[test]
fn an_admitted_out_of_process_candidate_can_be_promoted_with_dual_fingerprint_evidence() {
    let root = test_path("promote");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3);
    let (envelope_id, request) = first_outbound_envelope(&mut runtime, &mut port);

    let envelope = runtime
        .l6_proposal_queue()
        .get(envelope_id)
        .cloned()
        .expect("envelope is queued");
    assert_eq!(
        envelope.source,
        L6ProposalSourceCategory::OutOfProcessAdapter
    );
    assert_eq!(
        envelope.input_snapshot_fingerprint, request.snapshot_fingerprint,
        "the envelope keeps the fingerprint of the snapshot the model saw"
    );
    assert_eq!(envelope.disposition, L6ProposalDisposition::Pending);

    let now_ns = 8 * LANE_PERIOD_NS;
    let expected_promotion_fingerprint = promotion_fingerprint(&runtime, now_ns);
    assert_ne!(
        expected_promotion_fingerprint, envelope.input_snapshot_fingerprint,
        "the state has moved since the snapshot was issued"
    );

    let receipt = runtime
        .promote_outbound_memory_proposal(envelope_id, now_ns)
        .expect("an admitted out-of-process candidate is promotable");
    assert_eq!(receipt.envelope_id, envelope_id);
    assert_eq!(receipt.disposition, L6ProposalDisposition::Accepted);

    assert_eq!(runtime.memory().len(), 1);
    let provenance = runtime.memory_provenance_events();
    assert_eq!(provenance.len(), 1);
    assert_eq!(
        provenance[0].source.code(),
        14,
        "the persisted provenance source must be the out-of-process adapter"
    );
    assert_eq!(
        provenance[0].input_snapshot_fingerprint,
        request.snapshot_fingerprint
    );
    assert_eq!(provenance[0].model_version, 3);
    assert_eq!(
        runtime
            .l6_proposal_queue()
            .get(envelope_id)
            .expect("envelope still known")
            .disposition,
        L6ProposalDisposition::Accepted
    );

    let evidence = dual_fingerprint_events(&runtime);
    assert_eq!(evidence.len(), 1);
    let (audit_envelope, audit_request, issued, promotion) = evidence[0];
    assert_eq!(audit_envelope, envelope_id);
    assert_eq!(audit_request, request.request_id);
    assert_eq!(issued, request.snapshot_fingerprint);
    assert_eq!(
        promotion, expected_promotion_fingerprint,
        "the second fingerprint is the state at the moment promotion was decided"
    );
    assert_ne!(issued, promotion);

    assert_eq!(
        runtime.promote_outbound_memory_proposal(envelope_id, now_ns),
        Err(RuntimeMemoryPromotionError::AlreadyTerminal)
    );
}

#[test]
fn the_synchronous_entry_still_refuses_an_out_of_process_candidate() {
    let root = test_path("sync-refuses");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3);
    let (envelope_id, _request) = first_outbound_envelope(&mut runtime, &mut port);
    // Let the state move on, exactly as it does before a host answers.
    tick_outbound(&mut runtime, &mut port, 2);

    let memory_before = runtime.memory().len();
    let audit_before = runtime.audit().len();
    assert_eq!(
        runtime.promote_memory_proposal(envelope_id, 8 * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::SnapshotExpired)
    );
    assert_eq!(runtime.memory().len(), memory_before);
    assert_eq!(runtime.audit().len(), audit_before);
    assert_eq!(
        runtime
            .l6_proposal_queue()
            .get(envelope_id)
            .expect("envelope still known")
            .disposition,
        L6ProposalDisposition::Pending
    );
    assert!(dual_fingerprint_events(&runtime).is_empty());
}

#[test]
fn a_non_outbound_envelope_cannot_use_the_outbound_entry() {
    let root = test_path("not-outbound");
    let runtime = file_runtime(&root);
    let snapshot = L6ReadOnlySnapshot::new(
        0,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    );
    let request = L6ModelRequest::new(snapshot, 1, 1);
    let response = L6ModelResponse::proposals(
        &request,
        1,
        L6ModelHealth::Healthy,
        vec![memory_draft(900, 1_000_000_000)],
    );
    let mut runtime = runtime.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(response)]));
    runtime.tick(0);

    let envelope_id = runtime
        .l6_proposal_queue()
        .pending_ids()
        .first()
        .copied()
        .expect("the synchronous lane queued a candidate");
    assert_eq!(
        runtime
            .l6_proposal_queue()
            .get(envelope_id)
            .expect("envelope")
            .source,
        L6ProposalSourceCategory::ScriptedAdapter
    );

    let memory_before = runtime.memory().len();
    assert_eq!(
        runtime.promote_outbound_memory_proposal(envelope_id, 0),
        Err(RuntimeMemoryPromotionError::NotOutboundEnvelope)
    );
    assert_eq!(runtime.memory().len(), memory_before);
    assert!(runtime
        .audit()
        .iter()
        .all(|event| event.kind != KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT));
}

#[test]
fn outbound_promotion_refuses_once_the_settled_record_is_forgotten() {
    let root = test_path("record-gone");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3);
    let (first_envelope, first_request) = first_outbound_envelope(&mut runtime, &mut port);

    // Settle more requests until the bounded terminal ring has pushed the first
    // record out, while the first envelope stays pending.
    let mut tick = 16;
    while runtime
        .l6_outbound_terminal_disposition(first_request.request_id)
        .is_some()
    {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        tick += 1;
        assert!(tick < 400, "the terminal ring must stay bounded");
        for envelope_id in runtime.l6_proposal_queue().pending_ids() {
            if envelope_id != first_envelope {
                let _ =
                    runtime.promote_outbound_memory_proposal(envelope_id, tick * LANE_PERIOD_NS);
            }
        }
    }

    let memory_before = runtime.memory().len();
    assert_eq!(
        runtime.promote_outbound_memory_proposal(first_envelope, tick * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::OutboundRecordUnavailable)
    );
    assert_eq!(runtime.memory().len(), memory_before);
    assert_ne!(
        runtime
            .l6_proposal_queue()
            .get(first_envelope)
            .expect("envelope still known")
            .disposition,
        L6ProposalDisposition::Accepted,
        "a candidate whose settled record was forgotten is never promoted"
    );
}

#[test]
fn outbound_promotion_refuses_once_the_envelope_link_is_forgotten() {
    let root = test_path("link-gone");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3);
    let (first_envelope, _first_request) = first_outbound_envelope(&mut runtime, &mut port);

    // Promote as we go so the queue never fills, and keep admitting responses
    // until more than L6_MAX_ENVELOPE_LINKS links exist.
    let mut tick = 16;
    let mut admitted_envelopes = 1usize;
    while admitted_envelopes <= L6_MAX_ENVELOPE_LINKS {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        tick += 1;
        assert!(tick < 600, "links must stay bounded");
        for envelope_id in runtime.l6_proposal_queue().pending_ids() {
            if envelope_id != first_envelope {
                let _ =
                    runtime.promote_outbound_memory_proposal(envelope_id, tick * LANE_PERIOD_NS);
                admitted_envelopes = admitted_envelopes.max(envelope_id as usize);
            }
        }
    }

    assert_eq!(
        runtime.promote_outbound_memory_proposal(first_envelope, tick * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::OutboundLinkMissing)
    );
}

#[test]
fn duplicate_content_is_refused_on_the_outbound_path_too() {
    let root = test_path("duplicate");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::repeating(3, 4242);
    let (first_envelope, _request) = first_outbound_envelope(&mut runtime, &mut port);

    runtime
        .promote_outbound_memory_proposal(first_envelope, 8 * LANE_PERIOD_NS)
        .expect("the first candidate is promotable");
    assert_eq!(runtime.memory().len(), 1);
    assert_eq!(dual_fingerprint_events(&runtime).len(), 1);

    let mut second_envelope = None;
    let mut second_tick = 16;
    for tick in 16..48 {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        if let Some(envelope_id) = runtime
            .l6_proposal_queue()
            .pending_ids()
            .into_iter()
            .find(|id| *id != first_envelope)
        {
            second_envelope = Some(envelope_id);
            second_tick = tick;
            break;
        }
    }
    let second_envelope =
        second_envelope.expect("a second candidate with the same content arrived");

    assert_eq!(
        runtime
            .promote_outbound_memory_proposal(second_envelope, (second_tick + 4) * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::DuplicateExperience)
    );
    assert_eq!(runtime.memory().len(), 1);
    assert_eq!(
        dual_fingerprint_events(&runtime).len(),
        1,
        "a refused candidate records no dual fingerprint evidence"
    );
    assert_eq!(
        runtime
            .l6_proposal_queue()
            .get(second_envelope)
            .expect("envelope still known")
            .disposition,
        L6ProposalDisposition::Rejected
    );
}

#[test]
fn a_handshake_binds_nonce_and_model_version_and_refuses_otherwise() {
    let root = test_path("handshake");
    let mut runtime = file_runtime(&root);

    assert_eq!(
        runtime.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION + 1, 7, 5),
        L6OutboundSessionOutcome::ProtocolUnsupported
    );
    assert_eq!(
        runtime.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 0),
        L6OutboundSessionOutcome::NonceRejected
    );
    assert_eq!(
        runtime.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION, 0, 5),
        L6OutboundSessionOutcome::ModelVersionRejected
    );
    assert_eq!(runtime.l6_outbound_session_model_version(), 0);
    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.session_rejections, 3);
    assert_eq!(stats.session_accepts, 0);

    let mut port = AnsweringPort::silent(1);
    tick_outbound(&mut runtime, &mut port, 2);
    assert!(runtime.l6_outbound_pending_len() >= 1);
    assert_eq!(
        runtime.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 5),
        L6OutboundSessionOutcome::SessionBusy
    );
    assert_eq!(runtime.l6_outbound_session_model_version(), 0);
    assert_eq!(runtime.l6_outbound_stats().session_accepts, 0);

    // A host may only bind once nothing is outstanding.
    let bound_root = test_path("handshake-bound");
    let mut bound = file_runtime(&bound_root);
    assert_eq!(
        bound.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION, 7, 5),
        L6OutboundSessionOutcome::Accepted
    );
    assert_eq!(bound.l6_outbound_session_model_version(), 7);
    assert_eq!(bound.l6_outbound_stats().session_accepts, 1);

    let mut answering = AnsweringPort::new(1);
    tick_outbound(&mut bound, &mut answering, 3);
    let submitted = answering.submitted();
    assert!(!submitted.is_empty());
    for request in &submitted {
        assert_eq!(request.request_id >> 32, 5, "the nonce must scope new ids");
        assert_eq!(
            request.expected_model_version, 7,
            "the bound model version wins over the port's own version"
        );
    }
    assert_eq!(
        bound.l6_outbound_stats().model_version_mismatches,
        submitted.len() as u64,
        "a host answering with another model version is only observed"
    );
}

#[test]
fn host_health_is_read_only_and_covers_every_state() {
    let root = test_path("health");
    let mut runtime = file_runtime(&root);
    assert_eq!(
        runtime.l6_outbound_host_health(),
        L6OutboundHostHealth::NeverIssued
    );

    let mut silent = AnsweringPort::silent(2);
    tick_outbound(&mut runtime, &mut silent, 2);
    let before = runtime.l6_outbound_stats();
    let pending_before = runtime.l6_outbound_pending_len();
    assert_eq!(
        runtime.l6_outbound_host_health(),
        L6OutboundHostHealth::Awaiting
    );
    assert_eq!(runtime.l6_outbound_stats(), before);
    assert_eq!(runtime.l6_outbound_pending_len(), pending_before);

    tick_outbound(&mut runtime, &mut silent, 6);
    assert_eq!(
        runtime.l6_outbound_host_health(),
        L6OutboundHostHealth::Unresponsive
    );

    let healthy_root = test_path("health-ok");
    let mut healthy = file_runtime(&healthy_root);
    let mut answering = AnsweringPort::new(3);
    tick_outbound(&mut healthy, &mut answering, 4);
    assert_eq!(
        healthy.l6_outbound_host_health(),
        L6OutboundHostHealth::Healthy
    );

    let degraded_root = test_path("health-degraded");
    let mut degraded = file_runtime(&degraded_root);
    let mut mixed = AnsweringPort::new(3);
    tick_outbound(&mut degraded, &mut mixed, 4);
    let mut quiet = AnsweringPort::silent(3);
    tick_outbound(&mut degraded, &mut quiet, 8);
    assert_eq!(
        degraded.l6_outbound_host_health(),
        L6OutboundHostHealth::Degraded
    );

    let refusing_root = test_path("health-refusing");
    let mut refusing = file_runtime(&refusing_root);
    let mut failing = AnsweringPort::failing(3, L6ModelFaultReason::AdapterUnavailable);
    tick_outbound(&mut refusing, &mut failing, 4);
    assert_eq!(
        refusing.l6_outbound_host_health(),
        L6OutboundHostHealth::Refusing
    );
}

#[test]
fn the_default_tick_path_emits_no_outbound_evidence() {
    let root = test_path("default");
    let runtime = file_runtime(&root);
    let snapshot = L6ReadOnlySnapshot::new(
        0,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    );
    let request = L6ModelRequest::new(snapshot, 1, 1);
    let response = L6ModelResponse::abstain(&request, 1, L6ModelHealth::Healthy);
    let mut runtime = runtime.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(response)]));

    for tick in 0..4 {
        runtime.tick(tick * LANE_PERIOD_NS);
    }

    assert_eq!(runtime.l6_outbound_stats(), L6OutboundStats::default());
    assert_eq!(
        runtime.l6_outbound_host_health(),
        L6OutboundHostHealth::NeverIssued
    );
    assert!(runtime
        .audit()
        .iter()
        .all(|event| event.kind != KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT));
}

#[test]
fn the_outbound_promotion_surface_stays_off_network_threads_and_writers() {
    for module in ["l6_outbound.rs", "l6_coordinator.rs"] {
        let source = production_source(module);
        for forbidden in [
            "Publisher",
            "MemoryStorePort",
            "GoalStorePort",
            "LearningStorePort",
            "MemoryHistory",
            "GoalLedger",
            "LearningLedger",
            "SelfModel",
            "OtherModel",
            "SocialMirrorModel",
            "ActionGate",
            "WorldBoundary",
            "String",
            "score",
            "async",
            "await",
            "tokio",
            "reqwest",
            "hyper",
            "std::fs",
            "std::thread",
        ] {
            assert!(
                !contains_identifier(&source, forbidden),
                "{module} must not reference {forbidden}"
            );
        }
        let lowered = source.to_ascii_lowercase();
        for token in ["std::fs", "std::thread", ".fasti", "http", "https", "sdk"] {
            assert!(
                !lowered.contains(token),
                "{module} must not contain {token}"
            );
        }
    }

    let whole_module = source_file("l6_outbound.rs");
    for forbidden in [
        "async fn",
        ".await",
        "tokio",
        "reqwest",
        "hyper",
        "http://",
        "https://",
        "api_key",
        "identity.fasti",
        "growth.fasti",
    ] {
        assert!(
            !whole_module.contains(forbidden),
            "l6_outbound.rs (including tests) must not contain {forbidden}"
        );
    }

    let runtime_source = production_source("runtime.rs");
    for required in [
        "pub fn promote_outbound_memory_proposal(",
        "pub fn begin_l6_outbound_session(",
        "pub fn l6_outbound_host_health(",
        "pub fn l6_outbound_session_model_version(",
        "pub fn tick(&mut self, now_ns: u64) -> TickReport",
    ] {
        assert!(runtime_source.contains(required), "missing {required}");
    }

    let frozen = production_source("l6_model.rs");
    assert!(frozen.contains("fn evaluate(&mut self, request: &L6ModelRequest)"));
    assert!(frozen.contains("-> Result<L6ModelResponse, L6ModelFaultReason>;"));

    let event_source = production_source("event.rs");
    assert!(event_source.contains("KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT: u16 = 54"));

    let proposal_source = production_source("l6_proposal.rs");
    let envelope_block = proposal_source
        .split("pub struct L6ProposalEnvelope {")
        .nth(1)
        .expect("envelope struct")
        .split('}')
        .next()
        .expect("envelope fields");
    assert!(
        !contains_identifier(envelope_block, "request_id"),
        "the stable envelope must not grow a request id field"
    );
    assert!(envelope_block.contains("pub input_snapshot_fingerprint: u64"));

    let contracts = all_port_contracts();
    assert_eq!(contracts.len(), 10);
    let placeholder: Vec<&str> = contracts
        .iter()
        .filter(|contract| contract.status == PortStatus::Placeholder)
        .map(|contract| contract.name)
        .collect();
    assert_eq!(placeholder, ["SelfSocialPort", "ModelPort"]);

    let manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let dependencies = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split('[').next())
        .unwrap_or_default();
    assert!(
        dependencies.trim().is_empty(),
        "fasti-core must keep an empty dependency set"
    );

    assert_eq!(L6_MAX_ENVELOPE_LINKS, 32);
}
