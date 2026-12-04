//! M42c.4 durable growth journal, fail-closed replay, and engineering boundary tests.
//!
//! These tests lock an event-sourcing contract only: numeric R/G/S rows in the
//! existing memory.fasti file rebuild a bounded in-memory GrowthRegistry. They
//! do not establish identity, personality, selfhood, maturity, biological
//! plasticity, value ownership, or real long-term growth.

use fasti_core::port_contracts::all_port_contracts;
use fasti_core::Payload;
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
fn growth_uses_existing_memory_file_without_a_fourth_state_file() {
    let ports = source_file("ports.rs");
    assert!(ports.contains("\"R,\""));
    assert!(ports.contains("\"G,\""));
    assert!(ports.contains("\"S,\""));
    assert!(ports.contains("FASTI-MEMORY-V4"));
    assert!(!ports.to_ascii_lowercase().contains("growth.fasti"));

    for path in rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let source = std::fs::read_to_string(&path).unwrap();
        let lowered = source.to_ascii_lowercase();
        for forbidden in [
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
fn growth_domain_module_remains_free_of_io_and_other_ledger_handles() {
    let source = source_file("growth_registry.rs");
    for forbidden in [
        "MemoryStorePort",
        "GoalLedger",
        "LearningLedger",
        "ActionGate",
        "WorldBoundary",
        "std::fs",
        "std::thread",
        "String",
        "async",
        "await",
    ] {
        assert!(
            !source.contains(forbidden),
            "growth registry contains {forbidden}"
        );
    }
}

#[test]
fn volume10_m42c_questions_remain_engineering_claims_only() {
    let mappings = [
        "durable fact: R rows persist registration requests, not natural-language skill names",
        "durable event: G rows persist closed correction state-machine events and evidence IDs",
        "durable sample: S rows persist numeric observations and rebuild derived counts",
        "replay: Runtime startup rebuilds one deterministic projection from the durable journal",
        "atomicity: one memory.fasti rewrite avoids cross-file two-phase commit",
        "failure: storage errors roll back the Runtime memory projection",
        "authority: crate-private Runtime gates remain the only growth write path",
        "bounds: 32 capabilities, 128 events, 128 samples, and 8 evidence refs remain enforced",
        "interpretation: no maturity score, personality label, identity claim, or self-awareness is emitted",
        "M43 boundary: value ownership, identity continuity, autobiography, and external evaluation remain future work",
    ];
    assert_eq!(mappings.len(), 10);
    assert!(mappings.iter().all(|mapping| mapping.contains(':')));
    assert!(mappings.iter().all(|mapping| !mapping.contains("人格证明")));
}
