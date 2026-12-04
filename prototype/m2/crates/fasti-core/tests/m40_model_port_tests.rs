//! M40.5 ModelPort authority, isolation and deterministic replay contracts.
//!
//! These tests treat L6 outputs as volatile candidate data only. They do not
//! assign psychological labels and do not grant proposals stable-state,
//! execution, self-model, or relationship authority.

use fasti_core::{
    BoundedL6ProposalQueue, Event, FileGoalStore, FileLearningStore, FileMemoryStore,
    GoalStorePort, L6CircuitState, L6ModelFaultReason, L6ModelHealth, L6ModelPort, L6ModelRequest,
    L6ModelResponse, L6ProposalDisposition, L6ProposalDraft, L6ProposalPayload, L6ProposalScope,
    L6ProposalSourceCategory, L6ReadOnlySnapshot, L6RuntimeStats, LearningStorePort,
    MemoryStorePort, Runtime, ScriptedL6ModelPort, L6_MODEL_VERSION_NOT_APPLICABLE,
    L6_PROMPT_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
const LANE_PERIOD_NS: u64 = 100_000_000;

fn test_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m40-model-port-{label}-{}-{counter}",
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

fn runtime_request<S, G, L>(runtime: &Runtime<S, G, L>) -> L6ModelRequest
where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: LearningStorePort,
{
    let snapshot = L6ReadOnlySnapshot::new(
        0,
        runtime.snapshot(),
        runtime.self_model_snapshot(),
        runtime.other_model_snapshot(),
        runtime.social_mirror_snapshot(),
    );
    L6ModelRequest::new(snapshot, 2, 1)
}

fn stamped_test_draft(ttl_ns: u64) -> L6ProposalDraft {
    L6ProposalDraft {
        source: L6ProposalSourceCategory::ReplayAdapter,
        prompt_version: 99,
        model_version: 99,
        input_snapshot_fingerprint: 0,
        evidence_refs: Vec::new(),
        parent_event_id: 0,
        confidence_bp: 5_000,
        scope: L6ProposalScope::CurrentTick,
        ttl_ns,
        payload: L6ProposalPayload::Abstain { reason_code: 0 },
    }
}

fn queue_draft(ttl_ns: u64) -> L6ProposalDraft {
    let mut draft = stamped_test_draft(ttl_ns);
    draft.prompt_version = L6_PROMPT_VERSION;
    draft.model_version = 1;
    draft.input_snapshot_fingerprint = 7;
    draft
}

fn proposal_response<S, G, L>(
    runtime: &Runtime<S, G, L>,
    drafts: Vec<L6ProposalDraft>,
) -> L6ModelResponse
where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: LearningStorePort,
{
    let request = runtime_request(runtime);
    L6ModelResponse::proposals(&request, 1, L6ModelHealth::Healthy, drafts)
}

#[derive(Debug)]
struct CapacityModelPort {
    model_version: u64,
    calls: u64,
}

impl CapacityModelPort {
    fn new() -> Self {
        Self {
            model_version: 1,
            calls: 0,
        }
    }
}

impl L6ModelPort for CapacityModelPort {
    fn protocol_version(&self) -> u16 {
        fasti_core::L6_PROTOCOL_VERSION
    }

    fn model_version(&self) -> u64 {
        self.model_version
    }

    fn status(&self) -> fasti_core::L6ModelStatus {
        fasti_core::L6ModelStatus {
            protocol_version: self.protocol_version(),
            model_version: self.model_version,
            health: L6ModelHealth::Degraded,
            fault_reason: None,
        }
    }

    fn evaluate(
        &mut self,
        request: &L6ModelRequest,
    ) -> Result<L6ModelResponse, L6ModelFaultReason> {
        self.calls = self.calls.saturating_add(1);
        let draft_count = if self.calls == 1 {
            fasti_core::L6_MAX_PROPOSALS
        } else {
            1
        };
        Ok(L6ModelResponse::proposals(
            request,
            self.model_version,
            L6ModelHealth::Degraded,
            vec![stamped_test_draft(fasti_core::L6_MAX_PROPOSAL_TTL_NS); draft_count],
        ))
    }
}

fn replay_scripted_runtime() -> Runtime<
    fasti_core::InMemoryStore,
    fasti_core::InMemoryGoalStore,
    fasti_core::InMemoryLearningStore,
    ScriptedL6ModelPort,
> {
    let base = Runtime::new(32, 64, 16);
    let proposal = proposal_response(&base, vec![stamped_test_draft(1_000)]);
    let mut responses = vec![Ok(proposal)];
    responses.extend(vec![
        Err(L6ModelFaultReason::Timeout),
        Err(L6ModelFaultReason::Timeout),
        Err(L6ModelFaultReason::Timeout),
    ]);
    base.with_l6_model(ScriptedL6ModelPort::scripted(responses))
}

fn replay_observation(
    runtime: &mut Runtime<
        fasti_core::InMemoryStore,
        fasti_core::InMemoryGoalStore,
        fasti_core::InMemoryLearningStore,
        ScriptedL6ModelPort,
    >,
) -> (
    Vec<fasti_core::TickReport>,
    Vec<Event>,
    L6RuntimeStats,
    Vec<fasti_core::L6ProposalEnvelope>,
    fasti_core::RuntimeSnapshot,
) {
    let mut tick_reports = Vec::new();
    for now_ns in [0, 1, 2, 3, 4, 6].map(|tick| tick * LANE_PERIOD_NS) {
        tick_reports.push(runtime.tick(now_ns));
        runtime.pump();
    }
    let proposals = runtime
        .l6_proposal_queue()
        .iter_ordered()
        .cloned()
        .collect();
    let audit_events = runtime.audit().iter().cloned().collect();
    (
        tick_reports,
        audit_events,
        runtime.l6_stats(),
        proposals,
        runtime.snapshot(),
    )
}

#[test]
fn identical_scripts_replay_identical_snapshots_proposals_and_reports() {
    let first = replay_observation(&mut replay_scripted_runtime());
    let second = replay_observation(&mut replay_scripted_runtime());
    assert_eq!(first, second);
    assert_eq!(first.3.len(), 1);
    assert_eq!(first.3[0].model_version, 1);
    assert_eq!(
        first.3[0].input_snapshot_fingerprint,
        second.3[0].input_snapshot_fingerprint
    );
}

#[test]
fn placeholder_default_path_has_no_candidates_or_l6_stat_drift() {
    let observe = || {
        let mut runtime = Runtime::new(32, 64, 16);
        let mut reports = Vec::new();
        for now_ns in [0, 1, 2, 3].map(|tick| tick * LANE_PERIOD_NS) {
            reports.push(runtime.tick(now_ns));
            runtime.pump();
        }
        (
            reports,
            runtime.snapshot(),
            runtime.l6_stats(),
            runtime.l6_proposal_queue().is_empty(),
        )
    };
    let first = observe();
    let second = observe();
    assert_eq!(first, second);
    assert_eq!(first.2, L6RuntimeStats::default());
    assert!(first.3);
    assert_eq!(first.1.memory_len, 0);
    assert_eq!(first.1.goal_len, 0);
}

#[test]
fn partial_timeout_circuit_degrades_without_blocking_other_lanes() {
    let mut runtime = replay_scripted_runtime();
    for now_ns in [0, 1, 2, 3, 4, 6].map(|tick| tick * LANE_PERIOD_NS) {
        runtime.tick(now_ns);
        runtime.pump();
    }

    let stats = runtime.l6_stats();
    assert_eq!(stats.timeouts, 3);
    assert_eq!(stats.open_circuit_skips, 1);
    assert_eq!(stats.half_open_probes, 1);
    assert_eq!(stats.circuit_openings, 1);
    assert_eq!(stats.circuit_recoveries, 1);
    assert_eq!(stats.evaluations, 5);
    assert_eq!(runtime.l6_circuit_state(), L6CircuitState::Closed);
    assert_eq!(runtime.stats().scheduler_ticks, 6);
}

#[test]
fn abstention_and_full_capacity_are_deterministic_non_writing_degradations() {
    let base = Runtime::new(32, 64, 16);
    let abstain = {
        let request = runtime_request(&base);
        L6ModelResponse::abstain(&request, 1, L6ModelHealth::Healthy)
    };
    let mut abstaining = base.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(abstain)]));
    abstaining.tick(0);
    assert_eq!(abstaining.l6_stats().abstentions, 1);
    assert!(abstaining.l6_proposal_queue().is_empty());
    assert_eq!(abstaining.l6_circuit_state(), L6CircuitState::Closed);

    let mut capped = Runtime::new(32, 64, 16).with_l6_model(CapacityModelPort::new());
    capped.tick(0);
    capped.tick(LANE_PERIOD_NS);

    assert_eq!(capped.l6_stats().proposals_submitted, 32);
    assert_eq!(capped.l6_stats().capacity_rejections, 1);
    assert_eq!(capped.l6_stats().successful_evaluations, 2);
    assert_eq!(capped.l6_proposal_queue().active_len(), 32);
    assert_eq!(capped.l6_circuit_state(), L6CircuitState::Closed);
    assert_eq!(capped.stats().scheduler_ticks, 2);
    assert_eq!(capped.snapshot().memory_len, 0);
    assert_eq!(capped.snapshot().goal_len, 0);
}

