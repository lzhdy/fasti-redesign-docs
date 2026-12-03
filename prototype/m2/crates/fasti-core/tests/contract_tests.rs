use fasti_core::{
    bounded_channel, Event, FaultMode, FaultingStore, FileMemoryStore, MemoryStorePort, Payload,
    PortError, Runtime, KIND_AUDIT_FAULT, KIND_MEMORY_WRITTEN, KIND_WORLD_EVENT, MODULE_NEURAL,
    MODULE_WORLD,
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
                assert_eq!(
                    FileMemoryStore::new(&path).err(),
                    Some(PortError::Corrupted)
                );
            }
            _ => unreachable!(),
        }
        let _ = std::fs::remove_file(&path);
    }
}
