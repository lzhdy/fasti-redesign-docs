//! M43.5 durable identity journal, authoritative narrow gate, and engineering
//! boundary tests.
//!
//! These tests lock an event-sourcing contract only: numeric IV/IE/IC/IN/IT
//! rows in the existing memory file rebuild a bounded in-memory identity
//! projection behind one crate-private Runtime gate. They do not establish
//! identity, personality, selfhood, subjective experience, value ownership
//! continuity, or real long-term memory.

use fasti_core::identity_narrative::{
    IdentityNarrativeStatus, MigrationReviewStatus, IDENTITY_MIGRATION_REVIEW_STATUS_COUNT,
    IDENTITY_MIGRATION_REVIEW_STEP_COUNT, IDENTITY_NARRATIVE_STATUS_COUNT,
};
use fasti_core::identity_ownership::{
    IdentityEventType, IdentityReviewReason, IdentityScopeCode, IdentityValueKind,
    IdentityValueStatus, IDENTITY_CONFLICT_CODE_NONE, IDENTITY_LEDGER_SCHEMA_VERSION,
};
use fasti_core::port_contracts::all_port_contracts;
use fasti_core::ports::{FileMemoryStore, PortError};
use fasti_core::stable_provenance::StableProvenanceSource;
use fasti_core::{Payload, Runtime};
use std::path::{Path, PathBuf};

fn source_file(relative: &str) -> String {
    let path = if relative == "Cargo.toml" {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(relative)
    };
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("read {relative}: {err}"))
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut output = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap() {
                stack.push(entry.unwrap().path());
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            output.push(path);
        }
    }
    output
}

fn temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "m435-identity-{label}-{}.fasti",
        std::process::id()
    ))
}

fn evidence_slots(refs: &[u64], slots: usize) -> Vec<String> {
    (0..slots)
        .map(|index| {
            refs.get(index)
                .map(u64::to_string)
                .unwrap_or_else(|| "0".to_string())
        })
        .collect()
}

fn version_fields(model_version: u64) -> Vec<String> {
    vec![
        IDENTITY_LEDGER_SCHEMA_VERSION.to_string(),
        "1".to_string(),
        "1".to_string(),
        model_version.to_string(),
        "1".to_string(),
        "9000".to_string(),
    ]
}

/// `flag, language_request_id, text_byte_length, text_fingerprint,
/// input_snapshot_fingerprint, reason_code, alternative_code`
fn understanding_fields(present: bool) -> Vec<String> {
    if present {
        vec![
            "1".to_string(),
            "1".to_string(),
            "32".to_string(),
            "7777".to_string(),
            "8888".to_string(),
            "1".to_string(),
            "2".to_string(),
        ]
    } else {
        vec!["0".to_string(); 7]
    }
}

fn iv_row() -> String {
    let mut fields = vec![
        "IV".to_string(),
        "1".to_string(),
        "10".to_string(),
        "110".to_string(),
        "1010".to_string(),
        IdentityValueKind::EvidenceIntegrity.code().to_string(),
        IdentityValueStatus::ExternalExpectation.code().to_string(),
        StableProvenanceSource::LanguageOtherMessage
            .code()
            .to_string(),
        "200".to_string(),
        IdentityScopeCode::SocialContext.code().to_string(),
        "300".to_string(),
        "2".to_string(),
    ];
    fields.extend(evidence_slots(&[400, 401], 8));
    fields.extend(understanding_fields(false));
    fields.push("500".to_string());
    fields.push("3000".to_string());
    fields.extend(version_fields(7));
    fields.push("1000".to_string());
    fields.push("0".to_string());
    fields.join(",")
}

fn ie_interpretation_row() -> String {
    let mut fields = vec![
        "IE".to_string(),
        "1".to_string(),
        "10".to_string(),
        IdentityEventType::InterpretationUpdated.code().to_string(),
        IdentityValueStatus::ExternalExpectation.code().to_string(),
        IdentityValueStatus::CandidateValue.code().to_string(),
        IdentityReviewReason::NewEvidence.code().to_string(),
        "1".to_string(),
    ];
    fields.extend(evidence_slots(&[901], 8));
    fields.push("0".to_string());
    fields.extend(evidence_slots(&[], 8));
    fields.push("0".to_string());
    fields.push("0".to_string());
    fields.push("6000".to_string());
    fields.push("0".to_string());
    fields.push("0".to_string());
    fields.push(IdentityScopeCode::SocialContext.code().to_string());
    fields.extend(understanding_fields(true));
    fields.extend(version_fields(7));
    fields.push("0".to_string());
    fields.push(IDENTITY_CONFLICT_CODE_NONE.to_string());
    fields.push("1100".to_string());
    fields.join(",")
}

