//! M44.3 集成测试：跨会话关系恢复差异只读检测与封闭原因码。
//!
//! 边界：只校验「恢复值可枚举、差异来源可归因、检测只读」；不证明重启前的值，
//! 不证明记忆可靠性，不生成信任、亲近、人格或关系能力结论。

use fasti_core::{
    FileMemoryStore, Runtime, WorldInputRequest, WorldObserverRole,
    OTHER_RECOVERY_DECAY_NOT_PERSISTED, OTHER_RECOVERY_EVIDENCE_ABOVE_CAP,
    OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP, OTHER_RECOVERY_SUPPORT_ONLY,
    OTHER_RECOVERY_THREAT_NOT_PERSISTED,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m44-recovery-{label}-{}-{counter}.txt",
        std::process::id()
    ))
}

fn cleanup(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let mut journal_name = path.as_os_str().to_os_string();
    journal_name.push(".tasks");
    let _ = std::fs::remove_file(PathBuf::from(journal_name));
}

#[test]
fn restart_reports_structural_recovery_reasons_for_restored_identity() {
    let path = temp_path("structural");
    let relation_key = {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        runtime
            .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
            .unwrap();
        runtime.pump();
        let snapshot = runtime.other_model_snapshot();
        assert_eq!(snapshot.identities.len(), 1);
        snapshot.identities[0].relation_key
    };

    {
        let mut reopened = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        reopened.restore_memory().unwrap();

        let report = reopened.other_recovery_report();
        assert_eq!(report.persisted_relation_keys, 1);
        assert_eq!(report.persisted_records, 1);
        assert_eq!(report.restored_identities, 1);
        assert_eq!(report.evicted_identities, 0);
        assert_eq!(report.invalid_records, 0);
        assert_eq!(report.restored_without_persisted_records, 0);
        assert_eq!(report.entries.len(), 1);

        let entry = &report.entries[0];
        assert_eq!(entry.relation_key, relation_key);
        assert!(entry.restored);
        assert_eq!(entry.persisted_records, 1);
        assert_eq!(entry.restored_evidence_count, 1);
        assert_eq!(entry.restored_counter_count, 0);
        // 反证、威胁值与衰减都不持久化：三个结构性原因码必须全部置位。
        assert_eq!(
            entry.reason_mask,
            OTHER_RECOVERY_SUPPORT_ONLY
                | OTHER_RECOVERY_DECAY_NOT_PERSISTED
                | OTHER_RECOVERY_THREAT_NOT_PERSISTED
        );
        assert_eq!(report.reason_union, entry.reason_mask);
        assert_eq!(report.reason_counts[0], 1);
        assert_eq!(report.reason_counts[1], 1);
        assert_eq!(report.reason_counts[2], 1);
        assert_eq!(report.reason_counts[3], 0);
        assert_eq!(report.reason_counts[4], 0);
        assert_eq!(report.reason_counts[5], 0);

        let stats = reopened.stats();
        assert!(stats.other_recovery_rebuilds >= 1);
        assert_eq!(stats.other_recovery_restored, 1);
        assert_eq!(stats.other_recovery_evicted, 0);
        assert_eq!(stats.other_recovery_invalid_records, 0);
        assert_eq!(stats.other_recovery_reason_union, entry.reason_mask);
    }

    cleanup(&path);
}

#[test]
fn identity_rejected_in_session_is_reported_as_evicted_after_restart() {
    let path = temp_path("evicted");
    let expected_evicted_key = (17u64 << 16) | u64::from(WorldObserverRole::Other.code());
    {
        let mut runtime = Runtime::with_store(64, 512, 256, FileMemoryStore::new(&path).unwrap());
        // 17 个不同他者 > MAX_OTHER_IDENTITIES(16)：会话内第 17 个被拒绝并记一次故障，
        // 但关系记忆写入不受该接受门控（`runtime.rs` 按 `observer_role == Other` 落盘），
        // 因此持久集合会有 17 个 key。
        for observer_id in 1..=17u16 {
            runtime
                .inject_world_envelope(WorldInputRequest::other(observer_id, 0.0, 600, 70))
                .unwrap();
            runtime.pump();
        }
        assert_eq!(runtime.other_model_snapshot().identities.len(), 16);
        assert_eq!(runtime.stats().other_model_faults, 1);
    }

    {
        let mut reopened = Runtime::with_store(64, 512, 256, FileMemoryStore::new(&path).unwrap());
        reopened.restore_memory().unwrap();

        let report = reopened.other_recovery_report();
        assert_eq!(report.persisted_relation_keys, 17);
        assert_eq!(report.restored_identities, 16);
        assert_eq!(report.evicted_identities, 1);
        assert_eq!(report.reason_counts[3], 1);
        assert_eq!(
            report.reason_union & OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP,
            OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP
        );
        assert_eq!(report.reason_union & OTHER_RECOVERY_EVIDENCE_ABOVE_CAP, 0);

        // entries 按 relation_key 升序；被淘汰的是 key 最大者（rebuild 保留最小 16 个）。
        assert_eq!(report.entries.len(), 17);
        let evicted = report.entries.last().expect("last entry");
        assert_eq!(evicted.relation_key, expected_evicted_key);
        assert!(!evicted.restored);
        assert_eq!(evicted.reason_mask, OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP);
        assert_eq!(evicted.restored_weight_bp, 0);
        assert!(report.entries[..16].iter().all(|entry| entry.restored));

        assert_eq!(reopened.stats().other_recovery_evicted, 1);
        assert_eq!(reopened.stats().other_recovery_restored, 16);
    }

    cleanup(&path);
}

#[test]
fn recovery_report_is_read_only_and_does_not_touch_state_files() {
    let path = temp_path("readonly");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        runtime
            .inject_world_envelope(WorldInputRequest::other(31, 0.0, 601, 71))
            .unwrap();
        runtime.pump();
    }
    let before = std::fs::read(&path).expect("state file before reopen");

    {
        let mut reopened = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        reopened.restore_memory().unwrap();
        let first = reopened.other_recovery_report().clone();
        let second = reopened.other_recovery_report().clone();
        // 报告是纯只读快照：重复读取一致，且不改变关系模型状态。
        assert_eq!(first, second);
        assert_eq!(reopened.other_model_snapshot().identities.len(), 1);
        assert_eq!(reopened.stats().other_model_faults, 0);
    }

    let after = std::fs::read(&path).expect("state file after reopen");
    assert_eq!(before, after, "恢复差异检测不得改写任何状态文件");

    cleanup(&path);
}