#[test]
fn ttl_counter_and_rollback_transitions_only_change_candidate_layer() {
    let mut queue = BoundedL6ProposalQueue::new();
    let envelope_id = queue.submit(0, queue_draft(1_000)).unwrap();
    let report = queue.sweep_expired(1_000);
    assert_eq!(report.expired_envelope_ids, vec![envelope_id]);
    assert_eq!(queue.active_len(), 0);
    assert_eq!(queue.len(), 1);
    assert_eq!(
        queue.get(envelope_id).unwrap().disposition,
        L6ProposalDisposition::Expired
    );
    assert!(queue.accept(envelope_id).is_err());

    let mut queue = BoundedL6ProposalQueue::new();
    let envelope_id = queue.submit(0, queue_draft(1_000)).unwrap();
    queue.counter(envelope_id).unwrap();
    assert_eq!(
        queue.get(envelope_id).unwrap().disposition,
        L6ProposalDisposition::Countered
    );
    let rollback_id = queue.get(envelope_id).unwrap().rollback_id;
    let rolled_back_id = queue.rollback_by_id(rollback_id).unwrap();
    assert_eq!(rolled_back_id, envelope_id);
    assert_eq!(
        queue.get_by_rollback(rollback_id).unwrap().disposition,
        L6ProposalDisposition::RolledBack
    );
    assert_eq!(queue.active_len(), 0);
}

