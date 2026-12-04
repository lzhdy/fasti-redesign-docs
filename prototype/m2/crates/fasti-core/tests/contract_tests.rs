use fasti_core::{
    all_port_contracts, bounded_channel, AuditPort, AuditRing, EndocrineChannel, EndocrinePort,
    EndocrineState, Event, FaultMode, FaultingStore, FileMemoryStore, MemoryKind, MemoryStorePort,
    MotivationPort, MotivationState, Payload, PortError, PortSideEffect, PortStatus, Runtime,
    SomaticField, SomaticPort, SomaticState, TimeScale, KIND_AUDIT_FAULT, KIND_MEMORY_CONSOLIDATED,
    KIND_MEMORY_RECALLED, KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN,
    KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD,
};

#[test]
fn bounded_bus_preserves_event_order() {
    let (publisher, subscriber) = bounded_channel(4);
    let first = Event::new(
        1,
        0,
        MODULE_WORLD,
        MODULE_NEURAL,
        KIND_WORLD_EVENT,
        Payload::default(),
    );
    let second = Event::new(
        2,
        1,
        MODULE_WORLD,
        MODULE_NEURAL,
        KIND_WORLD_EVENT,
        Payload::default(),
    );
    publisher.publish(first).unwrap();
    publisher.publish(second).unwrap();

    assert_eq!(subscriber.receive().unwrap(), first);
    assert_eq!(subscriber.receive().unwrap(), second);
}

#[test]
fn runtime_replay_is_deterministic() {
    fn run() -> fasti_core::RuntimeSnapshot {
        let mut runtime = Runtime::new(16, 128, 32);
        runtime.inject_world_event(0.3, 7);
        runtime.pump();
        runtime.advance_ns(2_000_000_000);
        runtime.inject_world_event(0.8, 9);
        runtime.pump();
        runtime.snapshot()
    }

    assert_eq!(run(), run());
}

#[test]
fn runtime_writes_through_injected_file_port() {
    let path = std::env::temp_dir().join(format!(
        "fasti-runtime-file-port-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    {
        let mut runtime = Runtime::<FileMemoryStore>::with_store(
            16,
            128,
            32,
            FileMemoryStore::new(&path).unwrap(),
        );
        runtime.inject_world_event(0.0, 42);
        assert_eq!(runtime.pump(), 2);
        assert_eq!(runtime.stats().memory_writes, 1);
        assert_eq!(runtime.stats().memory_write_failures, 0);
        assert_eq!(runtime.snapshot().memory_len, 1);
    }

    let reopened = FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.len(), 1);
    assert_eq!(reopened.replay(0).unwrap()[0].content, 42);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_isolates_port_failure_and_records_audit_fault() {
    let mut runtime = Runtime::<FaultingStore>::with_store(
        16,
        128,
        32,
        FaultingStore::new(FaultMode::Unavailable),
    );
    runtime.inject_world_event(0.5, 42);
    assert_eq!(runtime.pump(), 2);

    assert_eq!(runtime.stats().memory_writes, 1);
    assert_eq!(runtime.stats().memory_write_failures, 1);
    assert_eq!(runtime.snapshot().memory_len, 1);
    assert_eq!(runtime.snapshot().output_len, 1);

    let faults: Vec<&Event> = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_AUDIT_FAULT)
        .collect();
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].payload.word(0), 1);
    assert_eq!(faults[0].payload.word(1), PortError::Unavailable.code());
    assert_eq!(faults[0].payload.word(2), 42);
    let memory_event = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_MEMORY_WRITTEN)
        .unwrap();
    assert_eq!(faults[0].parents[0], memory_event.id);
}

