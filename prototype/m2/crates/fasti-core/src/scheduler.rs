#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneId {
    L0Reflex,
    L1Neural,
    L2Cognitive,
    L3Regulation,
    L4Memory,
    L5Maintenance,
    L6Model,
}

impl LaneId {
    pub const ALL: [LaneId; 7] = [
        LaneId::L0Reflex,
        LaneId::L1Neural,
        LaneId::L2Cognitive,
        LaneId::L3Regulation,
        LaneId::L4Memory,
        LaneId::L5Maintenance,
        LaneId::L6Model,
    ];

    pub const fn default_period_ns(self) -> u64 {
        match self {
            LaneId::L0Reflex => 1_000_000,
            LaneId::L1Neural => 5_000_000,
            LaneId::L2Cognitive => 50_000_000,
            LaneId::L3Regulation => 100_000_000,
            LaneId::L4Memory => 10_000_000,
            LaneId::L5Maintenance => 1_000_000_000,
            LaneId::L6Model => 100_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LaneState {
    id: LaneId,
    period_ns: u64,
    next_due_ns: u64,
}

#[derive(Clone, Debug)]
pub struct MultiRateScheduler {
    lanes: [LaneState; 7],
    pending: [bool; 7],
}

impl Default for MultiRateScheduler {
    fn default() -> Self {
        Self {
            lanes: LaneId::ALL.map(|id| LaneState {
                id,
                period_ns: id.default_period_ns(),
                next_due_ns: 0,
            }),
            pending: [false; 7],
        }
    }
}

impl MultiRateScheduler {
    pub fn poll(&mut self, now_ns: u64) -> [Option<LaneId>; 7] {
        self.refresh(now_ns);
        self.due_lanes()
    }

    pub fn refresh(&mut self, now_ns: u64) {
        for (index, lane) in self.lanes.iter_mut().enumerate() {
            if !self.pending[index] && now_ns >= lane.next_due_ns {
                self.pending[index] = true;
                lane.next_due_ns = lane.next_due_ns.saturating_add(lane.period_ns);
                while now_ns >= lane.next_due_ns {
                    lane.next_due_ns = lane.next_due_ns.saturating_add(lane.period_ns);
                }
            }
        }
    }

    pub fn due_lanes(&self) -> [Option<LaneId>; 7] {
        let mut due = [None; 7];
        for (index, &is_pending) in self.pending.iter().enumerate() {
            if is_pending {
                due[index] = Some(self.lanes[index].id);
            }
        }
        due
    }

    pub fn pop_due(&mut self) -> Option<LaneId> {
        for (index, &is_pending) in self.pending.iter().enumerate() {
            if is_pending {
                self.pending[index] = false;
                return Some(self.lanes[index].id);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_fire_in_priority_order() {
        let mut scheduler = MultiRateScheduler::default();
        let due = scheduler.poll(0);
        let ids = due.iter().flatten().copied().collect::<Vec<_>>();
        assert_eq!(ids, LaneId::ALL.to_vec());
    }

    #[test]
    fn backlog_keeps_unserved_lanes_and_preserves_priority() {
        let mut scheduler = MultiRateScheduler::default();
        let due = scheduler.poll(0);
        let ids = due.iter().flatten().copied().collect::<Vec<_>>();
        assert_eq!(ids, LaneId::ALL.to_vec());

        assert_eq!(scheduler.pop_due(), Some(LaneId::L0Reflex));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L1Neural));
        let due = scheduler.due_lanes();
        assert_eq!(due[0], None);
        assert_eq!(due[1], None);
        assert_eq!(due[2], Some(LaneId::L2Cognitive));

        let due = scheduler.poll(1_000_000);
        assert_eq!(due[0], Some(LaneId::L0Reflex));
        assert_eq!(due[2], Some(LaneId::L2Cognitive));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L0Reflex));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L2Cognitive));
    }

    #[test]
    fn pending_lane_coalesces_repeated_deadlines_into_one_bounded_slot() {
        let mut scheduler = MultiRateScheduler::default();
        assert_eq!(scheduler.poll(0)[0], Some(LaneId::L0Reflex));
        assert_eq!(scheduler.poll(1_000_000)[0], Some(LaneId::L0Reflex));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L0Reflex));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L1Neural));
        assert_eq!(scheduler.pop_due(), Some(LaneId::L2Cognitive));
    }
}
