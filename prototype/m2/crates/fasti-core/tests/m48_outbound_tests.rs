//! M48.1 acceptance and static boundary contracts for the deferred
//! out-of-process L6 protocol.
//!
//! These tests treat every out-of-process frame as untrusted candidate data.
//! They do not attach a real model, do not open a connection, do not wait on a
//! wall clock, and do not claim any psychological property. The only question
//! they answer is: which frames may change anything, and what exactly may they
//! change.

use fasti_core::port_contracts::{all_port_contracts, PortStatus};
use fasti_core::{
    FileGoalStore, FileLearningStore, FileMemoryStore, L6CircuitState, L6ModelFaultReason,
    L6ModelHealth, L6ModelOutcome, L6ModelRequest, L6ModelResponse, L6ModelStatus,
    L6OutboundDisposition, L6OutboundModelPort, L6OutboundRequest, L6OutboundResponse,
    L6OutboundStats, L6ProposalDisposition, L6ProposalDraft, L6ProposalPayload, L6ProposalScope,
    L6ProposalSourceCategory, L6ReadOnlySnapshot, MemoryKind, PlaceholderL6OutboundPort, Runtime,
    RuntimeMemoryPromotionError, ScriptedL6ModelPort, WorldInputRequest,
    L6_OUTBOUND_PROTOCOL_VERSION, L6_OUTBOUND_WINDOW_TICKS, L6_PROMPT_VERSION, L6_PROTOCOL_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const LANE_PERIOD_NS: u64 = 100_000_000;
const OBSERVER_ID: u16 = 23;

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m48-outbound-{label}-{}-{counter}",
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

fn read_regular_files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        assert!(
            path.is_file(),
            "only regular state files expected: {path:?}"
        );
        files.push((
            entry.file_name().to_string_lossy().into_owned(),
            fs::read(path).unwrap(),
        ));
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn memory_draft(content_token: u64, ttl_ns: u64) -> L6ProposalDraft {
    L6ProposalDraft {
        source: L6ProposalSourceCategory::ReplayAdapter,
        prompt_version: L6_PROMPT_VERSION,
        model_version: 1,
        input_snapshot_fingerprint: 0,
        evidence_refs: vec![42],
        parent_event_id: 7,
        confidence_bp: 6_500,
        scope: L6ProposalScope::Evidence(42),
        ttl_ns,
        payload: L6ProposalPayload::Memory {
            memory_kind_code: MemoryKind::Episodic.code(),
            content_token,
            strength_bp: 5_000,
            relation_key: 0,
        },
    }
}

/// How the fixture answers one correlated request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Faithful,
    UnknownId,
    WrongFingerprint,
    WrongModelVersion,
    WrongProtocol,
    Unavailable,
    EmptyProposals,
}

/// Deterministic out-of-process host fixture.
///
/// It answers a request `delay_ticks` deferred-lane ticks after the request was
/// submitted, using logical ticks only. It never waits and never performs
/// external work.
#[derive(Debug)]
struct DeferredPort {
    model_version: u64,
    answer: Answer,
    delay_ticks: u64,
    draft_count: usize,
    repeats: u32,
    replay_last_once: bool,
    replay_pending: bool,
    only_first: bool,
    silent: bool,
    submit_fault: Option<L6ModelFaultReason>,
    current_tick: u64,
    issued: Vec<(u64, L6OutboundRequest)>,
    answered: Vec<u64>,
    submitted: Vec<L6OutboundRequest>,
    last_response: Option<L6OutboundResponse>,
}

