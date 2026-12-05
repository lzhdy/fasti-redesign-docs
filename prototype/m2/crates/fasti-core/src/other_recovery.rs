//! 跨会话关系恢复差异只读检测（M44.3）。
//!
//! 关系状态**不跨会话**：重启后 `OtherModel::rebuild` 只按持久关系记忆里的支持证据
//! 重算权重与置信度，反证（counter）、威胁值与衰减进度都不落盘（已在代码中核实：
//! `rebuild` 固定 `counter_count = 0`、`threat_bp = 0`、`decay_periods_applied = 0`）。
//! 因此「重启前的值」本身**不可得**，本模块给出的不是数值 diff，而是**差异来源的封闭
//! 归因**：对每个持久 `relation_key` 产出原因码位掩码，说明恢复值与重启前值可能不同
//! 的来源，并附上可核验的恢复值数值。
//!
//! 边界（必须与结论一起被引用）：
//! - **只读**：纯函数，不做任何 I/O、不修改任何输入、不新增写门、不发审计事件、
//!   不改写任何状态文件、不扩记忆 schema。
//! - **不修复**：检出的差异（如证据条数超过运行期上限）只报告，不在本轮修正。
//! - **不证明重启前值**：只证明「差异来源可枚举、可报告」，不证明记忆可靠性、持久化
//!   可靠性，更不证明任何关系能力或脑事实。
//!
//! 三个结构性原因码对每个被恢复的身份恒真（因为 `rebuild` 就是这么实现的）；
//! 另三个是条件性的，只在命中时置位。

use std::collections::BTreeMap;

use crate::memory::{MemoryKind, MemoryRecord};
use crate::other_model::{OtherRelationshipRef, MAX_EVIDENCE_REFS_PER_OTHER};
use crate::world_boundary::WorldObserverRole;

/// 结构性：恢复值只由持久支持证据重算，反证从未持久化（`rebuild` 固定 `counter_count = 0`）。
pub const OTHER_RECOVERY_SUPPORT_ONLY: u32 = 1 << 0;
/// 结构性：衰减不跨会话，重建给满权重且 `decay_periods_applied = 0`。
pub const OTHER_RECOVERY_DECAY_NOT_PERSISTED: u32 = 1 << 1;
/// 结构性：威胁值不持久化，重建固定 `threat_bp = 0`。
pub const OTHER_RECOVERY_THREAT_NOT_PERSISTED: u32 = 1 << 2;
/// 条件性：该 `relation_key` 因 `MAX_OTHER_IDENTITIES` 容量上限未被恢复。
pub const OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP: u32 = 1 << 3;
/// 条件性：恢复的证据引用条数超过运行期上限 `MAX_EVIDENCE_REFS_PER_OTHER`
/// （`record_behavior` 会裁剪，`rebuild` 不裁剪）。
pub const OTHER_RECOVERY_EVIDENCE_ABOVE_CAP: u32 = 1 << 4;
/// 条件性：重建后本会话又记录了反证，该反证只在内存、不可跨会话恢复。
pub const OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY: u32 = 1 << 5;

/// 原因码槽位数；`OtherRecoveryReport::reason_counts` 按此长度逐码计数。
pub const OTHER_RECOVERY_REASON_SLOTS: usize = 6;

/// 全部原因码（按槽位顺序），供计数与遍历使用。
pub const OTHER_RECOVERY_REASONS: [u32; OTHER_RECOVERY_REASON_SLOTS] = [
    OTHER_RECOVERY_SUPPORT_ONLY,
    OTHER_RECOVERY_DECAY_NOT_PERSISTED,
    OTHER_RECOVERY_THREAT_NOT_PERSISTED,
    OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP,
    OTHER_RECOVERY_EVIDENCE_ABOVE_CAP,
    OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY,
];

/// 单个 `relation_key` 的恢复差异归因；全部为纯数值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherRecoveryEntry {
    pub relation_key: u64,
    /// 持久关系记忆中该 key 的有效记录条数。
    pub persisted_records: u32,
    /// 重建后该身份是否存在。
    pub restored: bool,
    /// 恢复值；未恢复时全为 0。
    pub restored_evidence_count: u32,
    pub restored_counter_count: u32,
    pub restored_weight_bp: u16,
    pub restored_confidence_bp: u16,
    /// 封闭原因码位掩码（`OTHER_RECOVERY_*` 的按位或）。
    pub reason_mask: u32,
}

