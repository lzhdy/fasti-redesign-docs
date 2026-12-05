//! M48.4.0 acceptance and static boundary contracts for the two pre-works of
//! the real-host milestone: the active host probe (ping) and its zero-side-
//! effect guarantee.
//!
//! No real model is attached, no connection is opened, no wall clock is read
//! and no psychological property is claimed. The only questions answered here
//! are: does a probe ever reach the host without a bound session, what may a
//! probe change, and which static boundaries stay frozen while it is added.

use fasti_core::port_contracts::{all_port_contracts, PortStatus};
use fasti_core::{
    FileGoalStore, FileLearningStore, FileMemoryStore, L6ModelFaultReason, L6ModelHealth,
    L6ModelStatus, L6OutboundModelPort, L6OutboundPingOutcome, L6OutboundRequest,
    L6OutboundResponse, L6OutboundSessionOutcome, Runtime, L6_OUTBOUND_DEFAULT_SESSION_NONCE,
    L6_OUTBOUND_PROTOCOL_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const LANE_PERIOD_NS: u64 = 100_000_000;
const HOST_MODEL_VERSION: u64 = 3;

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m48-4-0-{label}-{}-{counter}",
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

/// A host that reports a fixed probe outcome and never answers a request.
/// It records how often it was probed and how often it was submitted to.
#[derive(Debug)]
struct ProbePort {
    outcome: L6OutboundPingOutcome,
    probes: u64,
    submitted: Vec<L6OutboundRequest>,
}

impl ProbePort {
    fn new(outcome: L6OutboundPingOutcome) -> Self {
        Self {
            outcome,
            probes: 0,
            submitted: Vec::new(),
        }
    }
}

impl L6OutboundModelPort for ProbePort {
    fn protocol_version(&self) -> u16 {
        L6_OUTBOUND_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        HOST_MODEL_VERSION
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_OUTBOUND_PROTOCOL_VERSION,
            model_version: HOST_MODEL_VERSION,
            health: L6ModelHealth::Degraded,
            fault_reason: None,
        }
    }

    fn submit(&mut self, request: &L6OutboundRequest) -> Result<(), L6ModelFaultReason> {
        self.submitted.push(request.clone());
        Ok(())
    }

    fn poll(&mut self, _now_tick: u64) -> Vec<L6OutboundResponse> {
        Vec::new()
    }

    fn ping(&mut self, _now_tick: u64) -> L6OutboundPingOutcome {
        self.probes = self.probes.saturating_add(1);
        self.outcome
    }
}

/// A port that must never be probed: any probe call fails the test.
#[derive(Debug)]
struct PanicProbePort;

impl L6OutboundModelPort for PanicProbePort {
    fn protocol_version(&self) -> u16 {
        L6_OUTBOUND_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        HOST_MODEL_VERSION
    }

    fn status(&self) -> L6ModelStatus {
        L6ModelStatus {
            protocol_version: L6_OUTBOUND_PROTOCOL_VERSION,
            model_version: HOST_MODEL_VERSION,
            health: L6ModelHealth::Degraded,
            fault_reason: None,
        }
    }

    fn submit(&mut self, _request: &L6OutboundRequest) -> Result<(), L6ModelFaultReason> {
        Ok(())
    }

    fn poll(&mut self, _now_tick: u64) -> Vec<L6OutboundResponse> {
        Vec::new()
    }

    fn ping(&mut self, _now_tick: u64) -> L6OutboundPingOutcome {
        panic!("an unbound session must never reach the host");
    }
}

/// Everything a probe is forbidden to change, captured in one comparable value.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SideEffects {
    pending_len: usize,
    issued_requests: u64,
    session_accepts: u64,
    session_rejections: u64,
    session_model_version: u64,
    circuit_state: u8,
    host_health: u16,
    audit_len: usize,
    proposal_queue_len: usize,
    memory_len: usize,
    goal_len: usize,
    learning_len: usize,
    pending_ids: Vec<u64>,
}

