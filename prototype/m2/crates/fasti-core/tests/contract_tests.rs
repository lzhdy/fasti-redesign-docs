use fasti_core::{
    bounded_channel, Event, FaultMode, FaultingStore, FileMemoryStore, MemoryStorePort, Payload,
    PortError, Runtime, KIND_AUDIT_FAULT, KIND_MEMORY_CONSOLIDATED, KIND_MEMORY_RECALLED,
    KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN, KIND_WORLD_EVENT,
    MODULE_NEURAL, MODULE_WORLD,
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

        let recalled = runtime.recall_memory(KIND_MEMORY_WRITTEN, 0, 10);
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
            runtime.recall_memory(KIND_MEMORY_WRITTEN, 0, 1)[0].strength_bp,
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
        restored.recall_memory(KIND_MEMORY_WRITTEN, 0, 1)[0].strength_bp,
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
            runtime.recall_memory(KIND_MEMORY_WRITTEN, 0, 1)[0].strength_bp,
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
        runtime.recall_memory(KIND_MEMORY_WRITTEN, 0, 1)[0].strength_bp,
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
        runtime.recall_memory(KIND_MEMORY_WRITTEN, 0, 1)[0].strength_bp,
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
                kind: 1,
                strength_bp: 5_000,
                content: 0,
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
    let recalled = runtime.recall_memory(1, 0, 10);
    assert_eq!(recalled[0].strength_bp, 7_000);
    assert_eq!(runtime.stats().memory_consolidation_batches, 1);
    assert_eq!(runtime.stats().memory_consolidations, 2);
    let _ = std::fs::remove_file(&path);
}
