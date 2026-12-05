//! M48.5 acceptance and static boundary contracts for out-of-process issuance
//! governance: the host concurrency declaration (local-model compatibility) and
//! the cumulative issuance ceiling.
//!
//! Both are additive and opt-in: with nothing declared the frozen M48.1
//! behaviour is preserved exactly. No real model is attached, no connection is
//! opened, no wall clock is read and no psychological property is claimed.

use fasti_core::port_contracts::{all_port_contracts, PortStatus};
use fasti_core::{
    FileGoalStore, FileLearningStore, FileMemoryStore, L6ModelFaultReason, L6ModelHealth,
    L6ModelStatus, L6OutboundModelPort, L6OutboundRequest, L6OutboundResponse, Runtime,
    L6_MAX_PENDING_REQUESTS, L6_OUTBOUND_PROTOCOL_VERSION,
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
        "fasti-m48-5-{label}-{}-{counter}",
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

/// A host that accepts everything and answers nothing, so pending fills up and
/// the issuance bounds are the only thing under test.
#[derive(Debug, Default)]
struct SilentPort {
    submitted: Vec<L6OutboundRequest>,
}

impl L6OutboundModelPort for SilentPort {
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
}

/// A host whose `submit` must never be called again.
#[derive(Debug)]
struct PanicSubmitPort {
    allowed: u64,
    seen: u64,
}

impl L6OutboundModelPort for PanicSubmitPort {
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
        self.seen = self.seen.saturating_add(1);
        if self.seen > self.allowed {
            panic!("issuance must stop once the declared ceiling is reached");
        }
        let _ = request;
        Ok(())
    }

    fn poll(&mut self, _now_tick: u64) -> Vec<L6OutboundResponse> {
        Vec::new()
    }
}

/// Drive the lane until nothing more is issued, or the tick budget runs out.
fn drive(runtime: &mut FileRuntime, port: &mut dyn L6OutboundModelPort, ticks: u64) {
    for tick in 1..=ticks {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, port);
    }
}

#[test]
fn an_undeclared_host_keeps_the_frozen_m48_1_issuance_behaviour() {
    let root = test_path("undeclared");
    let mut runtime = file_runtime(&root);
    let mut port = SilentPort::default();

    assert_eq!(runtime.l6_outbound_host_concurrency(), None);
    assert_eq!(runtime.l6_outbound_max_issued_requests(), None);
    assert_eq!(runtime.l6_outbound_pending_cap(), L6_MAX_PENDING_REQUESTS);
    assert_eq!(L6_MAX_PENDING_REQUESTS, 2);

    // Nothing declared: the frozen bound is never exceeded, and issuance keeps
    // going because expiry frees the slot. This is the verified furnace: a host
    // that never answers does not stop issuance, it only slows it down.
    for tick in 1..=12u64 {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        assert!(
            runtime.l6_outbound_pending_len() <= L6_MAX_PENDING_REQUESTS,
            "the frozen bound must hold on every tick"
        );
    }
    let stats = runtime.l6_outbound_stats();
    assert_eq!(runtime.l6_outbound_pending_len(), 2);
    assert!(
        stats.issued_requests > 2,
        "expiry frees the slot, so issuance continues without any answer"
    );
    assert_eq!(stats.budget_rejections, 0);
    assert!(stats.capacity_rejections > 0);
    assert_eq!(port.submitted.len() as u64, stats.issued_requests);
}

#[test]
fn a_host_serving_one_request_at_a_time_is_never_queued_past_its_bound() {
    let root = test_path("concurrency-one");
    let mut runtime = file_runtime(&root);
    let mut port = SilentPort::default();

    assert_eq!(runtime.set_l6_outbound_host_concurrency(1), 1);
    assert_eq!(runtime.l6_outbound_host_concurrency(), Some(1));
    assert_eq!(runtime.l6_outbound_pending_cap(), 1);

    // Checked on every tick, not just at the end: a single-slot host must never
    // hold a second outstanding request, or the second one queues inside the
    // host, misses the window and is burned for nothing.
    for tick in 1..=12u64 {
        runtime.tick_with_outbound_model(tick * LANE_PERIOD_NS, &mut port);
        assert!(
            runtime.l6_outbound_pending_len() <= 1,
            "a single-slot host must never hold a second outstanding request"
        );
    }

    let stats = runtime.l6_outbound_stats();
    assert_eq!(runtime.l6_outbound_pending_len(), 1);
    assert_eq!(port.submitted.len() as u64, stats.issued_requests);
    // The refusal is the capacity kind, not a budget kind.
    assert!(stats.capacity_rejections > 0);
    assert_eq!(stats.budget_rejections, 0);
    // And it still issues over time, just one at a time.
    assert!(stats.issued_requests >= 2);
}