impl DeferredPort {
    fn new(model_version: u64) -> Self {
        Self {
            model_version: model_version.max(1),
            answer: Answer::Faithful,
            delay_ticks: 1,
            draft_count: 1,
            repeats: 0,
            replay_last_once: false,
            replay_pending: false,
            only_first: false,
            silent: false,
            submit_fault: None,
            current_tick: 0,
            issued: Vec::new(),
            answered: Vec::new(),
            submitted: Vec::new(),
            last_response: None,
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

    fn with_answer(mut self, answer: Answer) -> Self {
        self.answer = answer;
        self
    }

    fn with_delay(mut self, delay_ticks: u64) -> Self {
        self.delay_ticks = delay_ticks;
        self
    }

    fn with_drafts(mut self, draft_count: usize) -> Self {
        self.draft_count = draft_count;
        self
    }

    fn with_repeats(mut self, repeats: u32) -> Self {
        self.repeats = repeats;
        self
    }

    fn replaying_last_once(mut self) -> Self {
        self.replay_last_once = true;
        self
    }

    /// The host answers only the first request it accepted. Later requests
    /// stay outstanding until the ledger expires them.
    fn answering_only_the_first_request(mut self) -> Self {
        self.only_first = true;
        self
    }

    fn submitted(&self) -> Vec<L6OutboundRequest> {
        self.submitted.clone()
    }

    fn faithful(&self, request: &L6OutboundRequest) -> L6OutboundResponse {
        let drafts: Vec<L6ProposalDraft> = (0..self.draft_count)
            .map(|index| memory_draft(700 + index as u64, 1_000_000_000))
            .collect();
        if drafts.is_empty() {
            L6OutboundResponse::abstain(request, self.model_version, L6ModelHealth::Healthy)
        } else {
            L6OutboundResponse::proposals(
                request,
                self.model_version,
                L6ModelHealth::Healthy,
                drafts,
            )
        }
    }

    fn build(&self, request: &L6OutboundRequest) -> L6OutboundResponse {
        let mut response = self.faithful(request);
        match self.answer {
            Answer::Faithful => {}
            Answer::UnknownId => {
                response.request_id = response.request_id.wrapping_add(1_000);
            }
            Answer::WrongFingerprint => {
                response.snapshot_fingerprint ^= 1;
            }
            Answer::WrongModelVersion => {
                response.model_version = self.model_version.saturating_add(1);
            }
            Answer::WrongProtocol => {
                response.protocol_version = L6_OUTBOUND_PROTOCOL_VERSION.saturating_add(1);
            }
            Answer::Unavailable => {
                response = L6OutboundResponse::abstain(
                    request,
                    self.model_version,
                    L6ModelHealth::Unavailable,
                );
            }
            Answer::EmptyProposals => {
                response.outcome = L6ModelOutcome::Proposals;
                response.proposal_drafts = Vec::new();
            }
        }
        response
    }
}

impl L6OutboundModelPort for DeferredPort {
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
        let mut frames = Vec::new();
        if self.silent {
            return frames;
        }
        if self.replay_pending {
            self.replay_pending = false;
            if let Some(response) = self.last_response.clone() {
                frames.push(response);
            }
        }
        let due: Vec<(u64, L6OutboundRequest)> = self
            .issued
            .iter()
            .filter(|(issued_tick, request)| {
                let is_first = self
                    .submitted
                    .first()
                    .map(|first| first.request_id == request.request_id)
                    .unwrap_or(false);
                (!self.only_first || is_first)
                    && !self.answered.contains(&request.request_id)
                    && now_tick >= issued_tick.saturating_add(self.delay_ticks)
            })
            .cloned()
            .collect();
        for (_, request) in due {
            self.answered.push(request.request_id);
            let response = self.build(&request);
            self.last_response = Some(response.clone());
            frames.push(response.clone());
            for _ in 0..self.repeats {
                frames.push(response.clone());
            }
            if self.replay_last_once {
                self.replay_last_once = false;
                self.replay_pending = true;
            }
        }
        frames
    }
}

fn tick_outbound<P: L6OutboundModelPort>(runtime: &mut FileRuntime, port: &mut P, ticks: u64) {
    for tick in 0..ticks {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, port);
    }
}