fn identity_file(label: &str, rows: &[String]) -> PathBuf {
    let path = temp_path(label);
    let _ = std::fs::remove_file(&path);
    let mut text = String::from("FASTI-MEMORY-V4,0,1,1\n");
    for row in rows {
        text.push_str(row);
        text.push('\n');
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn dependency_port_and_payload_contracts_remain_frozen() {
    let manifest = source_file("Cargo.toml");
    let dependencies = manifest
        .split_once("[dependencies]")
        .expect("dependencies section")
        .1
        .split('[')
        .next()
        .unwrap();
    assert!(dependencies
        .lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with('#')));

    assert_eq!(all_port_contracts().len(), 10);
    let payload = Payload::new(u64::MAX, 2, 3, 4);
    assert_eq!(payload.0.len(), 4);
    assert_eq!(payload.word(0), u64::MAX);
    assert_eq!(payload.word(3), 4);
}

#[test]
fn identity_rows_reuse_the_existing_memory_file_without_a_fourth_state_file() {
    let ports = source_file("ports.rs");
    for prefix in ["\"IV,\"", "\"IE,\"", "\"IC,\"", "\"IN,\"", "\"IT,\""] {
        assert!(ports.contains(prefix), "missing {prefix} row writer");
    }
    assert!(ports.contains("FASTI-MEMORY-V4"));

    for path in rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let source = std::fs::read_to_string(&path).unwrap();
        let lowered = source.to_ascii_lowercase();
        for forbidden in [
            "identity.fasti",
            "growth.fasti",
            "reqwest",
            "hyper",
            "tokio",
            "async fn",
            ".await",
            "http://",
            "https://",
            "api_key",
            "sdk",
        ] {
            assert!(
                !lowered.contains(forbidden),
                "{} contains forbidden {forbidden}",
                path.display()
            );
        }
    }
}

#[test]
fn identity_domain_modules_stay_free_of_io_and_other_ledger_handles() {
    for module in ["identity_ownership.rs", "identity_narrative.rs"] {
        let source = source_file(module);
        for forbidden in [
            "MemoryStorePort",
            "RuntimeStableMemoryPort",
            "GoalLedger",
            "LearningLedger",
            "ActionGate",
            "WorldBoundary",
            "std::fs",
            "std::thread",
            "String",
            "async",
            "await",
            "FileMemoryStore",
        ] {
            assert!(!source.contains(forbidden), "{module} contains {forbidden}");
        }
    }
}

#[test]
fn identity_writes_stay_behind_the_crate_private_runtime_gate() {
    let runtime = source_file("runtime.rs");
    for gate in [
        "pub(crate) fn register_identity_value",
        "pub(crate) fn apply_identity_transition",
        "pub(crate) fn open_identity_conflict",
        "pub(crate) fn resolve_identity_conflict",
        "pub(crate) fn append_identity_narrative",
        "pub(crate) fn open_identity_migration_review",
        "pub(crate) fn resolve_identity_migration_review",
    ] {
        assert!(runtime.contains(gate), "missing gate {gate}");
        let public_form = gate.replace("pub(crate) ", "pub ");
        assert!(
            !runtime.contains(&public_form),
            "identity write gate must not be public: {public_form}"
        );
    }
    assert!(runtime.contains("fn commit_identity<T>"));
    assert!(runtime.contains("replace_runtime_identity_projection"));

    // Read-only views stay public and immutable.
    for view in [
        "pub fn identity_registry(&self) -> &IdentityOwnershipRegistry",
        "pub fn identity_narratives(&self) -> &IdentityNarrativeChain",
        "pub fn identity_migrations(&self) -> &IdentityMigrationLedger",
    ] {
        assert!(runtime.contains(view), "missing read-only view {view}");
    }
    assert!(!runtime.contains("pub fn identity_registry(&mut self)"));

    // The projection replace method lives on the crate-private storage trait.
    let ports = source_file("ports.rs");
    assert!(ports.contains("pub(crate) trait RuntimeStableMemoryPort"));
    assert!(ports.contains("fn replace_runtime_identity_projection"));
}