#[test]
fn a_concurrency_declaration_can_only_narrow_issuance() {
    let root = test_path("concurrency-clamp");
    let mut runtime = file_runtime(&root);

    // Zero is not a legal concurrency; it clamps up to one.
    assert_eq!(runtime.set_l6_outbound_host_concurrency(0), 1);
    assert_eq!(runtime.l6_outbound_pending_cap(), 1);

    // Anything above the frozen bound clamps down to it, so a declaration can
    // never widen issuance past the M48.1 constant.
    for declared in [3usize, 8, usize::MAX] {
        assert_eq!(
            runtime.set_l6_outbound_host_concurrency(declared),
            L6_MAX_PENDING_REQUESTS
        );
        assert_eq!(runtime.l6_outbound_pending_cap(), L6_MAX_PENDING_REQUESTS);
    }
}

#[test]
fn the_issuance_ceiling_stops_issuance_without_any_side_effect() {
    let root = test_path("ceiling");
    let mut runtime = file_runtime(&root);
    // Two submissions are allowed; the third must never reach the host.
    let mut port = PanicSubmitPort {
        allowed: 2,
        seen: 0,
    };

    assert_eq!(runtime.set_l6_outbound_max_issued_requests(2), 2);
    assert_eq!(runtime.l6_outbound_max_issued_requests(), Some(2));

    // Reach the ceiling first, then freeze the observable state.
    drive(&mut runtime, &mut port, 4);
    let stats_at_ceiling = runtime.l6_outbound_stats();
    assert_eq!(stats_at_ceiling.issued_requests, 2);
    assert_eq!(port.seen, 2, "the ceiling is reached after two submissions");

    let circuit_before = runtime.l6_circuit_state();
    let capacity_before = stats_at_ceiling.capacity_rejections;

    // Past the ceiling the lane may never submit again, and nothing the gate
    // itself controls may move. Expiry still runs, so the pending and terminal
    // rings and the derived health view keep moving on their own; those are
    // lane behaviour and are deliberately not asserted here.
    drive(&mut runtime, &mut port, 12);

    assert_eq!(port.seen, 2, "submit must not be called past the ceiling");
    let stats = runtime.l6_outbound_stats();
    assert_eq!(stats.issued_requests, 2, "no request may be created");
    assert!(
        stats.budget_rejections > stats_at_ceiling.budget_rejections,
        "the ceiling must be observable in its own counter"
    );
    assert_eq!(
        stats.capacity_rejections, capacity_before,
        "the ceiling refuses before the capacity check, so that counter is untouched"
    );
    // The ceiling is not a fault: it never opens the circuit.
    assert_eq!(runtime.l6_circuit_state(), circuit_before);
    // And it emits nothing: no event kind at or above the outbound promotion
    // kinds may appear.
    assert!(
        runtime.audit().iter().all(|event| event.kind < 54),
        "a gate refusal is not an audit event"
    );
}

#[test]
fn a_zero_ceiling_stops_issuance_before_the_first_request() {
    let root = test_path("ceiling-zero");
    let mut runtime = file_runtime(&root);
    let mut port = PanicSubmitPort {
        allowed: 0,
        seen: 0,
    };

    assert_eq!(runtime.set_l6_outbound_max_issued_requests(0), 0);
    drive(&mut runtime, &mut port, 6);

    assert_eq!(port.seen, 0, "a zero ceiling must never submit anything");
    assert_eq!(runtime.l6_outbound_stats().issued_requests, 0);
    assert_eq!(runtime.l6_outbound_pending_len(), 0);
    assert!(runtime.l6_outbound_stats().budget_rejections > 0);
}