#[test]
fn runtime_restores_file_memory_and_continues_ids() {
    let path =
        std::env::temp_dir().join(format!("fasti-runtime-restore-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let mut runtime = Runtime::<FileMemoryStore>::with_store(
            16,
            128,
            32,
            FileMemoryStore::new(&path).unwrap(),
        );
        runtime.inject_world_event(0.0, 42);
        runtime.pump();
        runtime.inject_world_event(0.0, 43);
        runtime.pump();
    }

    {
        let mut runtime = Runtime::<FileMemoryStore>::with_store(
            16,
            128,
            32,
            FileMemoryStore::new(&path).unwrap(),
        );
        assert_eq!(runtime.restore_memory().unwrap(), 2);
        assert_eq!(runtime.snapshot().memory_len, 2);
        assert_eq!(runtime.stats().memory_restores, 1);
        assert_eq!(runtime.stats().memory_restore_failures, 0);
        assert!(runtime
            .audit()
            .iter()
            .any(|event| event.kind == KIND_MEMORY_RESTORED));

        let recalled = runtime.recall_memory(MemoryKind::Episodic, 0, 10);
        assert_eq!(
            recalled
                .iter()
                .map(|record| record.content)
                .collect::<Vec<_>>(),
            vec![43, 42]
        );
        assert_eq!(runtime.stats().memory_recalls, 1);
        assert!(runtime
            .audit()
            .iter()
            .any(|event| event.kind == KIND_MEMORY_RECALLED));

        runtime.inject_world_event(0.0, 44);
        runtime.pump();
    }

    let reopened = FileMemoryStore::new(&path).unwrap();
    let records = reopened.replay(0).unwrap();
    assert_eq!(
        records.iter().map(|record| record.id).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(records[2].content, 44);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_rejects_zero_maintenance_task_ids() {
    let mut runtime =
        Runtime::<FaultingStore>::with_store(16, 128, 32, FaultingStore::new(FaultMode::None));
    assert_eq!(runtime.replay_memory(0, 0), Err(PortError::InvalidTask));
    assert_eq!(runtime.consolidate_memory(0), Err(PortError::InvalidTask));
    assert_eq!(
        runtime.consolidate_memory_batch(&[1, 0, 2]),
        Err(PortError::InvalidTask)
    );
    assert_eq!(runtime.stats().memory_replay_failures, 1);
    assert_eq!(runtime.stats().memory_consolidation_failures, 4);
    assert_eq!(runtime.stats().memory_consolidation_batch_failures, 1);
    assert_eq!(runtime.snapshot().memory_len, 0);
}

#[test]
fn runtime_isolates_maintenance_fault_matrix() {
    let cases = [
        (FaultMode::Unavailable, PortError::Unavailable),
        (FaultMode::Corrupted, PortError::Corrupted),
        (FaultMode::Timeout, PortError::Timeout),
        (FaultMode::PartialWrite, PortError::PartialWrite),
    ];
    for (mode, expected) in cases {
        let mut runtime =
            Runtime::<FaultingStore>::with_store(16, 128, 32, FaultingStore::new(mode));
        runtime.inject_world_event(0.0, 77);
        runtime.pump();

        assert_eq!(runtime.consolidate_memory(7), Err(expected));
        assert_eq!(runtime.replay_memory(7, 0), Err(expected));
        assert_eq!(runtime.snapshot().memory_len, 1);
        assert_eq!(runtime.snapshot().output_len, 1);
        assert_eq!(runtime.stats().memory_consolidation_failures, 1);
        assert_eq!(runtime.stats().memory_replay_failures, 1);
        let faults = runtime
            .audit()
            .iter()
            .filter(|event| event.kind == KIND_AUDIT_FAULT)
            .count();
        assert_eq!(faults, 3);
    }
}

#[test]
fn runtime_replay_reads_port_and_audits_result() {
    let path =
        std::env::temp_dir().join(format!("fasti-runtime-replay-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut runtime =
        Runtime::<FileMemoryStore>::with_store(16, 128, 32, FileMemoryStore::new(&path).unwrap());
    runtime.inject_world_event(0.0, 7);
    runtime.pump();

    assert_eq!(runtime.replay_memory(9, 0).unwrap().len(), 1);
    assert_eq!(runtime.stats().memory_replays, 1);
    assert_eq!(runtime.stats().memory_replay_failures, 0);
    let replay = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_MEMORY_REPLAYED)
        .unwrap();
    assert_eq!(replay.payload.word(0), 9);
    assert_eq!(replay.payload.word(1), 0);
    assert_eq!(replay.payload.word(2), 1);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_isolates_restore_and_replay_faults() {
    let mut runtime = Runtime::<FaultingStore>::with_store(
        16,
        128,
        32,
        FaultingStore::new(FaultMode::Unavailable),
    );

    assert_eq!(runtime.restore_memory(), Err(PortError::Unavailable));
    assert_eq!(runtime.replay_memory(1, 0), Err(PortError::Unavailable));
    assert_eq!(runtime.snapshot().memory_len, 0);
    assert_eq!(runtime.stats().memory_restore_failures, 1);
    assert_eq!(runtime.stats().memory_replay_failures, 1);
    assert_eq!(runtime.stats().memory_write_failures, 0);

    let faults: Vec<&Event> = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_AUDIT_FAULT)
        .collect();
    assert_eq!(faults.len(), 2);
    assert!(faults.iter().all(|event| event.parent_len == 0));
    assert!(faults
        .iter()
        .all(|event| event.payload.word(1) == PortError::Unavailable.code()));
}

#[test]
fn runtime_consolidates_port_before_hot_memory() {
    let path = std::env::temp_dir().join(format!(
        "fasti-runtime-consolidate-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    {
        let mut runtime = Runtime::<FileMemoryStore>::with_store(
            16,
            128,
            32,
            FileMemoryStore::new(&path).unwrap(),
        );
        runtime.inject_world_event(0.0, 55);
        runtime.pump();
        let outcome = runtime.consolidate_memory(9).unwrap();
        assert_eq!(outcome.records, 1);
        assert!(!outcome.duplicate);
        assert_eq!(runtime.stats().memory_consolidations, 1);
        assert_eq!(runtime.stats().memory_consolidation_failures, 0);
        let duplicate = runtime.consolidate_memory(9).unwrap();
        assert!(duplicate.duplicate);
        assert_eq!(runtime.stats().memory_consolidation_duplicates, 1);
        assert_eq!(
            runtime.recall_memory(MemoryKind::Episodic, 0, 1)[0].strength_bp,
            6_000
        );
        assert!(runtime
            .audit()
            .iter()
            .any(|event| event.kind == KIND_MEMORY_CONSOLIDATED));
    }

    let mut restored =
        Runtime::<FileMemoryStore>::with_store(16, 128, 32, FileMemoryStore::new(&path).unwrap());
    assert_eq!(restored.restore_memory().unwrap(), 1);
    assert!(restored.consolidate_memory(9).unwrap().duplicate);
    assert_eq!(restored.stats().memory_consolidation_duplicates, 1);
    assert_eq!(
        restored.recall_memory(MemoryKind::Episodic, 0, 1)[0].strength_bp,
        6_000
    );
    drop(restored);

    let reopened = FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 6_000);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_batch_consolidation_updates_hot_memory_by_applied_tasks() {
    let path = std::env::temp_dir().join(format!(
        "fasti-runtime-consolidate-batch-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    {
        let mut runtime = Runtime::<FileMemoryStore>::with_store(
            16,
            128,
            32,
            FileMemoryStore::new(&path).unwrap(),
        );
        runtime.inject_world_event(0.0, 88);
        runtime.pump();
        let outcomes = runtime.consolidate_memory_batch(&[9, 9, 8, 10]).unwrap();
        assert_eq!(
            outcomes
                .iter()
                .map(|outcome| outcome.duplicate)
                .collect::<Vec<_>>(),
            vec![false, true, true, false]
        );
        assert_eq!(runtime.stats().memory_consolidation_batches, 1);
        assert_eq!(runtime.stats().memory_consolidations, 4);
        assert_eq!(runtime.stats().memory_consolidation_duplicates, 2);
        assert_eq!(
            runtime.recall_memory(MemoryKind::Episodic, 0, 1)[0].strength_bp,
            7_000
        );
    }
    let reopened = FileMemoryStore::new(&path).unwrap();
    assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_batch_failure_does_not_change_hot_memory() {
    let mut runtime = Runtime::<FaultingStore>::with_store(
        16,
        128,
        32,
        FaultingStore::new(FaultMode::Unavailable),
    );
    runtime.inject_world_event(0.0, 99);
    runtime.pump();
    assert_eq!(
        runtime.consolidate_memory_batch(&[1, 2]),
        Err(PortError::Unavailable)
    );
    assert_eq!(runtime.stats().memory_consolidation_batch_failures, 1);
    assert_eq!(runtime.stats().memory_consolidation_failures, 2);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Episodic, 0, 1)[0].strength_bp,
        5_000
    );
    assert_eq!(runtime.snapshot().output_len, 1);
}

#[test]
fn runtime_does_not_consolidate_hot_memory_when_port_fails() {
    let path = std::env::temp_dir().join(format!(
        "fasti-runtime-consolidate-fault-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut runtime = Runtime::<FileMemoryStore>::with_store(
        16,
        128,
        32,
        FileMemoryStore::with_faults(&path, FaultMode::Unavailable).unwrap(),
    );
    runtime.inject_world_event(0.0, 66);
    runtime.pump();
    assert_eq!(runtime.snapshot().memory_len, 1);
    assert_eq!(runtime.stats().memory_write_failures, 1);

    assert_eq!(runtime.consolidate_memory(9), Err(PortError::Unavailable));
    assert_eq!(runtime.stats().memory_consolidation_failures, 1);
    assert_eq!(
        runtime.recall_memory(MemoryKind::Episodic, 0, 1)[0].strength_bp,
        5_000
    );
    assert_eq!(runtime.snapshot().output_len, 1);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runtime_isolates_timeout_and_partial_write_faults() {
    let cases = [
        (FaultMode::Timeout, PortError::Timeout),
        (FaultMode::PartialWrite, PortError::PartialWrite),
    ];
    for (mode, expected) in cases {
        let path = std::env::temp_dir().join(format!(
            "fasti-runtime-{:?}-{}.txt",
            mode,
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        {
            let mut runtime = Runtime::<FileMemoryStore>::with_store(
                16,
                128,
                32,
                FileMemoryStore::with_faults(&path, mode).unwrap(),
            );
            runtime.inject_world_event(0.5, 99);
            assert_eq!(runtime.pump(), 2);
            assert_eq!(runtime.stats().memory_writes, 1);
            assert_eq!(runtime.stats().memory_write_failures, 1);
            assert_eq!(runtime.snapshot().memory_len, 1);
            assert_eq!(runtime.snapshot().output_len, 1);

            let fault = runtime
                .audit()
                .iter()
                .find(|event| event.kind == KIND_AUDIT_FAULT)
                .unwrap();
            assert_eq!(fault.payload.word(1), expected.code());
            assert_eq!(fault.payload.word(2), 99);
        }

        match mode {
            FaultMode::Timeout => assert!(!path.exists()),
            FaultMode::PartialWrite => {
                assert_eq!(FileMemoryStore::new(&path).unwrap().len(), 0);
                assert_eq!(std::fs::read(&path).unwrap(), Vec::<u8>::new());
            }
            _ => unreachable!(),
        }
        let _ = std::fs::remove_file(&path);
    }
}

#[test]
fn runtime_resumes_pending_maintenance_after_restart() {
    let path = std::env::temp_dir().join(format!("fasti-m12-runtime-{}.mem", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let mut store = FileMemoryStore::new(&path).unwrap();
        store
            .write(fasti_core::MemoryRecord {
                id: 1,
                time_ns: 0,
                kind: MemoryKind::Semantic,
                strength_bp: 5_000,
                content: 0,
                evidence_id: 101,
                parent_event_id: 11,
                relation_key: 0,
            })
            .unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
    }

    let mut runtime = Runtime::with_store(16, 32, 16, FileMemoryStore::new(&path).unwrap());
    assert_eq!(runtime.restore_memory().unwrap(), 1);
    assert_eq!(runtime.pending_maintenance_tasks(), vec![1, 2]);
    let resumed = runtime.resume_maintenance_batch().unwrap();
    assert_eq!(resumed.journal_error, None);
    assert_eq!(resumed.outcomes.len(), 2);
    assert!(runtime.pending_maintenance_tasks().is_empty());
    let recalled = runtime.recall_memory(MemoryKind::Semantic, 0, 10);
    assert_eq!(recalled[0].strength_bp, 7_000);
    assert_eq!(runtime.stats().memory_consolidation_batches, 1);
    assert_eq!(runtime.stats().memory_consolidations, 2);
    let _ = std::fs::remove_file(&path);
}

fn source_file(relative: &str) -> String {
    let base = std::env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{base}/src/{relative}"))
        .unwrap_or_else(|err| panic!("read {relative}: {err}"))
}

fn section<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.split_once(start)
        .unwrap_or_else(|| panic!("section start not found: {start}"))
        .1
        .split_once(end)
        .unwrap_or_else(|| panic!("section end not found: {end}"))
        .0
}

#[test]
fn m26_port_contracts_register_expected_roles() {
    let contracts = all_port_contracts();
    assert_eq!(contracts.len(), 10);

    let names: Vec<&str> = contracts.iter().map(|contract| contract.name).collect();
    assert_eq!(
        names,
        [
            "WorldPort",
            "SomaticPort",
            "NeuralPort",
            "EndocrinePort",
            "MemoryPort",
            "MotivationPort",
            "ActionPort",
            "SelfSocialPort",
            "ModelPort",
            "AuditPort",
        ]
    );

    let placeholder: Vec<&str> = contracts
        .iter()
        .filter(|contract| contract.status == PortStatus::Placeholder)
        .map(|contract| contract.name)
        .collect();
    assert_eq!(placeholder, ["SelfSocialPort", "ModelPort"]);

    let model = contracts
        .iter()
        .find(|contract| contract.name == "ModelPort")
        .unwrap();
    assert_eq!(model.status, PortStatus::Placeholder);
    assert_eq!(model.time_scale, TimeScale::L6);
    assert_eq!(model.side_effects, [PortSideEffect::ReadOnly]);

    let neural = contracts
        .iter()
        .find(|contract| contract.name == "NeuralPort")
        .unwrap();
    assert_eq!(neural.status, PortStatus::Implemented);

    let world = contracts
        .iter()
        .find(|contract| contract.name == "WorldPort")
        .unwrap();
    assert_eq!(world.status, PortStatus::Implemented);

    let audit = contracts
        .iter()
        .find(|contract| contract.name == "AuditPort")
        .unwrap();
    assert_eq!(audit.status, PortStatus::Implemented);
}

#[test]
fn role_leaves_do_not_hold_social_mirror_writer_or_store_implementations() {
    let forbidden = [
        "crate::memory",
        "crate::goal_store",
        "crate::learning_store",
        "MemoryHistory",
        "FileMemoryStore",
        "InMemoryStore",
        "SocialMirrorModel",
        "record_social_mirror",
        "KIND_SELF_MIRROR_UPDATED",
    ];

    for source in [
        "attention.rs",
        "decision.rs",
        "action.rs",
        "neural.rs",
        "goal.rs",
        "learning.rs",
        "motivation.rs",
    ] {
        let text = source_file(source);
        for token in forbidden {
            assert!(!text.contains(token), "{source} must not reference {token}");
        }
    }
}

#[test]
fn decision_context_uses_only_allowed_read_only_references() {
    let text = source_file("decision.rs");
    let context_section = section(
        &text,
        "pub struct DecisionContext {",
        "pub struct DecisionPolicy",
    );
    for allowed in [
        "Option<GoalContext>",
        "LearningHint",
        "Option<crate::other_model::OtherRelationshipRef>",
        "Option<crate::social_mirror::SelfMirrorRef>",
    ] {
        assert!(
            context_section.contains(allowed),
            "DecisionContext must allow {allowed}"
        );
    }
    for forbidden in [
        "SocialMirrorModel",
        "SelfModel",
        "OtherModel",
        "crate::runtime",
        "RuntimeSnapshot",
        "Publisher",
        "MemoryHistory",
        "MemoryStorePort",
        "GoalStorePort",
        "LearningStorePort",
        "FileMemoryStore",
        "InMemoryStore",
        "record_social_mirror",
    ] {
        assert!(
            !text.contains(forbidden),
            "decision.rs must not hold mutable entry {forbidden}"
        );
    }
    let production = text.split("#[cfg(test)]").next().unwrap();
    assert_eq!(production.matches("context.self_mirror").count(), 0);
    assert_eq!(production.matches("self_mirror:").count(), 1);
}

#[test]
fn social_mirror_module_has_no_psychological_label_tokens() {
    let text = source_file("social_mirror.rs");
    for forbidden in [
        "trust",
        "intimacy",
        "personality",
        "emotion",
        "reputation",
        "self_awareness",
        "self_conscious",
        "belief",
        "desire",
        "intention",
        "信任",
        "亲近",
        "好感",
        "人格",
        "情绪",
        "声誉",
        "自我意识",
    ] {
        assert!(
            !text.to_ascii_lowercase().contains(forbidden),
            "social_mirror.rs must not contain label token {forbidden}"
        );
    }
}

#[test]
fn audit_observer_is_append_only_and_does_not_expose_mutation() {
    let text = source_file("audit.rs");
    for forbidden in [
        "pub fn set",
        "pub fn write",
        "pub fn mutate",
        "self.events =",
    ] {
        assert!(
            !text.contains(forbidden),
            "audit.rs must not expose {forbidden}"
        );
    }
}

#[test]
fn world_test_double_and_self_social_placeholder_do_not_claim_real_semantics() {
    let text = source_file("port_contracts.rs");
    for name in ["WorldPort", "NeuralPort", "SelfSocialPort"] {
        assert!(text.contains(name));
    }
    assert!(text.contains("M26 为无操作内存假实现"));
    assert!(text.contains("M29 有界订阅邮箱按事件类型隔离"));

    let forbidden = [
        "MemoryHistory",
        "SelfSocial",
        "AttentionManager",
        "DecisionEngine",
        "FileMemoryStore",
        "InMemoryStore",
    ];
    let world = section(&text, "impl InMemoryWorldPort {", "pub trait NeuralPort");
    for token in forbidden {
        assert!(
            !world.contains(token),
            "world test double must not reference {token}"
        );
    }
}

#[test]
fn state_owners_expose_snapshots_and_validated_port_writes_only() {
    let mut somatic = SomaticState::default();
    assert!(SomaticPort::request_change(&mut somatic, SomaticField::Integrity, 1.2).is_err());
    assert_eq!(SomaticPort::snapshot(&somatic).integrity, 1.0);
    assert!(SomaticPort::request_change(&mut somatic, SomaticField::Energy, 80.0).is_ok());
    assert_eq!(SomaticPort::snapshot(&somatic).energy, 80.0);

    let mut endocrine = EndocrineState::default();
    assert!(EndocrinePort::trigger(&mut endocrine, EndocrineChannel::Hpa, -0.1).is_err());
    let baseline = EndocrinePort::snapshot(&endocrine).hpa;
    assert!(EndocrinePort::trigger(&mut endocrine, EndocrineChannel::Hpa, 0.5).is_ok());
    let peak = EndocrinePort::snapshot(&endocrine).hpa;
    assert!(peak > baseline);
    EndocrinePort::advance(&mut endocrine, 10);
    assert!(EndocrinePort::snapshot(&endocrine).hpa < peak);

    let mut motivation = MotivationState::default();
    assert!(MotivationPort::propose_interrupt(&mut motivation, 1.2).is_err());
    assert!(!MotivationPort::propose_interrupt(&mut motivation, 0.2).unwrap());
}

#[test]
fn audit_port_query_returns_read_only_event_views() {
    let mut audit = AuditRing::new(4);
    let event = Event::new(
        1,
        0,
        MODULE_WORLD,
        MODULE_NEURAL,
        KIND_WORLD_EVENT,
        Payload::default(),
    );
    AuditPort::record(&mut audit, event);
    let events = AuditPort::query(&audit);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id, 1);
}