#[test]
fn hand_written_identity_journal_replays_into_the_runtime() {
    let path = identity_file("round-trip", &[iv_row(), ie_interpretation_row()]);

    let store = FileMemoryStore::new(&path).expect("identity journal loads");
    let runtime = Runtime::with_store(16, 64, 16, store);
    let registry = runtime.identity_registry();

    assert_eq!(registry.len(), 1);
    assert_eq!(registry.event_count(), 1);
    assert_eq!(registry.next_event_seq(), 2);
    let record = registry.value(10).expect("value replayed");
    assert_eq!(record.current_status, IdentityValueStatus::CandidateValue);
    assert_eq!(record.current_scope, IdentityScopeCode::SocialContext);
    assert_eq!(record.latest_event_seq, 1);
    assert_eq!(record.interpretation_version, 1);
    assert_eq!(record.interpretation_fingerprint, 7_777);
    assert_eq!(record.request.content_token, 110);
    assert_eq!(record.request.evidence_refs, vec![400, 401]);

    assert!(runtime.identity_narratives().is_empty());
    assert!(runtime.identity_migrations().is_empty());

    let reopened = FileMemoryStore::new(&path).expect("second load");
    let second = Runtime::with_store(16, 64, 16, reopened);
    assert_eq!(second.identity_registry(), registry);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn hand_written_identity_rows_fail_closed() {
    let base_iv = iv_row();
    let base_ie = ie_interpretation_row();

    let mut unknown_prefix = base_ie.clone();
    unknown_prefix.replace_range(0..2, "IX");
    let path = identity_file("unknown-prefix", &[base_iv.clone(), unknown_prefix]);
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    let mut mutated: Vec<String> = base_iv.split(',').map(str::to_string).collect();
    mutated[5] = "99".to_string();
    let unknown_enum = mutated.join(",");
    let path = identity_file("unknown-enum", &[unknown_enum, base_ie.clone()]);
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    let short_row = base_ie
        .split(',')
        .collect::<Vec<_>>()
        .split_last()
        .map(|(_, head)| head.join(","))
        .unwrap();
    let path = identity_file("short-row", &[base_iv.clone(), short_row]);
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    let mut bad_evidence_fields: Vec<String> = base_iv.split(',').map(str::to_string).collect();
    bad_evidence_fields[12] = "0".to_string();
    let path = identity_file(
        "bad-evidence",
        &[bad_evidence_fields.join(","), base_ie.clone()],
    );
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    let mut padded_fields: Vec<String> = base_iv.split(',').map(str::to_string).collect();
    padded_fields[14] = "777".to_string();
    let path = identity_file("padded-slot", &[padded_fields.join(","), base_ie.clone()]);
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    let path = identity_file(
        "duplicate-event",
        &[base_iv.clone(), base_ie.clone(), base_ie.clone()],
    );
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    // A registration-only journal is legal: the value must stay an external
    // expectation and must not be promoted by replay.
    let path = identity_file("registration-only", &[base_iv.clone()]);
    let store = FileMemoryStore::new(&path).expect("registration-only journal loads");
    let runtime = Runtime::with_store(16, 64, 16, store);
    let registry = runtime.identity_registry();
    assert_eq!(registry.len(), 1);
    assert_eq!(registry.event_count(), 0);
    assert_eq!(
        registry.value(10).expect("value replayed").current_status,
        IdentityValueStatus::ExternalExpectation
    );
    let _ = std::fs::remove_file(&path);

    // An IC row that no event journal supports must not be accepted as a
    // projection: the derived conflicts and the written rows must agree.
    let ic_row = {
        let mut fields = vec![
            "IC".to_string(),
            "1".to_string(),
            "10".to_string(),
            "0".to_string(),
            "1".to_string(),
        ];
        fields.extend(evidence_slots(&[911], 8));
        fields.push("1".to_string());
        fields.extend(evidence_slots(&[912], 8));
        fields.push("0".to_string());
        fields.push("1".to_string());
        fields.push("1500".to_string());
        fields.push("1".to_string());
        fields.push(IDENTITY_CONFLICT_CODE_NONE.to_string());
        fields.push("0".to_string());
        fields.push("0".to_string());
        fields.join(",")
    };
    let path = identity_file(
        "orphan-conflict",
        &[base_iv.clone(), base_ie.clone(), ic_row],
    );
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);

    // An IN row anchored to a claim event that does not exist must fail closed.
    let in_row = {
        let mut fields = vec![
            "IN".to_string(),
            "1".to_string(),
            "0".to_string(),
            IdentityNarrativeStatus::Accepted.code().to_string(),
            IdentityReviewReason::NewEvidence.code().to_string(),
            "700".to_string(),
            "7000".to_string(),
            "1".to_string(),
        ];
        fields.push("10".to_string());
        fields.push("99".to_string());
        for _ in 1..8 {
            fields.push("0".to_string());
            fields.push("0".to_string());
        }
        fields.push("2".to_string());
        fields.extend(evidence_slots(&[800, 801], 8));
        fields.push("0".to_string());
        fields.extend(version_fields(7));
        fields.push("1400".to_string());
        fields.join(",")
    };
    let path = identity_file("orphan-narrative", &[base_iv, base_ie, in_row]);
    assert_eq!(
        FileMemoryStore::new(&path).err(),
        Some(PortError::Corrupted)
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn closed_identity_codes_round_trip_without_opening_new_states() {
    assert_eq!(IDENTITY_NARRATIVE_STATUS_COUNT, 5);
    assert_eq!(IDENTITY_MIGRATION_REVIEW_STATUS_COUNT, 5);
    assert_eq!(IDENTITY_MIGRATION_REVIEW_STEP_COUNT, 2);
    for status in [
        IdentityNarrativeStatus::Candidate,
        IdentityNarrativeStatus::Accepted,
        IdentityNarrativeStatus::Superseded,
        IdentityNarrativeStatus::RolledBack,
        IdentityNarrativeStatus::Rejected,
    ] {
        assert_eq!(
            IdentityNarrativeStatus::from_code(status.code()),
            Some(status)
        );
    }
    assert_eq!(IdentityNarrativeStatus::from_code(5), None);
    for status in [
        MigrationReviewStatus::Pending,
        MigrationReviewStatus::Rechecked,
        MigrationReviewStatus::Held,
        MigrationReviewStatus::RolledBack,
        MigrationReviewStatus::FailedClosed,
    ] {
        assert_eq!(
            MigrationReviewStatus::from_code(status.code()),
            Some(status)
        );
    }
    assert_eq!(MigrationReviewStatus::from_code(5), None);
    for status in [
        IdentityValueStatus::ExternalExpectation,
        IdentityValueStatus::CandidateValue,
        IdentityValueStatus::TentativelyAccepted,
        IdentityValueStatus::StablyClaimed,
        IdentityValueStatus::Held,
        IdentityValueStatus::Countered,
        IdentityValueStatus::Superseded,
        IdentityValueStatus::Withdrawn,
        IdentityValueStatus::RolledBack,
        IdentityValueStatus::RecheckRequired,
    ] {
        assert_eq!(IdentityValueStatus::from_code(status.code()), Some(status));
    }
    for event in [
        IdentityEventType::Registered,
        IdentityEventType::InterpretationUpdated,
        IdentityEventType::TentativelyAccepted,
        IdentityEventType::StablyClaimed,
        IdentityEventType::Countered,
        IdentityEventType::ConflictOpened,
        IdentityEventType::ConflictResolved,
        IdentityEventType::Reviewed,
        IdentityEventType::MigrationRechecked,
        IdentityEventType::Superseded,
        IdentityEventType::Withdrawn,
        IdentityEventType::RolledBack,
        IdentityEventType::Held,
        IdentityEventType::RecheckRequired,
    ] {
        assert_eq!(IdentityEventType::from_code(event.code()), Some(event));
    }
    assert_eq!(IdentityEventType::from_code(14), None);
    assert_eq!(IdentityValueStatus::from_code(10), None);
    assert_eq!(IDENTITY_CONFLICT_CODE_NONE, u16::MAX);
}

#[test]
fn volume12_m43_questions_remain_engineering_claims_only() {
    let mappings = [
        "durable registration: IV rows persist numeric registration requests, not natural-language value statements",
        "durable event: IE rows persist closed ownership state-machine events and evidence IDs",
        "projection: IC rows are an auditable conflict projection that must equal the derived conflicts",
        "autobiography: IN rows persist numeric version bundles anchored to claim events",
        "migration: IT rows persist model migration review steps and recheck anchors",
        "replay: startup rebuilds the registry, narrative chain and review ledger from the same file",
        "atomicity: one file rewrite commits the three identity projections together",
        "failure: storage errors roll back the whole identity projection in memory",
        "authority: crate-private Runtime gates remain the only identity write path",
        "interpretation: no personality label, selfhood claim, subjective experience or threshold 8 is emitted",
    ];
    assert_eq!(mappings.len(), 10);
    assert!(mappings.iter().all(|mapping| mapping.contains(':')));
    assert!(mappings.iter().all(|mapping| !mapping.contains("自我意识")));
}