fn run_file_backed_scenario(root: &Path, use_scripted_model: bool) {
    fs::create_dir_all(root).unwrap();
    let memory_path = root.join("memory.fasti");
    let goal_path = root.join("goal.fasti");
    let learning_path = root.join("learning.fasti");
    let base = Runtime::with_all_stores(
        32,
        64,
        16,
        FileMemoryStore::new(&memory_path).unwrap(),
        FileGoalStore::new(&goal_path).unwrap(),
        FileLearningStore::new(&learning_path).unwrap(),
    );

    if use_scripted_model {
        let response = proposal_response(&base, vec![stamped_test_draft(1_000)]);
        let mut runtime = base.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(response)]));
        for now_ns in [0, 1, 2].map(|tick| tick * LANE_PERIOD_NS) {
            runtime.tick(now_ns);
            runtime.pump();
        }
    } else {
        let mut runtime = base;
        for now_ns in [0, 1, 2].map(|tick| tick * LANE_PERIOD_NS) {
            runtime.tick(now_ns);
            runtime.pump();
        }
    }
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

#[test]
fn restart_keeps_candidates_volatile_and_preserves_stable_file_bytes() {
    let baseline_root = test_path("baseline");
    let scripted_root = test_path("scripted");
    run_file_backed_scenario(&baseline_root, false);
    run_file_backed_scenario(&scripted_root, true);
    assert_eq!(
        read_regular_files(&baseline_root),
        read_regular_files(&scripted_root)
    );

    let mut reopened = Runtime::with_all_stores(
        32,
        64,
        16,
        FileMemoryStore::new(scripted_root.join("memory.fasti")).unwrap(),
        FileGoalStore::new(scripted_root.join("goal.fasti")).unwrap(),
        FileLearningStore::new(scripted_root.join("learning.fasti")).unwrap(),
    );
    assert_eq!(reopened.restore_goals().unwrap(), 0);
    assert_eq!(reopened.restore_learning().unwrap(), 0);
    assert_eq!(reopened.restore_memory().unwrap(), 0);
    assert!(reopened.l6_proposal_queue().is_empty());
    assert_eq!(reopened.l6_stats(), L6RuntimeStats::default());

    fs::remove_dir_all(&baseline_root).unwrap();
    fs::remove_dir_all(&scripted_root).unwrap();
}

