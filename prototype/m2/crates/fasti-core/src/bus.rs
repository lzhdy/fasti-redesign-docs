use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvError, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;

use crate::event::Event;

#[derive(Clone, Debug)]
pub struct Publisher {
    sender: SyncSender<Event>,
    capacity: usize,
    depth: Arc<AtomicUsize>,
}

impl Publisher {
    pub fn publish(&self, event: Event) -> Result<(), PublishError> {
        self.depth.fetch_add(1, Ordering::AcqRel);
        if let Err(error) = self.sender.try_send(event) {
            self.depth.fetch_sub(1, Ordering::AcqRel);
            return Err(match error {
                TrySendError::Full(event) => PublishError::Full(event),
                TrySendError::Disconnected(event) => PublishError::Disconnected(event),
            });
        }
        Ok(())
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

#[derive(Debug)]
pub struct Subscriber {
    receiver: Receiver<Event>,
    depth: Arc<AtomicUsize>,
}

impl Subscriber {
    pub fn receive(&self) -> Result<Event, RecvError> {
        let event = self.receiver.recv()?;
        self.depth.fetch_sub(1, Ordering::AcqRel);
        Ok(event)
    }

    pub fn try_receive(&self) -> Result<Event, TryRecvError> {
        let event = self.receiver.try_recv()?;
        self.depth.fetch_sub(1, Ordering::AcqRel);
        Ok(event)
    }

    pub fn len(&self) -> usize {
        self.depth.load(Ordering::Acquire)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishError {
    Full(Event),
    Disconnected(Event),
}

pub fn bounded_channel(capacity: usize) -> (Publisher, Subscriber) {
    let (sender, receiver) = mpsc::sync_channel(capacity);
    let depth = Arc::new(AtomicUsize::new(0));
    (
        Publisher {
            sender,
            capacity,
            depth: Arc::clone(&depth),
        },
        Subscriber { receiver, depth },
    )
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
    fn depth_tracks_publish_and_receive() {
        let (publisher, subscriber) = bounded_channel(2);
        let event = Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        assert_eq!(subscriber.len(), 0);
        publisher.publish(event).unwrap();
        assert_eq!(subscriber.len(), 1);
        assert!(subscriber.try_receive().is_ok());
        assert!(subscriber.is_empty());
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