fn assert_nothing_was_applied(runtime: &FileRuntime) {
    let stats = runtime.l6_stats();
    assert_eq!(stats.proposals_submitted, 0);
    assert_eq!(stats.successful_evaluations, 0);
    assert_eq!(stats.abstentions, 0);
    assert_eq!(stats.invalid_responses, 0);
    assert_eq!(stats.capacity_rejections, 0);
    assert_eq!(stats.timeouts, 0);
    assert_eq!(stats.adapter_unavailable, 0);
    assert_eq!(stats.protocol_unsupported, 0);
    assert_eq!(stats.invalid_requests, 0);
    assert_eq!(stats.snapshot_expired, 0);
    assert_eq!(stats.budget_exhausted, 0);
    assert_eq!(stats.internal_faults, 0);
    assert_eq!(stats.circuit_openings, 0);
    assert_eq!(stats.open_circuit_skips, 0);
    assert_eq!(stats.degradation_count, 0);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Closed);
    assert!(runtime.l6_proposal_queue().is_empty());
}

#[test]
fn request_ids_are_unique_bounded_and_scoped_by_the_session_nonce() {
    let root = test_path("ids");
    let mut runtime = file_runtime(&root);
    runtime.set_l6_outbound_session_nonce(9);
    let mut port = DeferredPort::silent(1);
    tick_outbound(&mut runtime, &mut port, 4);

    let submitted = port.submitted();
    assert_eq!(submitted.len(), 3);
    let mut ids: Vec<u64> = submitted.iter().map(|request| request.request_id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 3, "request ids must never repeat");
    for request in &submitted {
        assert_eq!(request.request_id >> 32, 9, "nonce must scope the id");
        assert_eq!(request.protocol_version, L6_OUTBOUND_PROTOCOL_VERSION);
        assert_eq!(request.expected_model_version, 1);
        assert_eq!(
            request.deadline_tick,
            request.issued_tick + L6_OUTBOUND_WINDOW_TICKS
        );
        assert_eq!(request.snapshot_fingerprint, request.snapshot.fingerprint());
    }

    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.lane_ticks, 4);
    assert_eq!(stats.issued_requests, 3);
    assert_eq!(stats.expired_requests, 1);
    assert_eq!(stats.capacity_rejections, 1);
    assert_eq!(stats.admitted_responses, 0);
    assert_eq!(runtime.l6_outbound_pending_len(), 2);
    assert_eq!(runtime.l6_outbound_pending_len(), submitted.len() - 1);
    assert_nothing_was_applied(&runtime);
}

#[test]
fn a_response_that_does_not_match_its_request_changes_nothing() {
    for (label, answer) in [
        ("unknown", Answer::UnknownId),
        ("fingerprint", Answer::WrongFingerprint),
        ("version", Answer::WrongModelVersion),
        ("protocol", Answer::WrongProtocol),
    ] {
        let root = test_path(label);
        let mut runtime = file_runtime(&root);
        let mut port = DeferredPort::new(1)
            .with_answer(answer)
            .answering_only_the_first_request();
        tick_outbound(&mut runtime, &mut port, 2);

        let stats = runtime.l6_outbound_stats();
        assert_eq!(stats.admitted_responses, 0, "{label}");
        assert_eq!(stats.content_faults, 0, "{label}");
        assert_eq!(stats.submit_faults, 0, "{label}");
        match answer {
            Answer::UnknownId => assert_eq!(stats.unknown_responses, 1, "{label}"),
            Answer::WrongFingerprint => assert_eq!(stats.fingerprint_mismatches, 1, "{label}"),
            Answer::WrongModelVersion => assert_eq!(stats.model_version_mismatches, 1, "{label}"),
            Answer::WrongProtocol => {
                assert_eq!(stats.protocol_unsupported_responses, 1, "{label}")
            }
            _ => unreachable!("only mismatch answers belong here"),
        }
        assert_nothing_was_applied(&runtime);
        assert_eq!(
            runtime.l6_outbound_pending_len(),
            2,
            "{label}: a refused frame leaves its request outstanding"
        );
    }
}

