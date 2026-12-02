use std::sync::mpsc::{self, Receiver, RecvError, SyncSender, TryRecvError, TrySendError};

use crate::event::Event;

#[derive(Clone, Debug)]
pub struct Publisher {
    sender: SyncSender<Event>,
    capacity: usize,
}

impl Publisher {
    pub fn publish(&self, event: Event) -> Result<(), PublishError> {
        self.sender.try_send(event).map_err(|error| match error {
            TrySendError::Full(event) => PublishError::Full(event),
            TrySendError::Disconnected(event) => PublishError::Disconnected(event),
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

#[derive(Debug)]
pub struct Subscriber {
    receiver: Receiver<Event>,
}

impl Subscriber {
    pub fn receive(&self) -> Result<Event, RecvError> {
        self.receiver.recv()
    }

    pub fn try_receive(&self) -> Result<Event, TryRecvError> {
        self.receiver.try_recv()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishError {
    Full(Event),
    Disconnected(Event),
}

pub fn bounded_channel(capacity: usize) -> (Publisher, Subscriber) {
    let (sender, receiver) = mpsc::sync_channel(capacity);
    (Publisher { sender, capacity }, Subscriber { receiver })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Payload, KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD};

    #[test]
    fn bounded_channel_preserves_order() {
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
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        publisher.publish(first).unwrap();
        publisher.publish(second).unwrap();

        assert_eq!(subscriber.try_receive().unwrap(), first);
        assert_eq!(subscriber.try_receive().unwrap(), second);
    }

    #[test]
    fn full_queue_does_not_block() {
        let (publisher, _subscriber) = bounded_channel(1);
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
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        publisher.publish(first).unwrap();

        assert!(matches!(
            publisher.publish(second),
            Err(PublishError::Full(_))
        ));
    }

    #[test]
    fn disconnected_subscriber_returns_immediately() {
        let (publisher, subscriber) = bounded_channel(1);
        drop(subscriber);
        let event = Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );

        assert!(matches!(
            publisher.publish(event),
            Err(PublishError::Disconnected(_))
        ));
    }
}
