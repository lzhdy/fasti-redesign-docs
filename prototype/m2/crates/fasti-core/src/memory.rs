use std::collections::BTreeMap;
use std::ops::Bound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRecord {
    pub id: u32,
    pub time_ns: u64,
    pub kind: u16,
    pub content: u64,
    pub strength_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryRestoreError {
    InvalidId,
    DuplicateId,
    InvalidStrength,
    IdOverflow,
}

#[derive(Clone, Debug)]
pub struct MemoryHistory {
    capacity: usize,
    records: BTreeMap<(u64, u32), MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), ()>,
    content_index: BTreeMap<u64, u32>,
    next_id: u32,
}

impl MemoryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            records: BTreeMap::new(),
            kind_index: BTreeMap::new(),
            content_index: BTreeMap::new(),
            next_id: 1,
        }
    }

    pub fn write(&mut self, time_ns: u64, kind: u16, content: u64) -> MemoryRecord {
        self.write_with_strength(time_ns, kind, content, 5_000)
    }

    pub fn write_with_strength(
        &mut self,
        time_ns: u64,
        kind: u16,
        content: u64,
        strength_bp: u16,
    ) -> MemoryRecord {
        let record = MemoryRecord {
            id: self.next_id,
            time_ns,
            kind,
            content,
            strength_bp: strength_bp.min(10_000),
        };
        self.next_id = self.next_id.wrapping_add(1);
        if self.capacity == 0 {
            return record;
        }
        if self.records.len() == self.capacity {
            if let Some(((time_ns, id), evicted)) = self.records.pop_first() {
                self.kind_index.remove(&(evicted.kind, time_ns, id));
                self.remove_content_index(evicted.content);
            }
        }
        self.kind_index
            .insert((record.kind, record.time_ns, record.id), ());
        *self.content_index.entry(record.content).or_insert(0) += 1;
        self.records.insert((record.time_ns, record.id), record);
        record
    }

    pub fn restore(&mut self, mut records: Vec<MemoryRecord>) -> Result<usize, MemoryRestoreError> {
        records.sort_by_key(|record| record.id);
        if records.iter().any(|record| record.id == 0) {
            return Err(MemoryRestoreError::InvalidId);
        }
        if records.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err(MemoryRestoreError::DuplicateId);
        }
        if records.iter().any(|record| record.strength_bp > 10_000) {
            return Err(MemoryRestoreError::InvalidStrength);
        }
        let next_id = records
            .last()
            .map(|record| record.id)
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(MemoryRestoreError::IdOverflow)?;

        records.sort_by_key(|record| (record.time_ns, record.id));
        let keep_from = records.len().saturating_sub(self.capacity);
        self.records.clear();
        self.kind_index.clear();
        self.content_index.clear();
        for record in records.into_iter().skip(keep_from).take(self.capacity) {
            self.kind_index
                .insert((record.kind, record.time_ns, record.id), ());
            *self.content_index.entry(record.content).or_insert(0) += 1;
            self.records.insert((record.time_ns, record.id), record);
        }
        self.next_id = next_id;
        Ok(self.records.len())
    }

    pub fn contains_content(&self, content: u64) -> bool {
        self.content_index.contains_key(&content)
    }

    pub fn recall(&self, kind: u16, since_ns: u64, limit: usize) -> Vec<MemoryRecord> {
        if limit == 0 {
            return Vec::new();
        }
        let start = Bound::Included((kind, since_ns, 0));
        let end = if kind == u16::MAX {
            Bound::Unbounded
        } else {
            Bound::Excluded((kind + 1, 0, 0))
        };
        self.kind_index
            .range((start, end))
            .rev()
            .take_while(|(key, _)| key.0 == kind)
            .filter_map(|((_, time_ns, id), _)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn replay(&self, since_ns: u64) -> impl Iterator<Item = &MemoryRecord> {
        self.records
            .range((since_ns, 0)..)
            .map(|(_, record)| record)
    }

    fn remove_content_index(&mut self, content: u64) {
        if let Some(count) = self.content_index.get_mut(&content) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.content_index.remove(&content);
            }
        }
    }

    pub fn consolidate(&mut self) {
        self.consolidate_by(1);
    }

    pub fn consolidate_by(&mut self, steps: usize) {
        let increment = (steps.min(10) as u16) * 1_000;
        for record in self.records.values_mut() {
            record.strength_bp = record.strength_bp.saturating_add(increment).min(10_000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_index_tracks_duplicates_eviction_and_restore() {
        let mut memory = MemoryHistory::new(2);
        memory.write(0, 1, 10);
        memory.write(1, 1, 10);
        assert!(memory.contains_content(10));
        memory.write(2, 1, 20);
        assert!(memory.contains_content(10));
        memory.write(3, 1, 30);
        assert!(!memory.contains_content(10));
        assert!(memory.contains_content(20));
        assert!(memory.contains_content(30));

        let mut restored = MemoryHistory::new(2);
        restored
            .restore(memory.replay(0).copied().collect())
            .unwrap();
        assert!(restored.contains_content(20));
        assert!(restored.contains_content(30));
        assert!(!restored.contains_content(10));
    }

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
        assert_eq!(memory.recall(1, 0, 10).len(), 2);
    }

    #[test]
    fn recall_index_is_updated_on_eviction_and_restore() {
        let mut memory = MemoryHistory::new(2);
        memory.write(0, 1, 10);
        memory.write(1, 2, 20);
        memory.write(2, 1, 30);
        assert_eq!(
            memory
                .recall(1, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![3]
        );

        let mut target = MemoryHistory::new(2);
        target.write(0, 9, 90);
        target
            .restore(memory.replay(0).copied().collect::<Vec<_>>())
            .unwrap();
        assert_eq!(
            target
                .recall(2, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![2]
        );
        assert_eq!(
            target
                .recall(1, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![3]
        );
    }

    #[test]
    fn explicit_strength_is_bounded_and_default_write_remains_neutral() {
        let mut memory = MemoryHistory::new(4);
        let default_record = memory.write(0, 1, 10);
        assert_eq!(default_record.strength_bp, 5_000);
        let boosted = memory.write_with_strength(1, 1, 11, 7_500);
        assert_eq!(boosted.strength_bp, 7_500);
        let capped = memory.write_with_strength(2, 1, 12, 12_000);
        assert_eq!(capped.strength_bp, 10_000);
    }

    #[test]
    fn consolidation_increases_strength() {
        let mut memory = MemoryHistory::new(2);
        let before = memory.write(0, 1, 10);
        memory.consolidate();
        let after = memory.replay(0).next().unwrap();
        assert!(after.strength_bp > before.strength_bp);
    }

    #[test]
    fn batch_consolidation_is_capped() {
        let mut memory = MemoryHistory::new(1);
        memory.write(0, 1, 10);
        memory.consolidate_by(3);
        assert_eq!(memory.replay(0).next().unwrap().strength_bp, 8_000);
        memory.consolidate_by(100);
        assert_eq!(memory.replay(0).next().unwrap().strength_bp, 10_000);
    }

    #[test]
    fn zero_capacity_does_not_retain_records() {
        let mut memory = MemoryHistory::new(0);
        memory.write(0, 1, 10);
        assert_eq!(memory.len(), 0);
    }

    #[test]
    fn recall_filters_kind_and_time_and_returns_newest_first() {
        let mut memory = MemoryHistory::new(8);
        memory.write(10, 1, 100);
        memory.write(20, 1, 200);
        memory.write(30, 2, 300);
        memory.write(40, 1, 400);

        let recalled = memory.recall(1, 20, 2);
        assert_eq!(
            recalled
                .iter()
                .map(|record| record.content)
                .collect::<Vec<_>>(),
            vec![400, 200]
        );
        assert!(memory.recall(1, 0, 0).is_empty());
    }

    #[test]
    fn restore_sorts_bounds_and_continues_ids() {
        let mut memory = MemoryHistory::new(2);
        let records = vec![
            MemoryRecord {
                id: 3,
                time_ns: 30,
                kind: 1,
                content: 300,
                strength_bp: 5_000,
            },
            MemoryRecord {
                id: 1,
                time_ns: 10,
                kind: 1,
                content: 100,
                strength_bp: 5_000,
            },
            MemoryRecord {
                id: 2,
                time_ns: 20,
                kind: 1,
                content: 200,
                strength_bp: 5_000,
            },
        ];

        assert_eq!(memory.restore(records).unwrap(), 2);
        assert_eq!(
            memory.replay(0).map(|record| record.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert_eq!(memory.write(40, 1, 400).id, 4);
    }

    #[test]
    fn restore_rejects_invalid_records_without_mutating_history() {
        let mut memory = MemoryHistory::new(4);
        memory.write(1, 1, 10);
        let before = memory.replay(0).copied().collect::<Vec<_>>();
        let valid = MemoryRecord {
            id: 2,
            time_ns: 2,
            kind: 1,
            content: 20,
            strength_bp: 5_000,
        };
        let cases = vec![
            (
                vec![MemoryRecord { id: 0, ..valid }],
                MemoryRestoreError::InvalidId,
            ),
            (vec![valid, valid], MemoryRestoreError::DuplicateId),
            (
                vec![MemoryRecord {
                    strength_bp: 10_001,
                    ..valid
                }],
                MemoryRestoreError::InvalidStrength,
            ),
            (
                vec![MemoryRecord {
                    id: u32::MAX,
                    ..valid
                }],
                MemoryRestoreError::IdOverflow,
            ),
        ];

        for (records, expected) in cases {
            assert_eq!(memory.restore(records), Err(expected));
            assert_eq!(memory.replay(0).copied().collect::<Vec<_>>(), before);
        }
    }
}