#[test]
fn a_response_after_the_window_changes_nothing() {
    let root = test_path("late");
    let mut runtime = file_runtime(&root);
    let mut port = DeferredPort::new(1)
        .with_delay(3)
        .answering_only_the_first_request();
    tick_outbound(&mut runtime, &mut port, 4);

    let submitted = port.submitted();
    assert_eq!(submitted.len(), 3);
    let request_id = submitted[0].request_id;

    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.expired_requests, 1);
    assert_eq!(stats.admitted_responses, 0);
    assert_eq!(stats.duplicate_responses, 1);
    assert_eq!(
        runtime.l6_outbound_terminal_disposition(request_id),
        Some(L6OutboundDisposition::Expired)
    );
    assert_eq!(runtime.l6_outbound_pending_len(), 2);
    assert_nothing_was_applied(&runtime);
}

#[test]
fn a_repeated_response_is_idempotent() {
    let root = test_path("duplicate");
    let mut runtime = file_runtime(&root);
    let mut port = DeferredPort::new(1)
        .with_drafts(2)
        .with_repeats(2)
        .replaying_last_once()
        .answering_only_the_first_request();
    tick_outbound(&mut runtime, &mut port, 4);

    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.admitted_responses, 1);
    assert_eq!(
        stats.duplicate_responses, 3,
        "two repeats in one batch plus one replay in the next"
    );
    assert_eq!(runtime.l6_stats().proposals_submitted, 2);
    assert_eq!(runtime.l6_proposal_queue().active_len(), 2);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Closed);
}

#[test]
fn a_dead_host_never_blocks_the_deterministic_lanes() {
    let baseline_root = test_path("dead-baseline");
    let dead_root = test_path("dead-host");
    let mut baseline = file_runtime(&baseline_root);
    let mut dead = file_runtime(&dead_root);
    let mut placeholder = PlaceholderL6OutboundPort::new();
    let mut silent = DeferredPort::silent(1);

    for index in 0..4u64 {
        let now_ns = index * LANE_PERIOD_NS;
        for runtime in [&mut baseline, &mut dead] {
            runtime
                .inject_world_envelope(WorldInputRequest::other(
                    OBSERVER_ID,
                    0.0,
                    600 + index,
                    77 + index as u32,
                ))
                .expect("valid other envelope");
        }
        baseline.tick_with_outbound_model(now_ns, &mut placeholder);
        dead.tick_with_outbound_model(now_ns, &mut silent);
        baseline.pump();
        dead.pump();
    }

    assert_eq!(baseline.stats(), dead.stats());
    assert_eq!(baseline.audit().len(), dead.audit().len());
    assert_eq!(baseline.l6_circuit_state(), dead.l6_circuit_state());
    assert_eq!(
        read_regular_files(&baseline_root),
        read_regular_files(&dead_root)
    );
    assert!(dead.stats().events_handled > 0, "L0-L5 must still work");
    assert!(dead.l6_proposal_queue().is_empty());

    // A placeholder port never engages the lane, while a real port does, so
    // `l6_ticks`/`evaluations` legitimately differ. The semantic surface must
    // stay clean: no candidate, no fault, no circuit movement, no stable write.
    let l6 = dead.l6_stats();
    assert_eq!(l6.proposals_submitted, 0);
    assert_eq!(l6.successful_evaluations, 0);
    assert_eq!(l6.abstentions, 0);
    assert_eq!(l6.adapter_unavailable, 0);
    assert_eq!(l6.invalid_requests, 0);
    assert_eq!(l6.invalid_responses, 0);
    assert_eq!(l6.capacity_rejections, 0);
    assert_eq!(l6.circuit_openings, 0);
    assert_eq!(l6.open_circuit_skips, 0);
    assert_eq!(l6.degradation_count, 0);
    assert_eq!(dead.l6_circuit_state(), L6CircuitState::Closed);

    let stats = dead.l6_outbound_stats();
    assert_eq!(stats.issued_requests, 3);
    assert_eq!(stats.expired_requests, 1);
    assert_eq!(stats.admitted_responses, 0);
    assert_eq!(stats.submit_faults, 0);
    assert_eq!(stats.content_faults, 0);
    assert_eq!(dead.l6_circuit_state(), L6CircuitState::Closed);
}

