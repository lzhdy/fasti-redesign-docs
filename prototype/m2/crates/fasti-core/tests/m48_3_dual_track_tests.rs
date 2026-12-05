//! M48.3 acceptance and static boundary contracts for the dual-track
//! determinism gate.
//!
//! No real model is attached, no connection is opened, no wall clock is read
//! and no psychological property is claimed. The only questions answered here
//! are: which audit events the out-of-process path may emit, whether model
//! content can reach the audit chain at all, and which static boundaries stay
//! frozen while the gate is added.

use fasti_core::port_contracts::{all_port_contracts, PortStatus};
use fasti_core::stable_provenance::{StableGateReason, StableProvenanceDisposition};
use fasti_core::{
    is_outbound_derived_audit_kind, FileGoalStore, FileLearningStore, FileMemoryStore,
    L6ModelFaultReason, L6ModelHealth, L6ModelRequest, L6ModelResponse, L6ModelStatus,
    L6OutboundModelPort, L6OutboundRequest, L6OutboundResponse, L6ProposalDraft, L6ProposalPayload,
    L6ProposalScope, L6ProposalSourceCategory, L6ReadOnlySnapshot, MemoryKind, Runtime,
    RuntimeMemoryPromotionError, ScriptedL6ModelPort, KIND_MEMORY_PROMOTION_DISPOSITION,
    KIND_OUTBOUND_PROMOTION_DISPOSITION, KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT,
    L6_OUTBOUND_PROTOCOL_VERSION, L6_PROMPT_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const LANE_PERIOD_NS: u64 = 100_000_000;
const EVIDENCE_ID: u64 = 42;
const PARENT_EVENT_ID: u32 = 7;
const FIRST_TOKEN: u64 = 4_242;
const SECOND_TOKEN: u64 = 9_999;

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m48-3-{label}-{}-{counter}",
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

/// Deterministic out-of-process host fixture: it answers every accepted request
/// one deferred-lane tick later with one memory draft whose content token is
/// fixed, so two runs differ only in content.
#[derive(Debug)]
struct AnsweringPort {
    model_version: u64,
    content_token: u64,
    current_tick: u64,
    issued: Vec<(u64, L6OutboundRequest)>,
    answered: Vec<u64>,
    submitted: Vec<L6OutboundRequest>,
}

impl AnsweringPort {
    fn new(model_version: u64, content_token: u64) -> Self {
        Self {
            model_version: model_version.max(1),
            content_token,
            current_tick: 0,
            issued: Vec::new(),
            answered: Vec::new(),
            submitted: Vec::new(),
        }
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
        self.submitted.push(request.clone());
        self.issued.push((self.current_tick, request.clone()));
        Ok(())
    }

    fn poll(&mut self, now_tick: u64) -> Vec<L6OutboundResponse> {
        self.current_tick = now_tick;
        let due: Vec<L6OutboundRequest> = self
            .issued
            .iter()
            .filter(|(issued_tick, request)| {
                !self.answered.contains(&request.request_id)
                    && now_tick >= issued_tick.saturating_add(1)
            })
            .map(|(_, request)| request.clone())
            .collect();
        let mut frames = Vec::new();
        for request in due {
            self.answered.push(request.request_id);
            frames.push(L6OutboundResponse::proposals(
                &request,
                self.model_version,
                L6ModelHealth::Healthy,
                vec![memory_draft(self.content_token, 1_000_000_000)],
            ));
        }
        frames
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

/// One audit event flattened into comparable fields, in the order the chain
/// hashes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AuditRow {
    id: u32,
    time_ns: u64,
    source: u16,
    target: u16,
    kind: u16,
    payload: [u64; 4],
    parents: [u32; 2],
    parent_len: u8,
}

fn audit_rows(runtime: &FileRuntime) -> Vec<AuditRow> {
    runtime
        .audit()
        .iter()
        .map(|event| {
            let mut parents = [0u32; 2];
            for (slot, parent) in parents.iter_mut().zip(event.parents.iter()) {
                *slot = *parent;
            }
            AuditRow {
                id: event.id,
                time_ns: event.time_ns,
                source: event.source,
                target: event.target,
                kind: event.kind,
                payload: event.payload.0,
                parents,
                parent_len: event.parent_len,
            }
        })
        .collect()
}

fn kinds_since<P: fasti_core::L6ModelPort>(
    runtime: &Runtime<FileMemoryStore, FileGoalStore, FileLearningStore, P>,
    from: usize,
) -> Vec<u16> {
    runtime
        .audit()
        .iter()
        .skip(from)
        .map(|event| event.kind)
        .collect()
}

/// Run one outbound promotion with a fixed content token and return the audit
/// stream, the memory content and the envelope id.
fn outbound_run(label: &str, content_token: u64) -> (Vec<AuditRow>, FileRuntime, u64) {
    let root = test_path(label);
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3, content_token);
    let (envelope_id, _request) = first_outbound_envelope(&mut runtime, &mut port);
    runtime
        .promote_outbound_memory_proposal(envelope_id, 8 * LANE_PERIOD_NS)
        .expect("an admitted out-of-process candidate is promotable");
    let rows = audit_rows(&runtime);
    (rows, runtime, envelope_id)
}

#[test]
fn same_structure_with_different_content_yields_an_identical_audit_stream() {
    let (first_rows, first_runtime, first_envelope) = outbound_run("content-a", FIRST_TOKEN);
    let (second_rows, second_runtime, second_envelope) = outbound_run("content-b", SECOND_TOKEN);

    assert_eq!(first_envelope, second_envelope);
    assert_eq!(
        first_rows, second_rows,
        "the audit chain must not depend on model content"
    );
    assert!(!first_rows.is_empty());

    // The two runs really did differ in what entered memory.
    assert!(first_runtime.memory().contains_content(FIRST_TOKEN));
    assert!(!first_runtime.memory().contains_content(SECOND_TOKEN));
    assert!(second_runtime.memory().contains_content(SECOND_TOKEN));
    assert!(!second_runtime.memory().contains_content(FIRST_TOKEN));
}

#[test]
fn every_outbound_disposition_stays_inside_the_closed_kind_set() {
    // Accepted.
    let root = test_path("closed-accepted");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3, FIRST_TOKEN);
    let (envelope_id, _request) = first_outbound_envelope(&mut runtime, &mut port);
    let before = runtime.audit().len();
    runtime
        .promote_outbound_memory_proposal(envelope_id, 8 * LANE_PERIOD_NS)
        .expect("promotable");
    let accepted = kinds_since(&runtime, before);
    assert_eq!(
        accepted.len(),
        2,
        "one disposition plus one dual fingerprint"
    );
    assert!(accepted.contains(&KIND_OUTBOUND_PROMOTION_DISPOSITION));
    assert!(accepted.contains(&KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT));

    // Already terminal: no event at all is still inside the closed set.
    let before = runtime.audit().len();
    assert_eq!(
        runtime.promote_outbound_memory_proposal(envelope_id, 8 * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::AlreadyTerminal)
    );
    assert!(kinds_since(&runtime, before).is_empty());

    // Held / rejected / countered on out-of-process envelopes.
    for (label, action) in [
        ("closed-held", 0u8),
        ("closed-rejected", 1),
        ("closed-countered", 2),
    ] {
        let root = test_path(label);
        let mut runtime = file_runtime(&root);
        let mut port = AnsweringPort::new(3, FIRST_TOKEN);
        let (envelope_id, _request) = first_outbound_envelope(&mut runtime, &mut port);
        let before = runtime.audit().len();
        match action {
            0 => {
                runtime
                    .hold_memory_proposal(envelope_id, StableGateReason::MissingEvidence)
                    .expect("held");
            }
            1 => {
                runtime
                    .reject_memory_proposal(envelope_id, StableGateReason::MissingEvidence)
                    .expect("rejected");
            }
            _ => {
                runtime
                    .counter_memory_proposal(
                        envelope_id,
                        StableGateReason::MissingEvidence,
                        vec![EVIDENCE_ID],
                    )
                    .expect("countered");
            }
        }
        let kinds = kinds_since(&runtime, before);
        assert_eq!(kinds.len(), 1, "{label} records exactly one disposition");
        assert_eq!(kinds[0], KIND_OUTBOUND_PROMOTION_DISPOSITION);
        assert_eq!(runtime.memory().len(), 0);
    }

    // Duplicate content on the out-of-process path.
    let root = test_path("closed-duplicate");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3, FIRST_TOKEN);
    let (first_envelope, _request) = first_outbound_envelope(&mut runtime, &mut port);
    runtime
        .promote_outbound_memory_proposal(first_envelope, 8 * LANE_PERIOD_NS)
        .expect("the first candidate is promotable");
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
    let second_envelope = second_envelope.expect("a second candidate was queued");
    let before = runtime.audit().len();
    assert_eq!(
        runtime
            .promote_outbound_memory_proposal(second_envelope, (second_tick + 4) * LANE_PERIOD_NS),
        Err(RuntimeMemoryPromotionError::DuplicateExperience)
    );
    let kinds = kinds_since(&runtime, before);
    assert_eq!(kinds, [KIND_OUTBOUND_PROMOTION_DISPOSITION]);
}

