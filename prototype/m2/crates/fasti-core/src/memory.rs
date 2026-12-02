use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRecord {
    pub id: u32,
    pub time_ns: u64,
    pub kind: u16,
    pub content: u64,
    pub strength_bp: u16,
}

#[derive(Clone, Debug)]
pub struct MemoryHistory {
    capacity: usize,
    records: VecDeque<MemoryRecord>,
    next_id: u32,
}

impl MemoryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            records: VecDeque::with_capacity(capacity),
            next_id: 1,
        }
    }

    pub fn write(&mut self, time_ns: u64, kind: u16, content: u64) -> MemoryRecord {
        let record = MemoryRecord {
            id: self.next_id,
            time_ns,
            kind,
            content,
            strength_bp: 5000,
        };
        self.next_id = self.next_id.wrapping_add(1);
        if self.records.len() == self.capacity {
            self.records.pop_front();
        }
        self.records.push_back(record);
        record
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn replay(&self, since_ns: u64) -> impl Iterator<Item = &MemoryRecord> {
        self.records
            .iter()
            .filter(move |record| record.time_ns >= since_ns)
    }

    pub fn consolidate(&mut self) {
        for record in &mut self.records {
            record.strength_bp = (record.strength_bp + 1000).min(10000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_is_bounded() {
        let mut memory = MemoryHistory::new(2);
        memory.write(0, 1, 10);
        memory.write(1, 1, 20);
        memory.write(2, 1, 30);

        assert_eq!(memory.len(), 2);
        assert_eq!(
            memory.replay(0).map(|r| r.content).collect::<Vec<_>>(),
            vec![20, 30]
        );
    }

    #[test]
    fn consolidation_increases_strength() {
        let mut memory = MemoryHistory::new(2);
        let before = memory.write(0, 1, 10);
        memory.consolidate();
        let after = memory.replay(0).next().unwrap();
        assert!(after.strength_bp > before.strength_bp);
    }
}
