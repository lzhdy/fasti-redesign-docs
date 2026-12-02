use fasti_core::{
    bounded_channel, Event, Payload, Runtime, KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD,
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
