use std::collections::VecDeque;

use crate::event::Event;

#[derive(Clone, Debug)]
pub struct AuditRing {
    capacity: usize,
    events: VecDeque<Event>,
}

impl AuditRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            events: VecDeque::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, event: Event) {
        if self.capacity == 0 {
            return;
        }
        if self.events.len() == self.capacity {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Event> {
        self.events.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Payload, KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD};

    #[test]
    fn zero_capacity_audit_ring_drops_all_events() {
        let mut audit = AuditRing::new(0);
        for id in 1..=4 {
            audit.push(Event::new(
                id,
                0,
                MODULE_WORLD,
                MODULE_NEURAL,
                KIND_WORLD_EVENT,
                Payload::default(),
            ));
        }

        assert_eq!(audit.len(), 0);
        assert!(audit.is_empty());
        assert_eq!(audit.iter().count(), 0);
    }

    #[test]
    fn one_capacity_audit_ring_keeps_latest_event() {
        let mut audit = AuditRing::new(1);
        audit.push(Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        ));
        audit.push(Event::new(
            2,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        ));

        assert_eq!(audit.len(), 1);
        assert_eq!(
            audit.iter().map(|event| event.id).collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn audit_ring_is_bounded() {
        let mut audit = AuditRing::new(2);
        audit.push(Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        ));
        audit.push(Event::new(
            2,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        ));
        audit.push(Event::new(
            3,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        ));

        assert_eq!(audit.len(), 2);
        assert_eq!(
            audit.iter().map(|event| event.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
    }
}
