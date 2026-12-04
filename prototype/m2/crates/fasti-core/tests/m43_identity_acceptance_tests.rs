//! M43.7 static boundary acceptance.
//!
//! These tests lock the engineering boundary of the identity layer: the pure
//! domain modules hold no IO, no store handle and no text; the write gates stay
//! crate-private and appear in no other module; the port count, the event
//! payload and the dependency set stay frozen; the growth registry keeps
//! refusing the identity slot; and the twelve volume-12 questions are mapped to
//! named acceptance tests.
//!
//! Nothing here establishes personality, selfhood, subjective experience, soul,
//! personality rights, real cultural understanding or threshold 8.

use fasti_core::port_contracts::all_port_contracts;
use fasti_core::Payload;
use std::path::{Path, PathBuf};

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn source_file(relative: &str) -> String {
    std::fs::read_to_string(src_root().join(relative))
        .unwrap_or_else(|err| panic!("read {relative}: {err}"))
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

/// Every `pub struct` block of one file, so a field-type scan cannot be
/// satisfied by a comment or by a function signature.
fn struct_blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if current.is_none() && trimmed.starts_with("pub struct ") && trimmed.ends_with('{') {
            current = Some(String::new());
        }
        if let Some(block) = current.as_mut() {
            block.push_str(line);
            block.push('\n');
            if trimmed == "}" {
                blocks.push(current.take().expect("block"));
            }
        }
    }
    blocks
}

const IDENTITY_WRITE_GATES: [&str; 7] = [
    "register_identity_value",
    "apply_identity_transition",
    "open_identity_conflict",
    "resolve_identity_conflict",
    "append_identity_narrative",
    "open_identity_migration_review",
    "resolve_identity_migration_review",
];

#[test]
fn identity_pure_domain_modules_stay_free_of_io_text_and_dependencies() {
    for module in ["identity_ownership.rs", "identity_narrative.rs"] {
        let source = source_file(module);
        for forbidden in [
            "String",
            "&str",
            "format!",
            "to_string",
            "std::fs",
            "std::io",
            "std::net",
            "std::thread",
            "std::process",
            "std::env",
            "serde",
            "tokio",
            "async",
            "await",
            "reqwest",
            "hyper",
            "http://",
            "https://",
            "api_key",
            "sdk",
            "use crate::ports",
            "MemoryStorePort",
            "RuntimeStableMemoryPort",
            "FileMemoryStore",
            "InMemoryStore",
            "crate::runtime",
            "crate::memory",
            "crate::goal_store",
            "crate::learning_store",
            "Publisher",
        ] {
            assert!(
                !source.contains(forbidden),
                "{module} must stay a pure numeric domain module: {forbidden}"
            );
        }
    }
}

#[test]
fn identity_and_stable_structs_carry_no_text_bearing_fields() {
    for module in [
        "identity_ownership.rs",
        "identity_narrative.rs",
        "stable_provenance.rs",
    ] {
        let source = source_file(module);
        let blocks = struct_blocks(&source);
        assert!(!blocks.is_empty(), "{module} has no struct blocks");
        for block in blocks {
            let name = block
                .trim_start()
                .trim_start_matches("pub struct ")
                .split_whitespace()
                .next()
                .unwrap_or("?")
                .to_string();
            for forbidden in ["String", "&str", "Vec<u8>", "[u8", "char", "Box<str>"] {
                assert!(
                    !block.contains(forbidden),
                    "{module}::{name} must not carry a text field: {forbidden}"
                );
            }
        }
        assert!(
            !source.contains("format!"),
            "{module} must not format free text"
        );
    }
}

#[test]
fn identity_write_gates_stay_crate_private_and_appear_in_no_other_module() {
    let runtime = source_file("runtime.rs");
    for gate in IDENTITY_WRITE_GATES {
        assert_eq!(
            runtime.matches(&format!("pub(crate) fn {gate}(")).count(),
            1,
            "{gate} must exist exactly once as a crate-private gate"
        );
        assert_eq!(
            runtime.matches(&format!("pub fn {gate}(")).count(),
            0,
            "{gate} must not be public"
        );
    }
    assert!(runtime.contains("fn commit_identity<T>("));
    assert!(!runtime.contains("pub fn commit_identity"));

    let allowed = [
        "runtime.rs",
        "ports.rs",
        "lib.rs",
        "identity_ownership.rs",
        "identity_narrative.rs",
        "identity_acceptance_tests.rs",
    ];
    for path in rust_files(&src_root()) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if allowed.contains(&name.as_str()) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for forbidden in IDENTITY_WRITE_GATES
            .iter()
            .map(|gate| gate.to_string())
            .chain([
                "commit_identity".to_string(),
                "replace_runtime_identity_projection".to_string(),
                "IdentityOwnershipRegistry".to_string(),
                "IdentityNarrativeChain".to_string(),
                "IdentityMigrationLedger".to_string(),
            ])
        {
            assert!(
                !source.contains(&forbidden),
                "{name} must not hold an identity write handle: {forbidden}"
            );
        }
    }

    // The named non-authoritative modules are checked explicitly.
    for module in [
        "l6_model.rs",
        "l6_coordinator.rs",
        "l6_proposal.rs",
        "language_control.rs",
        "language_interpreter.rs",
        "language_session.rs",
        "other_model.rs",
        "social_mirror.rs",
        "self_model.rs",
        "decision.rs",
        "growth_registry.rs",
        "goal.rs",
        "learning.rs",
    ] {
        let source = source_file(module);
        assert!(
            !source.contains("identity_ownership"),
            "{module} must not import the identity registry"
        );
        assert!(
            !source.contains("identity_narrative"),
            "{module} must not import the narrative or migration ledger"
        );
    }
}

#[test]
fn ports_payload_and_dependencies_stay_frozen() {
    assert_eq!(all_port_contracts().len(), 10);
    let payload = Payload::new(u64::MAX, 2, 3, 4);
    assert_eq!(payload.0.len(), 4);
    assert_eq!(payload.word(3), 4);

    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("manifest");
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

    for path in rust_files(&src_root()) {
        let source = std::fs::read_to_string(&path).unwrap().to_ascii_lowercase();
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
                !source.contains(forbidden),
                "{} contains forbidden {forbidden}",
                path.display()
            );
        }
    }
}

#[test]
fn growth_identity_slot_still_refuses_and_goal_learning_stay_v1() {
    let growth = source_file("growth_registry.rs");
    assert!(growth.contains("Self::IdentitySlot => Err(GrowthRegistryError::InvalidImpact)"));

    for module in ["goal.rs", "learning.rs"] {
        let source = source_file(module).to_ascii_lowercase();
        assert!(
            !source.contains("identity"),
            "{module} must stay free of identity fields"
        );
    }
}

#[test]
fn the_twelve_questions_are_mapped_to_named_acceptance_tests() {
    let source = source_file("identity_acceptance_tests.rs");
    for index in 1..=12 {
        let marker = format!("fn question_{index}_");
        assert!(
            source.contains(&marker),
            "missing acceptance test for question {index}"
        );
    }
    for marker in [
        "fn two_runtimes_replaying_the_same_script_match_on_disk_and_in_memory",
        "fn a_restarted_runtime_can_continue_the_same_ledger",
        "fn a_pending_migration_excludes_only_the_affected_claim_from_the_hint",
    ] {
        assert!(source.contains(marker), "missing {marker}");
    }

    // The mapping must stay a test module, never production code.
    let lib = source_file("lib.rs");
    assert!(lib.contains("#[cfg(test)]\nmod identity_acceptance_tests;"));
}