#[test]
fn a_refusing_host_drives_the_circuit_and_queues_nothing() {
    let root = test_path("refusing");
    let mut runtime = file_runtime(&root);
    let mut port = DeferredPort::failing(1, L6ModelFaultReason::AdapterUnavailable);
    tick_outbound(&mut runtime, &mut port, 3);

    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.submit_faults, 3);
    assert_eq!(stats.issued_requests, 0);
    assert_eq!(runtime.l6_outbound_pending_len(), 0);
    assert_eq!(runtime.l6_stats().adapter_unavailable, 3);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Open);
    assert!(runtime.l6_proposal_queue().is_empty());
}

#[test]
fn an_admitted_response_is_stamped_out_of_process_and_stays_a_candidate() {
    let baseline_root = test_path("admit-baseline");
    let admitted_root = test_path("admit");
    let mut baseline = file_runtime(&baseline_root);
    let mut runtime = file_runtime(&admitted_root);
    let mut placeholder = PlaceholderL6OutboundPort::new();
    let mut port = DeferredPort::new(1)
        .with_drafts(1)
        .answering_only_the_first_request();
    tick_outbound(&mut baseline, &mut placeholder, 2);
    tick_outbound(&mut runtime, &mut port, 2);

    let submitted = port.submitted();
    assert_eq!(submitted.len(), 2);
    let request = &submitted[0];

    let queue = runtime.l6_proposal_queue();
    assert_eq!(queue.active_len(), 1);
    let envelope = queue.get(1).expect("envelope 1");
    assert_eq!(
        envelope.source,
        L6ProposalSourceCategory::OutOfProcessAdapter
    );
    assert_eq!(envelope.source.code(), 8);
    assert_eq!(envelope.prompt_version, L6_PROMPT_VERSION);
    assert_eq!(envelope.protocol_version, L6_PROTOCOL_VERSION);
    assert_eq!(envelope.model_version, 1);
    assert_eq!(
        envelope.input_snapshot_fingerprint,
        request.snapshot_fingerprint
    );
    assert_eq!(envelope.disposition, L6ProposalDisposition::Pending);

    assert_eq!(runtime.l6_stats().proposals_submitted, 1);
    assert_eq!(runtime.l6_outbound_stats().admitted_responses, 1);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Closed);
    assert_eq!(
        read_regular_files(&baseline_root),
        read_regular_files(&admitted_root),
        "admission alone must not write stable state"
    );
}

#[test]
fn an_admitted_candidate_cannot_be_promoted_from_a_stale_snapshot() {
    let root = test_path("promotion");
    let mut runtime = file_runtime(&root);
    let mut port = DeferredPort::new(1).with_drafts(1);
    tick_outbound(&mut runtime, &mut port, 2);

    let envelope = runtime
        .l6_proposal_queue()
        .get(1)
        .expect("envelope 1")
        .clone();
    assert_eq!(envelope.disposition, L6ProposalDisposition::Pending);

    let current = L6ReadOnlySnapshot::new(
        envelope.created_at_ns,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    );
    assert_ne!(
        current.fingerprint(),
        envelope.input_snapshot_fingerprint,
        "an out-of-process frame is always at least one tick old"
    );

    let before = read_regular_files(&root);
    assert_eq!(
        runtime.promote_memory_proposal(1, 2 * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::SnapshotExpired)
    );
    assert_eq!(read_regular_files(&root), before);
    assert_eq!(
        runtime
            .l6_proposal_queue()
            .get(1)
            .expect("envelope 1")
            .disposition,
        L6ProposalDisposition::Pending
    );
}