fn side_effects(runtime: &FileRuntime) -> SideEffects {
    let stats = runtime.l6_outbound_stats();
    SideEffects {
        pending_len: runtime.l6_outbound_pending_len(),
        issued_requests: stats.issued_requests,
        session_accepts: stats.session_accepts,
        session_rejections: stats.session_rejections,
        session_model_version: runtime.l6_outbound_session_model_version(),
        circuit_state: runtime.l6_circuit_state().code(),
        host_health: runtime.l6_outbound_host_health().code(),
        audit_len: runtime.audit().len(),
        proposal_queue_len: runtime.l6_proposal_queue().pending_ids().len(),
        memory_len: runtime.memory().len(),
        goal_len: runtime.goals().len(),
        learning_len: runtime.learning().len(),
        pending_ids: runtime.l6_proposal_queue().pending_ids(),
    }
}

fn bind_session(runtime: &mut FileRuntime) {
    let outcome =
        runtime.begin_l6_outbound_session(L6_OUTBOUND_PROTOCOL_VERSION, HOST_MODEL_VERSION, 7);
    assert_eq!(outcome, L6OutboundSessionOutcome::Accepted);
}

#[test]
fn a_probe_without_a_bound_session_never_reaches_the_host() {
    let root = test_path("not-bound");
    let mut runtime = file_runtime(&root);
    let mut port = PanicProbePort;

    // The default nonce is 0, so no session is bound.
    assert_eq!(
        runtime.l6_outbound_stats().session_accepts,
        0,
        "the fixture must start without a handshake"
    );
    let before = side_effects(&runtime);
    let outcome = runtime.probe_l6_outbound_host(&mut port, 1);

    assert_eq!(outcome, L6OutboundPingOutcome::NotBound);
    assert!(!outcome.reached_host());
    assert_eq!(side_effects(&runtime), before);

    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.pings_not_bound, 1);
    assert_eq!(stats.pings_issued, 0);
    assert_eq!(stats.pings_answered, 0);
    assert_eq!(stats.pings_refused, 0);
    assert_eq!(stats.pings_unanswered, 0);
    assert_eq!(stats.pings_unsupported, 0);
}

#[test]
fn every_probe_outcome_moves_only_its_own_counter() {
    for outcome in [
        L6OutboundPingOutcome::Answered,
        L6OutboundPingOutcome::Refused,
        L6OutboundPingOutcome::Unanswered,
        L6OutboundPingOutcome::Unsupported,
    ] {
        let root = test_path("outcome");
        let mut runtime = file_runtime(&root);
        bind_session(&mut runtime);
        // Let the lane issue once so there is real pending state to protect.
        let mut warmup = ProbePort::new(L6OutboundPingOutcome::Answered);
        for tick in 1..=8u64 {
            runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut warmup);
            if runtime.l6_outbound_stats().issued_requests > 0 {
                break;
            }
        }
        assert!(runtime.l6_outbound_stats().issued_requests > 0);
        let mut port = ProbePort::new(outcome);

        let before = side_effects(&runtime);
        let probes_before = port.probes;
        let observed = runtime.probe_l6_outbound_host(&mut port, 2);

        assert_eq!(observed, outcome);
        assert_eq!(port.probes, probes_before + 1, "the host was probed once");
        assert!(observed.reached_host());
        assert_eq!(
            side_effects(&runtime),
            before,
            "a probe must change nothing but its own counters ({outcome:?})"
        );

        let stats = runtime.l6_outbound_stats();
        assert_eq!(stats.pings_issued, 1);
        assert_eq!(
            stats.pings_answered,
            u64::from(outcome == L6OutboundPingOutcome::Answered)
        );
        assert_eq!(
            stats.pings_refused,
            u64::from(outcome == L6OutboundPingOutcome::Refused)
        );
        assert_eq!(
            stats.pings_unanswered,
            u64::from(outcome == L6OutboundPingOutcome::Unanswered)
        );
        assert_eq!(
            stats.pings_unsupported,
            u64::from(outcome == L6OutboundPingOutcome::Unsupported)
        );
        assert_eq!(stats.pings_not_bound, 0);
        assert_eq!(stats.session_accepts, 1);
    }
}

