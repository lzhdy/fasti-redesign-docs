use crate::event::{Event, Payload};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogicalClock {
    now_ns: u64,
    next_id: u32,
}

impl LogicalClock {
    pub const fn new() -> Self {
        Self {
            now_ns: 0,
            next_id: 1,
        }
    }

    pub const fn now_ns(&self) -> u64 {
        self.now_ns
    }

    pub const fn next_id(&self) -> u32 {
        self.next_id
    }

    pub fn advance_ns(&mut self, delta_ns: u64) {
        self.now_ns = self.now_ns.saturating_add(delta_ns);
    }

    pub fn make_event(&mut self, source: u16, target: u16, kind: u16, payload: Payload) -> Event {
        let event = Event::new(self.next_id, self.now_ns, source, target, kind, payload);
        self.next_id = self.next_id.wrapping_add(1);
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KIND_WORLD_EVENT, MODULE_NEURAL, MODULE_WORLD};

    #[test]
    fn event_ids_and_time_are_deterministic() {
        let mut clock = LogicalClock::new();
        let first = clock.make_event(
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        clock.advance_ns(1_000_000);
        let second = clock
            .make_event(
                MODULE_WORLD,
                MODULE_NEURAL,
                KIND_WORLD_EVENT,
                Payload::default(),
            )
            .with_parent(first.id);

        assert_eq!(first.id, 1);
        assert_eq!(first.time_ns, 0);
        assert_eq!(second.id, 2);
        assert_eq!(second.time_ns, 1_000_000);
        assert_eq!(second.parents, [1, 0]);
        assert_eq!(second.parent_len, 1);
    }
}