/// 跨会话关系恢复差异只读报告；不含自然语言原文。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OtherRecoveryReport {
    /// 持久关系记忆中出现的有效 `relation_key` 数。
    pub persisted_relation_keys: u64,
    /// 有效关系记忆记录总数。
    pub persisted_records: u64,
    /// 按 `rebuild` 同一判据被判无效的关系记忆条数。
    pub invalid_records: u64,
    /// 重建后存在的身份数。
    pub restored_identities: u64,
    /// 因容量上限未被恢复的身份数。
    pub evicted_identities: u64,
    /// 恢复引用里没有对应持久记录的身份数（本会话新增，非恢复）；接线点应恒为 0。
    pub restored_without_persisted_records: u64,
    /// 逐 key 明细，按 `relation_key` 升序。
    pub entries: Vec<OtherRecoveryEntry>,
    /// 每个原因码命中的 entry 数，按 `OTHER_RECOVERY_REASONS` 顺序。
    pub reason_counts: [u64; OTHER_RECOVERY_REASON_SLOTS],
    /// 全部 entry 的原因码并集。
    pub reason_union: u32,
}

/// 纯函数：比对持久关系记忆与重建后的关系引用，产出封闭原因码报告。不做任何 I/O。
pub fn evaluate_other_recovery(
    memories: &[MemoryRecord],
    restored: &[OtherRelationshipRef],
) -> OtherRecoveryReport {
    let mut report = OtherRecoveryReport::default();

    let mut persisted: BTreeMap<u64, u32> = BTreeMap::new();
    for record in memories {
        if record.kind != MemoryKind::Relational {
            continue;
        }
        let observer_id = (record.relation_key >> 16) as u16;
        let role_code = record.relation_key as u16;
        // 与 `OtherModel::rebuild` 完全相同的有效性判据；口径漂移由单测守卫。
        if record.relation_key == 0
            || record.evidence_id == 0
            || record.parent_event_id == 0
            || observer_id == 0
            || role_code != WorldObserverRole::Other.code()
        {
            report.invalid_records += 1;
            continue;
        }
        report.persisted_records += 1;
        let counter = persisted.entry(record.relation_key).or_insert(0);
        *counter = counter.saturating_add(1);
    }

    let mut restored_by_key: BTreeMap<u64, &OtherRelationshipRef> = BTreeMap::new();
    for reference in restored {
        restored_by_key
            .entry(reference.relation_key)
            .or_insert(reference);
    }

    for (relation_key, persisted_records) in &persisted {
        let mut entry = OtherRecoveryEntry {
            relation_key: *relation_key,
            persisted_records: *persisted_records,
            ..OtherRecoveryEntry::default()
        };
        match restored_by_key.get(relation_key) {
            Some(reference) => {
                entry.restored = true;
                entry.restored_evidence_count = reference.evidence_count;
                entry.restored_counter_count = reference.counter_count;
                entry.restored_weight_bp = reference.relation_weight_bp;
                entry.restored_confidence_bp = reference.confidence_bp;
                entry.reason_mask = OTHER_RECOVERY_SUPPORT_ONLY
                    | OTHER_RECOVERY_DECAY_NOT_PERSISTED
                    | OTHER_RECOVERY_THREAT_NOT_PERSISTED;
                if reference.evidence_count > MAX_EVIDENCE_REFS_PER_OTHER as u32 {
                    entry.reason_mask |= OTHER_RECOVERY_EVIDENCE_ABOVE_CAP;
                }
                if reference.counter_count > 0 {
                    entry.reason_mask |= OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY;
                }
                report.restored_identities += 1;
            }
            None => {
                entry.reason_mask = OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP;
                report.evicted_identities += 1;
            }
        }
        for (slot, reason) in OTHER_RECOVERY_REASONS.iter().enumerate() {
            if entry.reason_mask & reason != 0 {
                report.reason_counts[slot] += 1;
            }
        }
        report.reason_union |= entry.reason_mask;
        report.entries.push(entry);
    }

    report.persisted_relation_keys = persisted.len() as u64;
    report.restored_without_persisted_records = restored_by_key
        .keys()
        .filter(|key| !persisted.contains_key(key))
        .count() as u64;
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::other_model::other_relation_key;

    fn relational(relation_key: u64, evidence_id: u64, time_ns: u64) -> MemoryRecord {
        MemoryRecord {
            id: evidence_id as u32,
            time_ns,
            kind: MemoryKind::Relational,
            content: 77,
            strength_bp: 5_000,
            evidence_id,
            parent_event_id: 4,
            relation_key,
        }
    }

    fn reference(
        relation_key: u64,
        evidence_count: u32,
        counter_count: u32,
    ) -> OtherRelationshipRef {
        OtherRelationshipRef {
            relation_key,
            relation_weight_bp: 500,
            confidence_bp: 1_500,
            evidence_count,
            counter_count,
            last_evidence_id: 40,
            last_parent_event_id: 4,
        }
    }

    #[test]
    fn empty_input_yields_empty_report() {
        let report = evaluate_other_recovery(&[], &[]);
        assert_eq!(report, OtherRecoveryReport::default());
        assert!(report.entries.is_empty());
        assert_eq!(report.reason_union, 0);
    }

    #[test]
    fn restored_identity_carries_three_structural_reasons() {
        let key = other_relation_key(7, WorldObserverRole::Other.code());
        let memories = [relational(key, 40, 10)];
        let restored = [reference(key, 1, 0)];

        let report = evaluate_other_recovery(&memories, &restored);
        assert_eq!(report.persisted_relation_keys, 1);
        assert_eq!(report.persisted_records, 1);
        assert_eq!(report.restored_identities, 1);
        assert_eq!(report.evicted_identities, 0);
        assert_eq!(report.invalid_records, 0);
        assert_eq!(report.restored_without_persisted_records, 0);

        let entry = &report.entries[0];
        assert_eq!(entry.relation_key, key);
        assert_eq!(entry.persisted_records, 1);
        assert!(entry.restored);
        assert_eq!(entry.restored_evidence_count, 1);
        assert_eq!(entry.restored_weight_bp, 500);
        assert_eq!(entry.restored_confidence_bp, 1_500);
        assert_eq!(
            entry.reason_mask,
            OTHER_RECOVERY_SUPPORT_ONLY
                | OTHER_RECOVERY_DECAY_NOT_PERSISTED
                | OTHER_RECOVERY_THREAT_NOT_PERSISTED
        );
        assert_eq!(report.reason_counts[0], 1);
        assert_eq!(report.reason_counts[1], 1);
        assert_eq!(report.reason_counts[2], 1);
        assert_eq!(report.reason_counts[3], 0);
        assert_eq!(report.reason_counts[4], 0);
        assert_eq!(report.reason_counts[5], 0);
    }

    #[test]
    fn identity_missing_after_rebuild_is_reported_as_evicted() {
        let role = WorldObserverRole::Other.code();
        let evicted_key = other_relation_key(9, role);
        let kept_key = other_relation_key(7, role);
        let memories = [
            relational(evicted_key, 40, 10),
            relational(kept_key, 41, 11),
        ];
        let restored = [reference(kept_key, 1, 0)];

        let report = evaluate_other_recovery(&memories, &restored);
        assert_eq!(report.persisted_relation_keys, 2);
        assert_eq!(report.restored_identities, 1);
        assert_eq!(report.evicted_identities, 1);
        assert_eq!(report.entries.len(), 2);
        // entries 按 relation_key 升序：kept_key(7) 在前。
        assert_eq!(report.entries[0].relation_key, kept_key);
        assert!(report.entries[0].restored);
        assert_eq!(report.entries[1].relation_key, evicted_key);
        assert!(!report.entries[1].restored);
        assert_eq!(
            report.entries[1].reason_mask,
            OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP
        );
        assert_eq!(report.entries[1].restored_weight_bp, 0);
        assert_eq!(report.reason_counts[3], 1);
        assert_eq!(
            report.reason_union & OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP,
            OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP
        );
    }

    #[test]
    fn evidence_above_runtime_cap_is_flagged() {
        let key = other_relation_key(7, WorldObserverRole::Other.code());
        let memories = [relational(key, 40, 10)];
        let over_cap = MAX_EVIDENCE_REFS_PER_OTHER as u32 + 1;
        let restored = [reference(key, over_cap, 0)];

        let report = evaluate_other_recovery(&memories, &restored);
        let entry = &report.entries[0];
        assert_eq!(
            entry.reason_mask & OTHER_RECOVERY_EVIDENCE_ABOVE_CAP,
            OTHER_RECOVERY_EVIDENCE_ABOVE_CAP
        );
        assert_eq!(report.reason_counts[4], 1);

        let at_cap = [reference(key, MAX_EVIDENCE_REFS_PER_OTHER as u32, 0)];
        let report = evaluate_other_recovery(&memories, &at_cap);
        assert_eq!(
            report.entries[0].reason_mask & OTHER_RECOVERY_EVIDENCE_ABOVE_CAP,
            0
        );
    }

    #[test]
    fn in_memory_counter_is_flagged_as_session_local() {
        let key = other_relation_key(7, WorldObserverRole::Other.code());
        let memories = [relational(key, 40, 10)];
        let restored = [reference(key, 1, 2)];

        let report = evaluate_other_recovery(&memories, &restored);
        let entry = &report.entries[0];
        assert_eq!(entry.restored_counter_count, 2);
        assert_eq!(
            entry.reason_mask & OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY,
            OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY
        );
        assert_eq!(report.reason_counts[5], 1);
    }

    #[test]
    fn invalid_relational_records_are_counted_without_creating_entries() {
        let role = WorldObserverRole::Other.code();
        let valid_key = other_relation_key(7, role);
        // role_code = 1 是 Environment，不是 Other。
        let wrong_role = relational(other_relation_key(8, 1), 41, 11);
        let mut zero_evidence = relational(valid_key, 0, 12);
        zero_evidence.evidence_id = 0;
        let mut zero_parent = relational(valid_key, 42, 13);
        zero_parent.parent_event_id = 0;
        let zero_key = relational(0, 43, 14);
        let mut non_relational = relational(valid_key, 44, 15);
        non_relational.kind = MemoryKind::Episodic;

        let memories = [
            relational(valid_key, 40, 10),
            wrong_role,
            zero_evidence,
            zero_parent,
            zero_key,
            non_relational,
        ];
        let report = evaluate_other_recovery(&memories, &[reference(valid_key, 1, 0)]);

        assert_eq!(report.invalid_records, 4);
        assert_eq!(report.persisted_records, 1);
        assert_eq!(report.persisted_relation_keys, 1);
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn restored_identity_without_persisted_record_is_accounted() {
        let role = WorldObserverRole::Other.code();
        let persisted_key = other_relation_key(7, role);
        let session_only_key = other_relation_key(8, role);
        let memories = [relational(persisted_key, 40, 10)];
        let restored = [
            reference(persisted_key, 1, 0),
            reference(session_only_key, 1, 0),
        ];

        let report = evaluate_other_recovery(&memories, &restored);
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.restored_without_persisted_records, 1);
    }

    #[test]
    fn evaluation_is_pure_and_repeatable() {
        let key = other_relation_key(7, WorldObserverRole::Other.code());
        let memories = [relational(key, 40, 10), relational(key, 41, 11)];
        let restored = [reference(key, 2, 0)];
        let memories_before = memories;
        let restored_before = restored;

        let first = evaluate_other_recovery(&memories, &restored);
        let second = evaluate_other_recovery(&memories, &restored);
        assert_eq!(first, second);
        assert_eq!(memories, memories_before);
        assert_eq!(restored, restored_before);
        assert_eq!(first.entries[0].persisted_records, 2);
    }

    /// 口径守卫：本模块的无效记录判据必须与 `OtherModel::rebuild` 逐条一致，
    /// 否则报告的 `invalid_records` 会与重建实际丢弃的条数漂移。
    #[test]
    fn invalid_count_matches_rebuild_contract() {
        use crate::other_model::OtherModel;

        let role = WorldObserverRole::Other.code();
        let valid_key = other_relation_key(7, role);
        let mut zero_evidence = relational(valid_key, 0, 12);
        zero_evidence.evidence_id = 0;
        let mut zero_parent = relational(valid_key, 42, 13);
        zero_parent.parent_event_id = 0;
        let memories = [
            relational(valid_key, 40, 10),
            relational(other_relation_key(8, 1), 41, 11),
            zero_evidence,
            zero_parent,
            relational(0, 43, 14),
        ];

        let mut model = OtherModel::new();
        let invalid = model.rebuild(&memories);
        let report = evaluate_other_recovery(&memories, &model.relationship_refs());

        assert_eq!(invalid as u64, report.invalid_records);
        assert_eq!(report.invalid_records, 4);
        assert_eq!(report.restored_identities, 1);
        assert_eq!(report.evicted_identities, 0);
        assert_eq!(report.restored_without_persisted_records, 0);
        assert_eq!(report.entries[0].restored_evidence_count, 1);
    }
}