#[test]
fn non_l6_events_have_not_applicable_model_version_zero() {
    assert_eq!(L6_MODEL_VERSION_NOT_APPLICABLE, 0);
    let event_source = production_source("event.rs");
    assert!(!event_source.contains("model_version"));
    assert!(!event_source.contains("prompt_version"));

    let base = Runtime::new(32, 64, 16);
    let response = proposal_response(&base, vec![stamped_test_draft(1_000)]);
    let mut runtime = base.with_l6_model(ScriptedL6ModelPort::scripted(vec![Ok(response)]));
    runtime.tick(0);
    assert_eq!(runtime.l6_proposal_queue().get(1).unwrap().model_version, 1);
}

#[test]
fn l6_production_modules_have_no_writer_execution_or_blocking_dependency_tokens() {
    let forbidden_identifiers = [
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
        "async",
        "await",
        "tokio",
        "reqwest",
        "hyper",
        "sdk",
    ];
    let forbidden_substrings = ["std::fs", "std::thread", ".fasti", "http", "https"];

    for module in ["l6_model.rs", "l6_proposal.rs", "l6_coordinator.rs"] {
        let source = production_source(module);
        for identifier in forbidden_identifiers {
            assert!(
                !contains_identifier(&source, identifier),
                "{module} must not reference writer/blocking identifier {identifier}"
            );
        }
        let lowered = source.to_ascii_lowercase();
        for token in forbidden_substrings {
            assert!(
                !lowered.contains(token),
                "{module} must not reference forbidden token {token}"
            );
        }
    }
}

#[test]
fn core_manifest_keeps_l6_off_network_async_and_third_party_dependencies() {
    let manifest = source_file("../Cargo.toml");
    let dependencies = manifest
        .split_once("[dependencies]")
        .expect("dependencies section")
        .1
        .split('[')
        .next()
        .unwrap();
    assert!(
        dependencies
            .lines()
            .map(str::trim)
            .all(|line| line.is_empty() || line.starts_with('#')),
        "fasti-core must remain dependency-free in M40"
    );

    let workspace_manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).unwrap();
    for manifest_path in [
        "Cargo.toml",
        "../../Cargo.toml",
        "../fasti-autonomy/Cargo.toml",
        "../fasti-bench/Cargo.toml",
        "../fasti-maintenance/Cargo.toml",
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(manifest_path);
        let text = fs::read_to_string(path).unwrap().to_ascii_lowercase();
        for forbidden in ["tokio", "reqwest", "async-std", "http", "hyper", "sdk"] {
            assert!(
                !text.contains(forbidden),
                "{manifest_path} must not add {forbidden}"
            );
        }
    }
    assert!(workspace_manifest.contains("[workspace.dependencies]"));
}