#[test]
fn an_unavailable_or_malformed_response_is_a_content_fault() {
    for (label, answer, expected_fault) in [
        (
            "unavailable",
            Answer::Unavailable,
            L6ModelFaultReason::AdapterUnavailable,
        ),
        (
            "empty-proposals",
            Answer::EmptyProposals,
            L6ModelFaultReason::InvalidRequest,
        ),
    ] {
        let root = test_path(label);
        let mut runtime = file_runtime(&root);
        let mut port = DeferredPort::new(1).with_answer(answer).with_drafts(1);
        tick_outbound(&mut runtime, &mut port, 2);

        let stats = runtime.l6_outbound_stats();
        assert_eq!(stats.admitted_responses, 1, "{label}");
        assert_eq!(stats.content_faults, 1, "{label}");
        assert!(runtime.l6_proposal_queue().is_empty(), "{label}");
        assert_eq!(runtime.l6_stats().proposals_submitted, 0, "{label}");
        match expected_fault {
            L6ModelFaultReason::AdapterUnavailable => {
                assert_eq!(runtime.l6_stats().adapter_unavailable, 1, "{label}")
            }
            L6ModelFaultReason::InvalidRequest => {
                assert_eq!(runtime.l6_stats().invalid_requests, 1, "{label}")
            }
            _ => unreachable!("only the two content faults belong here"),
        }
    }
}

#[test]
fn the_default_tick_path_is_unchanged() {
    let baseline_root = test_path("default-baseline");
    let outbound_root = test_path("default-outbound");
    let mut baseline = file_runtime(&baseline_root);
    let mut outbound = file_runtime(&outbound_root);
    let mut placeholder = PlaceholderL6OutboundPort::new();

    for tick in 0..3u64 {
        let now_ns = tick * LANE_PERIOD_NS;
        baseline.tick(now_ns);
        outbound.tick_with_outbound_model(now_ns, &mut placeholder);
    }

    assert_eq!(baseline.l6_stats(), outbound.l6_stats());
    assert_eq!(baseline.stats(), outbound.stats());
    assert_eq!(
        read_regular_files(&baseline_root),
        read_regular_files(&outbound_root)
    );
    assert_eq!(
        baseline.l6_outbound_stats(),
        L6OutboundStats::default(),
        "the default tick must never touch the deferred ledger"
    );
    assert_eq!(
        outbound.l6_outbound_stats(),
        L6OutboundStats {
            lane_ticks: 3,
            ..L6OutboundStats::default()
        }
    );
    assert!(outbound.l6_proposal_queue().is_empty());
}

#[test]
fn the_synchronous_lane_still_evaluates_in_the_same_call() {
    let root = test_path("sync");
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

    runtime.tick(0);

    let stats = runtime.l6_stats();
    assert_eq!(stats.evaluations, 1);
    assert_eq!(stats.successful_evaluations, 1);
    assert_eq!(stats.abstentions, 1);
    assert_eq!(runtime.l6_outbound_stats(), L6OutboundStats::default());
}

#[test]
fn the_deferred_lane_stays_off_network_threads_and_writers() {
    let module = production_source("l6_outbound.rs");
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
            !contains_identifier(&module, forbidden),
            "l6_outbound.rs must not reference {forbidden}"
        );
    }
    for forbidden in [".fasti", "http", "https", "sdk", "api_key"] {
        assert!(
            !module.contains(forbidden),
            "l6_outbound.rs must not contain {forbidden}"
        );
    }
    assert!(
        !module.contains("impl L6ModelPort for"),
        "the deferred port must not implement the synchronous contract"
    );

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

    let frozen = production_source("l6_model.rs");
    assert!(
        frozen.contains("fn evaluate(&mut self, request: &L6ModelRequest)"),
        "the synchronous contract stays frozen"
    );
    assert!(
        frozen.contains("-> Result<L6ModelResponse, L6ModelFaultReason>;"),
        "the synchronous signature stays frozen"
    );

    let runtime_source = production_source("runtime.rs");
    assert!(runtime_source.contains("pub fn tick(&mut self, now_ns: u64) -> TickReport"));
    assert!(runtime_source.contains("pub fn tick_with_outbound_model("));
    assert!(runtime_source.contains("fn run_l6_outbound_lane("));
}

