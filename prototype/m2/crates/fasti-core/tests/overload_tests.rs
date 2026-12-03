use fasti_core::{Event, Payload, Runtime, WorldEventError, MODULE_NEURAL, MODULE_WORLD};

const NO_OP_EVENT_KIND: u16 = 9_999;

#[test]
fn overload_reports_drops_without_blocking() {
    let mut runtime = Runtime::new(1, 64, 16);
    assert!(runtime.try_inject_world_event(0.1, 1).is_ok());
    let error = runtime.try_inject_world_event(0.1, 2).unwrap_err();
    assert!(matches!(error, WorldEventError::Bus(_)));

    let stats = runtime.stats();
    assert_eq!(stats.world_events_injected, 2);
    assert_eq!(stats.world_events_enqueued, 1);
    assert_eq!(stats.world_events_dropped, 1);
}

#[test]
fn inject_world_event_returns_the_event_even_when_the_queue_is_full() {
    let mut runtime = Runtime::new(1, 64, 16);
    runtime.inject_world_event(0.1, 1);
    let dropped = runtime.inject_world_event(0.1, 2);

    assert_eq!(dropped.id, 2);
    assert_eq!(runtime.stats().world_events_dropped, 1);
}

#[test]
fn output_queue_is_bounded_and_reports_overflow() {
    let mut runtime = Runtime::new(1, 64, 16);
    for id in 0..3 {
        runtime.try_inject_world_event(0.1, id).unwrap();
        runtime.pump();
    }

    let snapshot = runtime.snapshot();
    let stats = runtime.stats();
    assert_eq!(snapshot.output_len, 1);
    assert_eq!(stats.outputs_dropped, 2);
    assert_eq!(stats.actions_enqueued, 3);
    assert_eq!(stats.actions_dropped, 0);
}

#[test]
fn pump_batch_limits_events_handled_per_call() {
    let mut runtime = Runtime::new(8, 64, 16);
    let publisher = runtime.publisher();
    for id in 0..5 {
        publisher
            .publish(Event::new(
                id,
                0,
                MODULE_WORLD,
                MODULE_NEURAL,
                NO_OP_EVENT_KIND,
                Payload::default(),
            ))
            .unwrap();
    }

    assert_eq!(runtime.pump_batch(2), 2);
    assert_eq!(runtime.pump_batch(2), 2);
    assert_eq!(runtime.pump_batch(2), 1);
    assert_eq!(runtime.pump_batch(2), 0);
    assert_eq!(runtime.stats().events_handled, 5);
}

#[test]
fn drain_outputs_returns_only_the_bounded_batch() {
    let mut runtime = Runtime::new(2, 64, 16);
    for id in 0..3 {
        runtime.try_inject_world_event(0.1, id).unwrap();
        runtime.pump();
    }

    let drained = runtime.drain_outputs().count();
    assert_eq!(drained, 2);
    assert_eq!(runtime.snapshot().output_len, 0);
    assert_eq!(runtime.stats().outputs_dropped, 1);
}
