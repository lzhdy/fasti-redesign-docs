use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryKind {
    Episodic = 0,
    Semantic = 1,
    Procedural = 2,
    Relational = 3,
}

impl MemoryKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, MemoryRestoreError> {
        match code {
            0 => Ok(Self::Episodic),
            1 => Ok(Self::Semantic),
            2 => Ok(Self::Procedural),
            3 => Ok(Self::Relational),
            _ => Err(MemoryRestoreError::InvalidKind),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryWriteRequest {
    pub time_ns: u64,
    pub kind: MemoryKind,
    pub content: u64,
    pub strength_bp: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub relation_key: u64,
}

impl MemoryWriteRequest {
    pub const fn episodic(
        time_ns: u64,
        content: u64,
        evidence_id: u64,
        parent_event_id: u32,
    ) -> Self {
        Self {
            time_ns,
            kind: MemoryKind::Episodic,
            content,
            strength_bp: 5_000,
            evidence_id,
            parent_event_id,
            relation_key: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRecord {
    pub id: u32,
    pub time_ns: u64,
    pub kind: MemoryKind,
    pub content: u64,
    pub strength_bp: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub relation_key: u64,
}

/// 记忆强度上界（基点）。写入侧饱和到该值，恢复侧拒绝超过该值的记录。
pub const MAX_STRENGTH_BP: u16 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryRestoreError {
    InvalidId,
    DuplicateId,
    InvalidStrength,
    InvalidKind,
    InvalidEvidence,
    InvalidParent,
    InvalidRelation,
    IdOverflow,
}

/// 写入侧判据错误。写入与恢复共用同一套记录级判据，区别只有两点：
/// 写入侧不接受 legacy 零证据 Episodic 形状（legacy 兼容只属于恢复侧），
/// 写入侧对强度做饱和而不是拒绝（饱和后的值必然满足恢复侧判据）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryWriteError {
    InvalidEvidence,
    InvalidParent,
    InvalidRelation,
    IdOverflow,
}

impl MemoryWriteError {
    /// 审计故障码。取值落在 101–104，与 `PortError::code()` 的 1–8 区间不重叠。
    pub const fn code(self) -> u64 {
        match self {
            Self::InvalidEvidence => 101,
            Self::InvalidParent => 102,
            Self::InvalidRelation => 103,
            Self::IdOverflow => 104,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MemoryHistory {
    capacity: usize,
    records: BTreeMap<(u64, u32), MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), ()>,
    content_index: BTreeMap<u64, u32>,
    evidence_index: BTreeMap<(u64, u32), u64>,
    parent_index: BTreeMap<(u32, u32), ()>,
    relation_index: BTreeMap<(u64, u64, u32), ()>,
    rollback_tombstones: BTreeSet<u32>,
    next_id: u32,
}

impl MemoryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            records: BTreeMap::new(),
            kind_index: BTreeMap::new(),
            content_index: BTreeMap::new(),
            evidence_index: BTreeMap::new(),
            parent_index: BTreeMap::new(),
            relation_index: BTreeMap::new(),
            rollback_tombstones: BTreeSet::new(),
            next_id: 1,
        }
    }

    /// 写入一条记忆记录。
    ///
    /// 判据与 `restore()` 对齐：**任何由 `write()` 产出的记录，`restore()` 一定接受**
    /// （不变式「写入即合法」）。因此写入前先校验，校验失败不分配 ID、不改动任何索引与
    /// `next_id`，调用方必须按 fail-closed 处理。
    ///
    /// 与恢复侧的两处有意差异：
    /// 1. 写入侧拒绝 legacy 零证据 Episodic 形状（新生产记录必须带非零证据与父事件）；
    ///    legacy 兼容只保留在恢复侧，用于读取旧文件。
    /// 2. 写入侧把 `strength_bp` 饱和到 [`MAX_STRENGTH_BP`]，不拒绝越界强度。
    pub fn write(&mut self, request: MemoryWriteRequest) -> Result<MemoryRecord, MemoryWriteError> {
        let id = self.next_id;
        // 与恢复侧一致：记录 ID 必须还能再分配下一个 ID，否则该记录永远无法被 restore 接受。
        let next_id = id.checked_add(1).ok_or(MemoryWriteError::IdOverflow)?;
        let record = MemoryRecord {
            id,
            time_ns: request.time_ns,
            kind: request.kind,
            content: request.content,
            strength_bp: request.strength_bp.min(MAX_STRENGTH_BP),
            evidence_id: request.evidence_id,
            parent_event_id: request.parent_event_id,
            relation_key: request.relation_key,
        };
        Self::validate_new_record(&record)?;
        self.next_id = next_id;
        if self.capacity == 0 {
            return Ok(record);
        }
        if self.records.len() == self.capacity {
            if let Some(((time_ns, id), evicted)) = self.records.pop_first() {
                self.remove_record_indexes(&evicted, time_ns, id);
            }
        }
        self.insert_record_indexes(&record);
        self.records.insert((record.time_ns, record.id), record);
        Ok(record)
    }

    pub fn restore(&mut self, mut records: Vec<MemoryRecord>) -> Result<usize, MemoryRestoreError> {
        records.sort_by_key(|record| record.id);
        if records.iter().any(|record| record.id == 0) {
            return Err(MemoryRestoreError::InvalidId);
        }
        if records.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err(MemoryRestoreError::DuplicateId);
        }
        for record in &records {
            Self::validate_restored_record(record)?;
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
        self.evidence_index.clear();
        self.parent_index.clear();
        self.relation_index.clear();
        self.rollback_tombstones.clear();
        for record in records.into_iter().skip(keep_from).take(self.capacity) {
            self.insert_record_indexes(&record);
            self.records.insert((record.time_ns, record.id), record);
        }
        self.next_id = next_id;
        Ok(self.records.len())
    }

    /// 写入侧判据：证据与父事件必须非零，关系键必须与类型一致。
    /// 不接受 legacy 零证据 Episodic 形状——legacy 兼容只属于恢复侧。
    fn validate_new_record(record: &MemoryRecord) -> Result<(), MemoryWriteError> {
        if record.evidence_id == 0 {
            return Err(MemoryWriteError::InvalidEvidence);
        }
        if record.parent_event_id == 0 {
            return Err(MemoryWriteError::InvalidParent);
        }
        Self::validate_relation(record).map_err(|_| MemoryWriteError::InvalidRelation)
    }

    fn validate_restored_record(record: &MemoryRecord) -> Result<(), MemoryRestoreError> {
        if record.strength_bp > MAX_STRENGTH_BP {
            return Err(MemoryRestoreError::InvalidStrength);
        }
        let legacy_episodic = record.kind == MemoryKind::Episodic
            && record.evidence_id == 0
            && record.parent_event_id == 0
            && record.relation_key == 0;
        if !legacy_episodic {
            if record.evidence_id == 0 {
                return Err(MemoryRestoreError::InvalidEvidence);
            }
            if record.parent_event_id == 0 {
                return Err(MemoryRestoreError::InvalidParent);
            }
        }
        Self::validate_relation(record)
    }

    fn validate_relation(record: &MemoryRecord) -> Result<(), MemoryRestoreError> {
        let relation_valid = match record.kind {
            MemoryKind::Relational => record.relation_key != 0,
            _ => record.relation_key == 0,
        };
        if !relation_valid {
            return Err(MemoryRestoreError::InvalidRelation);
        }
        Ok(())
    }

    pub fn contains_content(&self, content: u64) -> bool {
        self.content_index.contains_key(&content)
    }

    pub fn is_rolled_back(&self, id: u32) -> bool {
        self.rollback_tombstones.contains(&id)
    }

    pub fn rollback_tombstones(&self) -> impl Iterator<Item = u32> + '_ {
        self.rollback_tombstones.iter().copied()
    }

    pub fn mark_rolled_back(&mut self, id: u32) -> bool {
        let Some((time_ns, record)) =
            self.records
                .iter()
                .find_map(|((time_ns, record_id), record)| {
                    (*record_id == id).then_some((*time_ns, *record))
                })
        else {
            return false;
        };
        if !self.rollback_tombstones.insert(id) {
            return false;
        }
        self.remove_record_indexes(&record, time_ns, id);
        true
    }

    pub fn recall(&self, kind: MemoryKind, since_ns: u64, limit: usize) -> Vec<MemoryRecord> {
        if limit == 0 {
            return Vec::new();
        }
        let kind_code = kind.code();
        let start = Bound::Included((kind_code, since_ns, 0));
        let end = Bound::Excluded((kind_code + 1, 0, 0));
        self.kind_index
            .range((start, end))
            .rev()
            .filter_map(|((_, time_ns, id), _)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect()
    }

    pub fn recall_by_evidence(&self, evidence_id: u64, limit: usize) -> Vec<MemoryRecord> {
        if limit == 0 || evidence_id == 0 {
            return Vec::new();
        }
        self.evidence_index
            .range((evidence_id, 0)..=(evidence_id, u32::MAX))
            .filter_map(|((_, id), time_ns)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect()
    }

    pub fn recall_relation(
        &self,
        relation_key: u64,
        since_ns: u64,
        limit: usize,
    ) -> Vec<MemoryRecord> {
        if limit == 0 || relation_key == 0 {
            return Vec::new();
        }
        self.relation_index
            .range((relation_key, since_ns, 0)..=(relation_key, u64::MAX, u32::MAX))
            .rev()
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

    fn insert_record_indexes(&mut self, record: &MemoryRecord) {
        self.kind_index
            .insert((record.kind.code(), record.time_ns, record.id), ());
        *self.content_index.entry(record.content).or_insert(0) += 1;
        if record.evidence_id != 0 {
            self.evidence_index
                .insert((record.evidence_id, record.id), record.time_ns);
        }
        if record.parent_event_id != 0 {
            self.parent_index
                .insert((record.parent_event_id, record.id), ());
        }
        if record.relation_key != 0 {
            self.relation_index
                .insert((record.relation_key, record.time_ns, record.id), ());
        }
    }

    fn remove_record_indexes(&mut self, record: &MemoryRecord, time_ns: u64, id: u32) {
        self.kind_index.remove(&(record.kind.code(), time_ns, id));
        self.remove_content_index(record.content);
        if record.evidence_id != 0 {
            self.evidence_index.remove(&(record.evidence_id, id));
        }
        if record.parent_event_id != 0 {
            self.parent_index.remove(&(record.parent_event_id, id));
        }
        if record.relation_key != 0 {
            self.relation_index
                .remove(&(record.relation_key, time_ns, id));
        }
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
            record.strength_bp = record
                .strength_bp
                .saturating_add(increment)
                .min(MAX_STRENGTH_BP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(time_ns: u64, kind: MemoryKind, content: u64) -> MemoryWriteRequest {
        MemoryWriteRequest {
            time_ns,
            kind,
            content,
            strength_bp: 5_000,
            evidence_id: time_ns as u64 + 100,
            parent_event_id: time_ns as u32 + 10,
            relation_key: if kind == MemoryKind::Relational {
                77
            } else {
                0
            },
        }
    }

    #[test]
    fn content_index_tracks_duplicates_eviction_and_restore() {
        let mut memory = MemoryHistory::new(2);
        memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        memory.write(request(1, MemoryKind::Episodic, 10)).unwrap();
        assert!(memory.contains_content(10));
        memory.write(request(2, MemoryKind::Episodic, 20)).unwrap();
        assert!(memory.contains_content(10));
        memory.write(request(3, MemoryKind::Episodic, 30)).unwrap();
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
        memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        memory.write(request(1, MemoryKind::Semantic, 20)).unwrap();
        memory.write(request(2, MemoryKind::Episodic, 30)).unwrap();

        assert_eq!(memory.len(), 2);
        assert_eq!(
            memory.replay(0).map(|r| r.content).collect::<Vec<_>>(),
            vec![20, 30]
        );
        assert_eq!(memory.recall(MemoryKind::Episodic, 0, 10).len(), 1);
    }

    #[test]
    fn recall_index_is_updated_on_eviction_and_restore() {
        let mut memory = MemoryHistory::new(2);
        memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        memory.write(request(1, MemoryKind::Semantic, 20)).unwrap();
        memory.write(request(2, MemoryKind::Episodic, 30)).unwrap();
        assert_eq!(
            memory
                .recall(MemoryKind::Episodic, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![3]
        );

        let mut target = MemoryHistory::new(2);
        target
            .write(request(9, MemoryKind::Procedural, 90))
            .unwrap();
        target
            .restore(memory.replay(0).copied().collect::<Vec<_>>())
            .unwrap();
        assert_eq!(
            target
                .recall(MemoryKind::Semantic, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![2]
        );
        assert_eq!(
            target
                .recall(MemoryKind::Episodic, 0, 10)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![3]
        );
    }

    #[test]
    fn explicit_strength_is_bounded_and_saturated() {
        let mut memory = MemoryHistory::new(4);
        let mut req = request(0, MemoryKind::Episodic, 10);
        req.strength_bp = 7_500;
        assert_eq!(memory.write(req).unwrap().strength_bp, 7_500);
        req.time_ns = 1;
        req.content = 11;
        req.strength_bp = 12_000;
        assert_eq!(memory.write(req).unwrap().strength_bp, 10_000);
    }

    #[test]
    fn consolidation_increases_strength() {
        let mut memory = MemoryHistory::new(2);
        let before = memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        memory.consolidate();
        let after = memory.replay(0).next().unwrap();
        assert!(after.strength_bp > before.strength_bp);
    }

    #[test]
    fn batch_consolidation_is_capped() {
        let mut memory = MemoryHistory::new(1);
        memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        memory.consolidate_by(3);
        assert_eq!(memory.replay(0).next().unwrap().strength_bp, 8_000);
        memory.consolidate_by(100);
        assert_eq!(memory.replay(0).next().unwrap().strength_bp, 10_000);
    }

    #[test]
    fn zero_capacity_does_not_retain_records() {
        let mut memory = MemoryHistory::new(0);
        memory.write(request(0, MemoryKind::Episodic, 10)).unwrap();
        assert_eq!(memory.len(), 0);
    }

    #[test]
    fn recall_filters_kind_and_time_and_returns_newest_first() {
        let mut memory = MemoryHistory::new(8);
        memory
            .write(request(10, MemoryKind::Episodic, 100))
            .unwrap();
        memory
            .write(request(20, MemoryKind::Episodic, 200))
            .unwrap();
        memory
            .write(request(30, MemoryKind::Semantic, 300))
            .unwrap();
        memory
            .write(request(40, MemoryKind::Episodic, 400))
            .unwrap();

        let recalled = memory.recall(MemoryKind::Episodic, 20, 2);
        assert_eq!(
            recalled
                .iter()
                .map(|record| record.content)
                .collect::<Vec<_>>(),
            vec![400, 200]
        );
        assert!(memory.recall(MemoryKind::Episodic, 0, 0).is_empty());
    }

    #[test]
    fn evidence_and_relation_indexes_return_only_matching_records() {
        let mut memory = MemoryHistory::new(8);
        let first = memory
            .write(request(10, MemoryKind::Relational, 100))
            .unwrap();
        let second = memory
            .write(request(20, MemoryKind::Relational, 200))
            .unwrap();
        memory
            .write(request(30, MemoryKind::Episodic, 300))
            .unwrap();

        assert_eq!(
            memory
                .recall_by_evidence(first.evidence_id, 10)
                .iter()
                .map(|record| record.id)
                .collect::<Vec<_>>(),
            vec![first.id]
        );
        assert_eq!(
            memory
                .recall_relation(77, 0, 10)
                .iter()
                .map(|record| record.id)
                .collect::<Vec<_>>(),
            vec![second.id, first.id]
        );
        assert!(memory
            .recall_relation(77, 20, 10)
            .iter()
            .all(|r| r.time_ns >= 20));
        assert!(memory.recall_relation(0, 0, 10).is_empty());
    }

    #[test]
    fn restore_sorts_bounds_and_continues_ids() {
        let mut memory = MemoryHistory::new(2);
        let records = vec![
            MemoryRecord {
                id: 3,
                time_ns: 30,
                kind: MemoryKind::Episodic,
                content: 300,
                strength_bp: 5_000,
                evidence_id: 130,
                parent_event_id: 30,
                relation_key: 0,
            },
            MemoryRecord {
                id: 1,
                time_ns: 10,
                kind: MemoryKind::Episodic,
                content: 100,
                strength_bp: 5_000,
                evidence_id: 110,
                parent_event_id: 10,
                relation_key: 0,
            },
            MemoryRecord {
                id: 2,
                time_ns: 20,
                kind: MemoryKind::Episodic,
                content: 200,
                strength_bp: 5_000,
                evidence_id: 120,
                parent_event_id: 20,
                relation_key: 0,
            },
        ];

        assert_eq!(memory.restore(records).unwrap(), 2);
        assert_eq!(
            memory.replay(0).map(|record| record.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert_eq!(
            memory
                .write(request(40, MemoryKind::Episodic, 400))
                .unwrap()
                .id,
            4
        );
    }

    #[test]
    fn restore_rejects_invalid_records_without_mutating_history() {
        let mut memory = MemoryHistory::new(4);
        memory.write(request(1, MemoryKind::Episodic, 10)).unwrap();
        let before = memory.replay(0).copied().collect::<Vec<_>>();
        let valid = MemoryRecord {
            id: 2,
            time_ns: 2,
            kind: MemoryKind::Episodic,
            content: 20,
            strength_bp: 5_000,
            evidence_id: 102,
            parent_event_id: 12,
            relation_key: 0,
        };
        let cases: Vec<(Vec<MemoryRecord>, MemoryRestoreError)> = vec![
            (
                vec![MemoryRecord { id: 0, ..valid }],
                MemoryRestoreError::InvalidId,
            ),
            (
                vec![valid.clone(), MemoryRecord { id: 2, ..valid }],
                MemoryRestoreError::DuplicateId,
            ),
            (
                vec![MemoryRecord {
                    strength_bp: 10_001,
                    ..valid
                }],
                MemoryRestoreError::InvalidStrength,
            ),
            (
                vec![MemoryRecord {
                    id: 3,
                    evidence_id: 0,
                    ..valid
                }],
                MemoryRestoreError::InvalidEvidence,
            ),
            (
                vec![MemoryRecord {
                    id: 3,
                    parent_event_id: 0,
                    ..valid
                }],
                MemoryRestoreError::InvalidParent,
            ),
            (
                vec![MemoryRecord {
                    id: 3,
                    relation_key: 9,
                    ..valid
                }],
                MemoryRestoreError::InvalidRelation,
            ),
            (
                vec![MemoryRecord {
                    id: 3,
                    kind: MemoryKind::Relational,
                    relation_key: 0,
                    ..valid
                }],
                MemoryRestoreError::InvalidRelation,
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
            assert_eq!(memory.len(), before.len());
            assert_eq!(
                memory.recall(MemoryKind::Episodic, 0, 10),
                before
                    .iter()
                    .filter(|record| record.kind == MemoryKind::Episodic)
                    .copied()
                    .collect::<Vec<_>>()
            );
            assert!(memory.contains_content(10));
            assert!(!memory.contains_content(20));
            assert_eq!(memory.replay(0).copied().collect::<Vec<_>>(), before);
        }
    }

    #[test]
    fn successful_restore_is_deterministic_across_separate_histories() {
        let records = vec![
            MemoryRecord {
                id: 1,
                time_ns: 1,
                kind: MemoryKind::Episodic,
                content: 10,
                strength_bp: 5_000,
                evidence_id: 101,
                parent_event_id: 11,
                relation_key: 0,
            },
            MemoryRecord {
                id: 2,
                time_ns: 2,
                kind: MemoryKind::Relational,
                content: 20,
                strength_bp: 6_000,
                evidence_id: 102,
                parent_event_id: 12,
                relation_key: 77,
            },
        ];
        let mut first = MemoryHistory::new(8);
        let mut second = MemoryHistory::new(8);
        assert_eq!(first.restore(records.clone()), Ok(2));
        assert_eq!(second.restore(records), Ok(2));
        assert_eq!(
            first.replay(0).copied().collect::<Vec<_>>(),
            second.replay(0).copied().collect::<Vec<_>>()
        );
    }

    #[test]
    fn legacy_zero_evidence_episodic_records_can_restore() {
        let legacy = MemoryRecord {
            id: 1,
            time_ns: 1,
            kind: MemoryKind::Episodic,
            content: 10,
            strength_bp: 5_000,
            evidence_id: 0,
            parent_event_id: 0,
            relation_key: 0,
        };
        let mut memory = MemoryHistory::new(4);
        assert_eq!(memory.restore(vec![legacy]).unwrap(), 1);
        assert_eq!(memory.replay(0).next().unwrap(), &legacy);
    }

    #[test]
    fn write_rejects_records_restore_would_reject_without_mutating() {
        let mut memory = MemoryHistory::new(4);
        let valid = request(1, MemoryKind::Episodic, 10);
        let cases: Vec<(MemoryWriteRequest, MemoryWriteError)> = vec![
            (
                MemoryWriteRequest {
                    evidence_id: 0,
                    ..valid
                },
                MemoryWriteError::InvalidEvidence,
            ),
            (
                MemoryWriteRequest {
                    parent_event_id: 0,
                    ..valid
                },
                MemoryWriteError::InvalidParent,
            ),
            (
                // legacy 零证据 Episodic 形状：恢复侧接受，写入侧拒绝。
                MemoryWriteRequest {
                    evidence_id: 0,
                    parent_event_id: 0,
                    ..valid
                },
                MemoryWriteError::InvalidEvidence,
            ),
            (
                MemoryWriteRequest {
                    kind: MemoryKind::Relational,
                    relation_key: 0,
                    ..valid
                },
                MemoryWriteError::InvalidRelation,
            ),
            (
                MemoryWriteRequest {
                    relation_key: 9,
                    ..valid
                },
                MemoryWriteError::InvalidRelation,
            ),
        ];

        for (request, expected) in cases {
            assert_eq!(memory.write(request), Err(expected));
            assert_eq!(memory.len(), 0);
            assert!(memory.replay(0).next().is_none());
            assert!(!memory.contains_content(request.content));
        }
        // 失败的写入不得消耗 ID：第一次成功写入仍然拿到 id=1。
        assert_eq!(memory.write(valid).unwrap().id, 1);
        assert_eq!(memory.len(), 1);
    }

    #[test]
    fn write_rejects_id_overflow_without_mutating() {
        let mut memory = MemoryHistory::new(4);
        let high = MemoryRecord {
            id: u32::MAX - 1,
            time_ns: 1,
            kind: MemoryKind::Episodic,
            content: 10,
            strength_bp: 5_000,
            evidence_id: 101,
            parent_event_id: 11,
            relation_key: 0,
        };
        assert_eq!(memory.restore(vec![high]).unwrap(), 1);
        let before = memory.replay(0).copied().collect::<Vec<_>>();

        // next_id 已到 u32::MAX：再分配会使该记录永远无法被 restore 接受。
        assert_eq!(
            memory.write(request(2, MemoryKind::Episodic, 20)),
            Err(MemoryWriteError::IdOverflow)
        );
        assert_eq!(memory.len(), before.len());
        assert_eq!(memory.replay(0).copied().collect::<Vec<_>>(), before);
        assert!(!memory.contains_content(20));
    }

    #[test]
    fn every_written_record_is_accepted_by_restore() {
        let mut memory = MemoryHistory::new(16);
        let kinds = [
            MemoryKind::Episodic,
            MemoryKind::Semantic,
            MemoryKind::Procedural,
            MemoryKind::Relational,
        ];
        for (index, kind) in kinds.iter().enumerate() {
            let mut req = request(index as u64 + 1, *kind, 100 + index as u64);
            // 越界强度由写入侧饱和，饱和结果必须仍满足恢复侧判据。
            req.strength_bp = 12_000;
            memory.write(req).unwrap();
        }

        let written = memory.replay(0).copied().collect::<Vec<_>>();
        assert_eq!(written.len(), kinds.len());
        let mut restored = MemoryHistory::new(16);
        assert_eq!(restored.restore(written.clone()).unwrap(), written.len());
        assert_eq!(restored.replay(0).copied().collect::<Vec<_>>(), written);
        for record in &written {
            assert!(record.strength_bp <= MAX_STRENGTH_BP);
        }
    }
}