#[test]
fn the_out_of_process_source_code_is_additive() {
    assert_eq!(L6ProposalSourceCategory::OutOfProcessAdapter.code(), 8);
    let proposal_source = production_source("l6_proposal.rs");
    assert!(proposal_source.contains("OutOfProcessAdapter = 8"));

    let provenance_source = production_source("stable_provenance.rs");
    assert!(provenance_source.contains("OutOfProcessAdapter = 14"));
    assert!(provenance_source.contains("14 => Self::OutOfProcessAdapter"));
    assert!(
        provenance_source.contains("_ => return None"),
        "unknown provenance codes must still be refused"
    );
}

#[test]
fn the_port_surface_and_dependency_set_are_unchanged() {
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
        .split_once("[dependencies]")
        .expect("dependencies section")
        .1
        .split_once("\n[")
        .map(|(section, _)| section)
        .unwrap_or_else(|| {
            manifest
                .split_once("[dependencies]")
                .expect("dependencies section")
                .1
        });
    assert!(
        dependencies.trim().is_empty(),
        "fasti-core must stay dependency free: {dependencies}"
    );
}

#[test]
fn the_ledger_bounds_are_published_constants() {
    assert_eq!(L6_OUTBOUND_PROTOCOL_VERSION, 1);
    assert_eq!(L6_OUTBOUND_WINDOW_TICKS, 2);
    assert_eq!(
        fasti_core::L6_MAX_PENDING_REQUESTS,
        2,
        "at most two requests may be outstanding"
    );
    assert_eq!(fasti_core::L6_MAX_TERMINAL_RECORDS, 16);
    assert_eq!(fasti_core::L6_OUTBOUND_DEFAULT_SESSION_NONCE, 0);
    assert_eq!(
        L6OutboundDisposition::Admitted.code(),
        0,
        "admitted is the only disposition that may apply anything"
    );
    for disposition in [
        L6OutboundDisposition::Expired,
        L6OutboundDisposition::UnknownRequest,
        L6OutboundDisposition::FingerprintMismatch,
        L6OutboundDisposition::ModelVersionMismatch,
        L6OutboundDisposition::ProtocolUnsupported,
        L6OutboundDisposition::DuplicateIgnored,
        L6OutboundDisposition::CapacityRejected,
    ] {
        assert!(!disposition.may_apply(), "{disposition:?}");
    }
}

#[test]
fn a_bounded_response_is_admitted_once_and_never_overflows_the_queue() {
    let root = test_path("bounded");
    let mut runtime = file_runtime(&root);
    let mut port = DeferredPort::new(1).with_drafts(3);
    tick_outbound(&mut runtime, &mut port, 2);

    assert_eq!(runtime.l6_proposal_queue().active_len(), 3);
    assert_eq!(runtime.l6_stats().proposals_submitted, 3);
    assert_eq!(runtime.l6_outbound_stats().admitted_responses, 1);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Closed);

    let oversized_root = test_path("oversized");
    let mut oversized = file_runtime(&oversized_root);
    let mut oversized_port = DeferredPort::new(1).with_drafts(33);
    tick_outbound(&mut oversized, &mut oversized_port, 2);
    assert!(oversized.l6_proposal_queue().is_empty());
    assert_eq!(oversized.l6_outbound_stats().content_faults, 1);
    assert_eq!(oversized.l6_stats().invalid_requests, 1);
}