#[test]
fn the_synchronous_path_still_records_kind_49_and_never_an_outbound_kind() {
    let root = test_path("sync-kind");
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
        vec![memory_draft(FIRST_TOKEN, 1_000_000_000)],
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

    let before = runtime.audit().len();
    runtime
        .promote_memory_proposal(envelope_id, 0)
        .expect("the synchronous candidate is promotable");
    let kinds = kinds_since(&runtime, before);
    assert_eq!(kinds, [KIND_MEMORY_PROMOTION_DISPOSITION]);
    assert!(runtime
        .audit()
        .iter()
        .all(|event| !is_outbound_derived_audit_kind(event.kind)));

    // The payload shape of the synchronous kind is unchanged.
    let event = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_MEMORY_PROMOTION_DISPOSITION)
        .last()
        .expect("disposition event");
    assert_eq!(event.payload.word(0), envelope_id);
    assert_eq!(
        event.payload.word(1),
        u64::from(StableProvenanceDisposition::Accepted.code())
    );
    assert_eq!(
        event.payload.word(2),
        u64::from(StableGateReason::None.code())
    );
}

#[test]
fn an_outbound_disposition_keeps_the_payload_shape_of_the_synchronous_kind() {
    let root = test_path("payload-shape");
    let mut runtime = file_runtime(&root);
    let mut port = AnsweringPort::new(3, FIRST_TOKEN);
    let (envelope_id, _request) = first_outbound_envelope(&mut runtime, &mut port);
    runtime
        .promote_outbound_memory_proposal(envelope_id, 8 * LANE_PERIOD_NS)
        .expect("promotable");

    let event = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_OUTBOUND_PROMOTION_DISPOSITION)
        .last()
        .expect("outbound disposition event");
    assert_eq!(event.payload.word(0), envelope_id);
    assert_eq!(
        event.payload.word(1),
        u64::from(StableProvenanceDisposition::Accepted.code())
    );
    assert_eq!(
        event.payload.word(2),
        u64::from(StableGateReason::None.code())
    );
    assert_ne!(event.payload.word(3), 0, "the memory id is recorded");
}

