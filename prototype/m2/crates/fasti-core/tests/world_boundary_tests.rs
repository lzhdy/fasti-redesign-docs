use fasti_core::{
    decode_world_envelope, Event, Payload, PortError, Runtime, WorldEventError, WorldInputRequest,
    WorldObserverRole, KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD,
};

#[test]
fn runtime_accepts_other_and_observer_world_envelopes() {
    let mut runtime = Runtime::new(16, 128, 32);

    let other = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.42, 401, 77))
        .unwrap();
    assert_eq!(other.source, MODULE_WORLD);
    assert_eq!(other.target, MODULE_NEURAL);
    assert_eq!(other.kind, KIND_WORLD_EVENT);
    let meta = decode_world_envelope(other.payload).unwrap();
    assert_eq!(meta.observer_id, 23);
    assert_eq!(meta.observer_role, WorldObserverRole::Other);
    assert_eq!(meta.correlation_id, 77);

    let observer = runtime
        .inject_world_envelope(WorldInputRequest::observer(44, 0.0, 402, 78))
        .unwrap();
    let meta = decode_world_envelope(observer.payload).unwrap();
    assert_eq!(meta.observer_id, 44);
    assert_eq!(meta.observer_role, WorldObserverRole::Observer);

    let legacy = runtime.inject_world_event(0.1, 403);
    let meta = decode_world_envelope(legacy.payload).unwrap();
    assert_eq!(meta.observer_id, 1);
    assert_eq!(meta.observer_role, WorldObserverRole::Environment);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.id == other.id && event.kind == KIND_WORLD_EVENT));
}

#[test]
fn invalid_envelope_is_rejected_before_bus_and_audit() {
    let mut runtime = Runtime::new(16, 128, 32);
    let invalid_identity = WorldInputRequest {
        observer_id: 0,
        observer_role: WorldObserverRole::Observer,
        threat: 0.1,
        content: 1,
        correlation_id: 0,
    };
    assert_eq!(
        runtime.inject_world_envelope(invalid_identity),
        Err(PortError::InvalidInput)
    );
    assert_eq!(
        runtime.inject_world_envelope(WorldInputRequest::environment(f64::NAN, 2)),
        Err(PortError::InvalidInput)
    );
    assert_eq!(
        runtime.inject_world_envelope(WorldInputRequest::environment(-0.01, 3)),
        Err(PortError::InvalidInput)
    );

    let stats = runtime.stats();
    assert_eq!(stats.world_events_injected, 0);
    assert_eq!(stats.world_events_enqueued, 0);
    assert_eq!(runtime.queue_len(), 0);
    assert_eq!(runtime.audit().len(), 0);
}

#[test]
fn legacy_numeric_try_api_reports_boundary_errors_without_panic() {
    let mut runtime = Runtime::new(16, 128, 32);

    assert!(matches!(
        runtime.try_inject_world_event(1.01, 1),
        Err(WorldEventError::Boundary(PortError::InvalidInput))
    ));
    assert_eq!(runtime.stats().world_events_injected, 0);
    assert_eq!(runtime.queue_len(), 0);
    assert_eq!(runtime.audit().len(), 0);
}

#[test]
fn authorized_action_leaves_runtime_through_world_output_boundary() {
    let mut runtime = Runtime::new(16, 256, 16);
    runtime
        .inject_world_envelope(WorldInputRequest::other(9, 0.6, 42, 3))
        .unwrap();
    runtime.pump();

    let outputs: Vec<_> = runtime.outputs().copied().collect();
    assert_eq!(outputs.len(), 1);
    let action = outputs[0];
    assert_eq!(action.kind, KIND_WORLD_ACTION);
    assert_eq!(action.target, MODULE_WORLD);
    assert_ne!(action.payload.word(0), 0);
    assert_eq!(runtime.snapshot().output_len, 1);

    let drained: Vec<_> = runtime.drain_outputs().collect();
    assert_eq!(drained.len(), 1);
    assert_eq!(runtime.snapshot().output_len, 0);
}

#[test]
fn runtime_rejects_malformed_action_event_at_world_boundary() {
    let mut runtime = Runtime::new(4, 64, 16);
    runtime
        .publisher()
        .publish(Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_ACTION,
            Payload::default(),
        ))
        .unwrap();

    assert_eq!(runtime.pump(), 1);
    assert_eq!(runtime.snapshot().output_len, 0);
    assert_eq!(runtime.stats().sandbox_action_failures, 1);
}

#[test]
fn world_boundary_source_has_no_internal_module_dependencies() {
    let source = std::fs::read_to_string(format!(
        "{}/src/world_boundary.rs",
        std::env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read world_boundary.rs");

    for forbidden in [
        "crate::runtime",
        "crate::attention",
        "crate::decision",
        "crate::action",
        "crate::somatic",
        "crate::memory",
        "crate::motivation",
        "crate::goal",
        "crate::endocrine",
        "AttentionManager",
        "DecisionEngine",
        "ActionGate",
        "SomaticState",
        "MemoryHistory",
        "MotivationState",
        "BrainRoles",
        "User",
    ] {
        assert!(
            !source.contains(forbidden),
            "world_boundary.rs must not reference {forbidden}"
        );
    }

    for role in [
        WorldObserverRole::Environment,
        WorldObserverRole::Other,
        WorldObserverRole::Observer,
    ] {
        assert!(matches!(
            WorldObserverRole::try_from_code(role.code()),
            Ok(parsed) if parsed == role
        ));
    }
    assert_eq!(
        WorldObserverRole::try_from_code(0),
        Err(PortError::InvalidInput)
    );
    assert_eq!(
        WorldObserverRole::try_from_code(4),
        Err(PortError::InvalidInput)
    );
}