#[test]
fn both_gates_compose_and_the_tighter_one_wins() {
    let root = test_path("compose");
    let mut runtime = file_runtime(&root);
    let mut port = PanicSubmitPort {
        allowed: 1,
        seen: 0,
    };

    // Concurrency 2 would allow two outstanding requests; the ceiling of one
    // is tighter and must win.
    runtime.set_l6_outbound_host_concurrency(2);
    runtime.set_l6_outbound_max_issued_requests(1);
    drive(&mut runtime, &mut port, 8);

    assert_eq!(port.seen, 1);
    assert_eq!(runtime.l6_outbound_stats().issued_requests, 1);
    assert!(runtime.l6_outbound_stats().budget_rejections > 0);
}

#[test]
fn the_issuance_governance_stays_closed_and_local() {
    // The protocol version is not bumped and the frame schema is untouched:
    // token level accounting would have required both.
    assert_eq!(L6_OUTBOUND_PROTOCOL_VERSION, 1);
    let outbound_source = production_source("l6_outbound.rs");
    assert!(outbound_source.contains("pub const L6_OUTBOUND_PROTOCOL_VERSION: u16 = 1;"));
    let request_block = outbound_source
        .split("pub struct L6OutboundRequest {")
        .nth(1)
        .expect("request struct")
        .split('}')
        .next()
        .expect("request fields");
    let request_fields: Vec<&str> = request_block
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(
        request_fields,
        [
            "protocol_version",
            "request_id",
            "snapshot",
            "snapshot_fingerprint",
            "issued_tick",
            "deadline_tick",
            "expected_model_version",
        ],
        "the request frame must not grow a cost field"
    );

    // A gate refusal is not an audit event: no event kind was added.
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

    // Only the definition, the re-export, the coordinator and the runtime may
    // name the new governance surface.
    let mut referencing = Vec::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        if source.contains("host_concurrency") || source.contains("max_issued_requests") {
            referencing.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    referencing.sort();
    assert_eq!(
        referencing,
        ["l6_coordinator.rs", "l6_outbound.rs", "runtime.rs"]
    );

    // The frozen synchronous model module is untouched. Bare substrings would
    // match `wrapping` / `housekeeping`, so identifiers are matched.
    let frozen = production_source("l6_model.rs");
    assert!(frozen.contains("fn evaluate(&mut self, request: &L6ModelRequest)"));
    assert!(!contains_identifier(&frozen, "host_concurrency"));
    assert!(!contains_identifier(&frozen, "max_issued_requests"));
    assert!(!contains_identifier(&frozen, "budget_rejections"));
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
    assert_eq!(fields.len(), 16);
    assert_eq!(fields[0], "envelope_id");
    assert_eq!(fields[15], "payload");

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

    // The default tick path never declares anything: both gates are opt-in.
    let runtime_source = production_source("runtime.rs");
    for entry in ["pub fn tick(", "pub fn tick_with_outbound_model("] {
        let body = runtime_source
            .split(entry)
            .nth(1)
            .unwrap_or_else(|| panic!("{entry} exists"))
            .split("\n    pub fn ")
            .next()
            .expect("entry body");
        assert!(
            !body.contains("host_concurrency"),
            "{entry} must not declare a concurrency"
        );
        assert!(
            !body.contains("max_issued_requests"),
            "{entry} must not declare a ceiling"
        );
    }

    // The gates refuse before anything is created: no sequence burn, no
    // request, no submit.
    let prepare = outbound_source
        .split("pub fn prepare_request(")
        .nth(1)
        .expect("prepare_request")
        .split("\n    }")
        .next()
        .expect("prepare body");
    let ceiling_check = prepare
        .find("max_issued_requests")
        .expect("ceiling is checked");
    let cap_check = prepare.find("pending_cap()").expect("cap is checked");
    let sequence_burn = prepare
        .find("next_sequence = self.next_sequence.saturating_add(1)")
        .expect("sequence burn");
    assert!(
        ceiling_check < sequence_burn && cap_check < sequence_burn,
        "both gates must refuse before the sequence is burned"
    );
}