#[test]
fn no_outbound_derived_payload_word_carries_the_content_token() {
    for token in [FIRST_TOKEN, SECOND_TOKEN] {
        let (rows, runtime, _envelope_id) = outbound_run("payload-token", token);
        assert!(runtime.memory().contains_content(token));
        let derived = [
            token,
            token ^ u64::MAX,
            token.wrapping_mul(31),
            token.rotate_left(17),
            token.rotate_right(9),
        ];
        for row in &rows {
            for word in row.payload {
                assert!(
                    !derived.contains(&word),
                    "payload word {word} must not be derived from content token {token}"
                );
            }
        }
    }
}

#[test]
fn the_default_tick_path_never_emits_an_outbound_derived_event() {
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
    for tick in 0..8 {
        runtime.tick(tick * LANE_PERIOD_NS);
    }
    assert!(runtime
        .audit()
        .iter()
        .all(|event| !is_outbound_derived_audit_kind(event.kind)));
}

#[test]
fn the_closed_set_accepts_only_the_two_outbound_kinds() {
    assert!(is_outbound_derived_audit_kind(
        KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT
    ));
    assert!(is_outbound_derived_audit_kind(
        KIND_OUTBOUND_PROMOTION_DISPOSITION
    ));
    assert_eq!(KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT, 54);
    assert_eq!(KIND_OUTBOUND_PROMOTION_DISPOSITION, 55);
    assert_eq!(KIND_MEMORY_PROMOTION_DISPOSITION, 49);

    for kind in 0..=64u16 {
        let expected = kind == 54 || kind == 55;
        assert_eq!(
            is_outbound_derived_audit_kind(kind),
            expected,
            "kind {kind} must be classified structurally"
        );
    }
    for kind in [u16::MAX, 49, 53, 0] {
        assert!(!is_outbound_derived_audit_kind(kind));
    }

    // The predicate body may only name the two closed constants.
    let event_source = production_source("event.rs");
    let body = event_source
        .split("pub const fn is_outbound_derived_audit_kind(kind: u16) -> bool {")
        .nth(1)
        .expect("predicate body")
        .split('}')
        .next()
        .expect("predicate body end");
    let named: Vec<&str> = body
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|token| token.starts_with("KIND_"))
        .collect();
    assert_eq!(
        named,
        [
            "KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT",
            "KIND_OUTBOUND_PROMOTION_DISPOSITION"
        ]
    );
}