#[test]
fn a_probe_neither_emits_an_audit_event_nor_moves_the_circuit_or_health() {
    let root = test_path("no-audit");
    let mut runtime = file_runtime(&root);
    bind_session(&mut runtime);
    let mut warmup = ProbePort::new(L6OutboundPingOutcome::Answered);
    for tick in 1..=8u64 {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut warmup);
        if runtime.l6_outbound_stats().issued_requests > 0 {
            break;
        }
    }
    assert!(runtime.l6_outbound_stats().issued_requests > 0);

    let audit_before = runtime.audit().len();
    let circuit_before = runtime.l6_circuit_state();
    let health_before = runtime.l6_outbound_host_health();
    let stats_before = runtime.l6_outbound_stats();

    let mut port = ProbePort::new(L6OutboundPingOutcome::Unanswered);
    for tick in 0..8u64 {
        assert_eq!(
            runtime.probe_l6_outbound_host(&mut port, tick),
            L6OutboundPingOutcome::Unanswered
        );
    }

    assert_eq!(
        runtime.audit().len(),
        audit_before,
        "a probe emits no event"
    );
    assert_eq!(runtime.l6_circuit_state(), circuit_before);
    assert_eq!(runtime.l6_outbound_host_health(), health_before);
    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.pings_issued, 8);
    assert_eq!(stats.pings_unanswered, 8);
    // Every counter that is not a probe counter is untouched.
    assert_eq!(stats.issued_requests, stats_before.issued_requests);
    assert_eq!(stats.submit_faults, stats_before.submit_faults);
    assert_eq!(stats.content_faults, stats_before.content_faults);
    assert_eq!(stats.expired_requests, stats_before.expired_requests);
    assert_eq!(stats.admitted_responses, stats_before.admitted_responses);
    assert_eq!(stats.lane_ticks, stats_before.lane_ticks);
}

#[test]
fn probing_does_not_consume_the_issuance_budget() {
    // Run A: no probe at all. Run B: probe before every lane tick.
    let run = |label: &str, probe: bool| {
        let root = test_path(label);
        let mut runtime = file_runtime(&root);
        bind_session(&mut runtime);
        let mut port = ProbePort::new(L6OutboundPingOutcome::Answered);
        for tick in 1..=6u64 {
            if probe {
                runtime.probe_l6_outbound_host(&mut port, tick);
            }
            runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        }
        let stats = runtime.l6_outbound_stats();
        (
            stats.issued_requests,
            runtime.l6_outbound_pending_len(),
            port.submitted
                .iter()
                .map(|request| request.request_id)
                .collect::<Vec<u64>>(),
            runtime.l6_outbound_host_health().code(),
        )
    };

    let quiet = run("budget-quiet", false);
    let probed = run("budget-probed", true);

    assert_eq!(
        quiet, probed,
        "probing must not change what is issued, how much is pending, the request ids or the health view"
    );
    assert!(quiet.0 > 0, "the fixture must actually issue something");
    assert!(quiet.2.len() >= 2, "more than one request must be compared");
}