#[test]
fn the_dual_track_gate_keeps_every_frozen_boundary() {
    // Event kinds only grew by 55, and 54/55 are the only kinds at or above 54.
    let event_source = production_source("event.rs");
    let mut kinds: Vec<(String, u16)> = Vec::new();
    for line in event_source.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pub const KIND_") {
            let (name, value) = rest.split_once(": u16 = ").expect("kind constant");
            let value = value
                .trim_end_matches(';')
                .parse::<u16>()
                .expect("kind value");
            kinds.push((name.to_owned(), value));
        }
    }
    assert!(!kinds.is_empty());
    let highest = kinds.iter().map(|(_, value)| *value).max().unwrap();
    assert_eq!(highest, 55, "55 is the newest event kind");
    let at_or_above_54: Vec<u16> = kinds
        .iter()
        .map(|(_, value)| *value)
        .filter(|value| *value >= 54)
        .collect();
    assert_eq!(at_or_above_54, [54, 55]);
    assert_eq!(
        kinds
            .iter()
            .filter(|(_, value)| *value == 55)
            .map(|(name, _)| name.as_str())
            .collect::<Vec<&str>>(),
        ["OUTBOUND_PROMOTION_DISPOSITION"]
    );

    // Only the definition, the re-export and the recorder may name the new kind.
    let mut referencing = Vec::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        if source.contains("KIND_OUTBOUND_PROMOTION_DISPOSITION") {
            referencing.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    referencing.sort();
    assert_eq!(referencing, ["event.rs", "lib.rs", "runtime.rs"]);

    // The frozen model module is untouched.
    let frozen = production_source("l6_model.rs");
    assert!(frozen.contains("fn evaluate(&mut self, request: &L6ModelRequest)"));
    assert!(frozen.contains("-> Result<L6ModelResponse, L6ModelFaultReason>;"));
    assert!(!frozen.contains("OUTBOUND_PROMOTION"));

    // The stable envelope keeps exactly its fields.
    let proposal_source = production_source("l6_proposal.rs");
    let envelope_block = proposal_source
        .split("pub struct L6ProposalEnvelope {")
        .nth(1)
        .expect("envelope struct")
        .split('}')
        .next()
        .expect("envelope fields");
    let fields: Vec<&str> = envelope_block
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(
        fields,
        [
            "envelope_id",
            "rollback_id",
            "source",
            "protocol_version",
            "prompt_version",
            "model_version",
            "input_snapshot_fingerprint",
            "evidence_refs",
            "parent_event_id",
            "confidence_bp",
            "scope",
            "created_at_ns",
            "ttl_ns",
            "expires_at_ns",
            "disposition",
            "payload",
        ]
    );

    // Ports, placeholders and the dependency set are unchanged.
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

    // The recorder decides structurally, not by a call-site flag.
    let runtime_source = production_source("runtime.rs");
    let after_recorder = runtime_source
        .split("fn record_promotion_audit(")
        .nth(1)
        .expect("recorder");
    let signature = after_recorder
        .split('{')
        .next()
        .expect("recorder signature");
    let body = after_recorder
        .split("\n    }")
        .next()
        .expect("recorder body");
    assert!(body.contains("envelope.source == L6ProposalSourceCategory::OutOfProcessAdapter"));
    assert!(body.contains("KIND_OUTBOUND_PROMOTION_DISPOSITION"));
    assert!(body.contains("KIND_MEMORY_PROMOTION_DISPOSITION"));
    for parameter in ["origin", "flag", "is_outbound", "outbound"] {
        assert!(
            !contains_identifier(signature, parameter),
            "the recorder must not take a {parameter} parameter"
        );
    }
}