#[test]
fn the_probe_contract_stays_closed_and_local() {
    // The closed outcome set is exactly five values with fixed codes.
    let outbound_source = production_source("l6_outbound.rs");
    let outcome_block = outbound_source
        .split("pub enum L6OutboundPingOutcome {")
        .nth(1)
        .expect("ping outcome enum")
        .split('}')
        .next()
        .expect("ping outcome variants");
    let variants: Vec<(String, u16)> = outcome_block
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_suffix(','))
        .filter_map(|line| line.split_once(" = "))
        .map(|(name, value)| (name.to_owned(), value.parse::<u16>().expect("outcome code")))
        .collect();
    let expected: Vec<(String, u16)> = vec![
        ("Answered".to_owned(), 0),
        ("Refused".to_owned(), 1),
        ("Unanswered".to_owned(), 2),
        ("Unsupported".to_owned(), 3),
        ("NotBound".to_owned(), 4),
    ];
    assert_eq!(variants, expected);
    for (name, code) in &variants {
        let parsed = L6OutboundPingOutcome::from_code(*code).expect("known code");
        assert_eq!(parsed.code(), *code, "{name} round-trips");
        assert_eq!(
            parsed.reached_host(),
            *name != "NotBound",
            "{name} reach flag"
        );
    }
    assert_eq!(L6OutboundPingOutcome::from_code(5), None);
    assert_eq!(L6OutboundPingOutcome::from_code(u16::MAX), None);

    // The trait method has a default implementation, so existing ports keep
    // compiling and report `Unsupported`.
    let trait_block = outbound_source
        .split("pub trait L6OutboundModelPort {")
        .nth(1)
        .expect("port trait")
        .split("\n}")
        .next()
        .expect("trait body");
    assert!(trait_block.contains("fn ping(&mut self, _now_tick: u64) -> L6OutboundPingOutcome {"));
    assert!(trait_block.contains("L6OutboundPingOutcome::Unsupported"));

    // The protocol version is not bumped and the frame schema is untouched.
    assert_eq!(L6_OUTBOUND_PROTOCOL_VERSION, 1);
    assert_eq!(L6_OUTBOUND_DEFAULT_SESSION_NONCE, 0);
    assert!(outbound_source.contains("pub const L6_OUTBOUND_PROTOCOL_VERSION: u16 = 1;"));

    // A probe is not an audit event: no event kind was added.
    let event_source = production_source("event.rs");
    let mut kinds: Vec<u16> = Vec::new();
    for line in event_source.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pub const KIND_") {
            let value = rest
                .split_once(": u16 = ")
                .expect("kind constant")
                .1
                .trim_end_matches(';')
                .parse::<u16>()
                .expect("kind value");
            kinds.push(value);
        }
    }
    assert_eq!(kinds.iter().copied().max().unwrap(), 55);

    // Only the definition, the re-export, the coordinator and the runtime
    // entry point may name the probe outcome.
    let mut referencing = Vec::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        if source.contains("L6OutboundPingOutcome") {
            referencing.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    referencing.sort();
    assert_eq!(
        referencing,
        [
            "l6_coordinator.rs",
            "l6_outbound.rs",
            "lib.rs",
            "runtime.rs"
        ]
    );

    // The frozen synchronous model module is untouched.
    let frozen = production_source("l6_model.rs");
    assert!(frozen.contains("fn evaluate(&mut self, request: &L6ModelRequest)"));
    // 裸子串会把 `wrapping` / `housekeeping` 误判成 `ping`，必须按标识符匹配。
    assert!(!contains_identifier(&frozen, "ping"));
    assert!(!contains_identifier(&frozen, "L6OutboundPingOutcome"));
    assert!(!contains_identifier(&frozen, "probe"));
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

    // The probe module still contains no blocking, no wall clock, no network
    // and no stable-state write.
    for token in [
        "std::fs",
        "std::thread",
        "std::time",
        "Instant",
        "SystemTime",
        ".fasti",
        "http",
        "async",
        "await",
        "tokio",
        "reqwest",
        "hyper",
        "sdk",
        "String",
        "score",
    ] {
        assert!(
            !outbound_source.contains(token),
            "l6_outbound.rs must not contain {token}"
        );
    }

    // The default tick path never probes: only the explicit entry point may
    // name the probe.
    let runtime_source = production_source("runtime.rs");
    assert_eq!(
        runtime_source.matches("outbound_probe_host(").count(),
        1,
        "exactly one probe call site"
    );
    assert_eq!(
        runtime_source
            .matches("pub fn probe_l6_outbound_host(")
            .count(),
        1,
        "exactly one public probe entry point"
    );
    for entry in ["pub fn tick(", "pub fn tick_with_outbound_model("] {
        let body = runtime_source
            .split(entry)
            .nth(1)
            .unwrap_or_else(|| panic!("{entry} exists"))
            .split("\n    pub fn ")
            .next()
            .expect("entry body");
        assert!(
            !body.contains("probe"),
            "{entry} must never probe on its own"
        );
    }

    // A probe is not an authorisation: the probe entry point must not mention
    // the circuit breaker or the health derivation.
    let probe_entry = runtime_source
        .split("pub fn probe_l6_outbound_host(")
        .nth(1)
        .expect("probe entry")
        .split("\n    }")
        .next()
        .expect("probe entry body");
    assert!(!contains_identifier(probe_entry, "circuit"));
    assert!(!contains_identifier(probe_entry, "host_health"));
    assert!(!contains_identifier(probe_entry, "on_failure"));
    assert!(!contains_identifier(probe_entry, "on_success"));
    assert!(!contains_identifier(probe_entry, "audit"));
}
