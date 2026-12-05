//! M44.4 集成测试：决策关系引用作用域化与身份 scope 跳变只读检测。
//!
//! 边界：只校验「无当前他者事件时关系引用中性」「关系引用可归因到具体 relation_key」
//! 「重建边界处身份 scope 跳变可检测、可报告且只读」；不证明关系能力、身份连续性、
//! 人格或任何脑事实，也不做社会镜映持久化。

use fasti_core::{
    FileMemoryStore, IdentityScopeCode, MirrorTargetArea, Runtime, WorldInputRequest,
    WorldObserverRole, IDENTITY_SCOPE_MIRROR_NOT_PERSISTED, IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED,
    IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED, IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m44-scope-{label}-{}-{counter}.txt",
        std::process::id()
    ))
}

fn cleanup(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let mut journal_name = path.as_os_str().to_os_string();
    journal_name.push(".tasks");
    let _ = std::fs::remove_file(PathBuf::from(journal_name));
}

fn relation_key(observer_id: u16) -> u64 {
    (u64::from(observer_id) << 16) | u64::from(WorldObserverRole::Other.code())
}

fn seed_other_behavior(
    runtime: &mut Runtime<FileMemoryStore>,
    observer_id: u16,
    count: u16,
) -> u32 {
    let mut last_event_id = 0;
    for index in 0..count {
        let event = runtime
            .inject_world_envelope(WorldInputRequest::other(
                observer_id,
                0.0,
                u64::from(600 + index),
                77 + u32::from(index),
            ))
            .unwrap();
        runtime.pump();
        last_event_id = event.id;
    }
    last_event_id
}

#[test]
fn relationship_reference_is_neutral_without_a_current_other_event() {
    let path = temp_path("neutral");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        seed_other_behavior(&mut runtime, 23, 2);
        assert_eq!(runtime.other_model_snapshot().identities.len(), 1);

        // 历史里存在他者，但当前 tick 没有他者事件：必须中性，不回落到「全局最近他者」。
        assert!(runtime.scoped_other_relationship(None).is_none());
        // 当前 tick 确有该他者事件：可归因到具体 relation_key。
        let scoped = runtime
            .scoped_other_relationship(Some(relation_key(23)))
            .expect("scoped relationship");
        assert_eq!(scoped.relation_key, relation_key(23));
        // 当前事件来自未建模的他者：仍然中性。
        assert!(runtime
            .scoped_other_relationship(Some(relation_key(99)))
            .is_none());
    }
    cleanup(&path);
}

#[test]
fn relationship_reference_never_leaks_across_others() {
    let path = temp_path("isolation");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        seed_other_behavior(&mut runtime, 23, 3);
        seed_other_behavior(&mut runtime, 24, 1);

        let first = runtime
            .scoped_other_relationship(Some(relation_key(23)))
            .expect("first other");
        let second = runtime
            .scoped_other_relationship(Some(relation_key(24)))
            .expect("second other");
        assert_eq!(first.relation_key, relation_key(23));
        assert_eq!(second.relation_key, relation_key(24));
        // 证据条数不同 → 权重不同：作用域化后各自只拿到自己的引用。
        assert!(first.evidence_count > second.evidence_count);
        assert!(first.relation_weight_bp > second.relation_weight_bp);
    }
    cleanup(&path);
}

#[test]
fn rebuild_boundary_reports_identity_scope_jump_from_social_context() {
    let path = temp_path("jump");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        let evidence_id = seed_other_behavior(&mut runtime, 23, 7);
        assert!(runtime.record_other_counter(23, 608, evidence_id));
        assert!(runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::from(evidence_id),
            evidence_id,
        ));
        assert_eq!(
            runtime.identity_decision_scope(),
            IdentityScopeCode::SocialContext
        );
        let before = runtime.stats();

        // 重建边界（重启恢复路径）：社会镜映不落盘，重建后 scope 必然回落。
        runtime.restore_memory().unwrap();

        assert_eq!(
            runtime.identity_decision_scope(),
            IdentityScopeCode::Unspecified
        );
        let jump = *runtime.identity_scope_jump_report();
        assert!(jump.jumped);
        assert_eq!(jump.from_code, IdentityScopeCode::SocialContext.code());
        assert_eq!(jump.to_code, IdentityScopeCode::Unspecified.code());
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED, 0);
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_NOT_PERSISTED, 0);
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED, 0);
        assert_eq!(jump.reason_mask & IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED, 0);

        let after = runtime.stats();
        assert!(after.identity_scope_boundaries > before.identity_scope_boundaries);
        assert!(after.identity_scope_jumps > before.identity_scope_jumps);
        assert_ne!(
            after.identity_scope_reason_union & IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED,
            0
        );
    }
    cleanup(&path);
}

#[test]
fn fresh_process_boundary_reports_structural_reasons_without_claiming_a_jump() {
    let path = temp_path("restart");
    {
        let mut runtime = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        let evidence_id = seed_other_behavior(&mut runtime, 23, 7);
        assert!(runtime.record_other_counter(23, 608, evidence_id));
        assert!(runtime.record_social_mirror(
            23,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            700,
            250,
            u64::from(evidence_id),
            evidence_id,
        ));
    }
    let before = std::fs::read(&path).expect("state file before reopen");

    {
        // 新进程：重启前的 scope 不可得，本边界只能给出结构性原因码，不得声称观测到跳变。
        let mut reopened = Runtime::with_store(32, 256, 32, FileMemoryStore::new(&path).unwrap());
        reopened.restore_memory().unwrap();

        let jump = *reopened.identity_scope_jump_report();
        assert!(!jump.jumped);
        assert_eq!(jump.from_code, IdentityScopeCode::Unspecified.code());
        assert_eq!(jump.to_code, IdentityScopeCode::Unspecified.code());
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_NOT_PERSISTED, 0);
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED, 0);
        assert_eq!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED, 0);

        let stats = reopened.stats();
        assert!(stats.identity_scope_boundaries >= 1);
        assert_eq!(stats.identity_scope_jumps, 0);
        // 报告是纯只读快照：重复读取一致。
        assert_eq!(*reopened.identity_scope_jump_report(), jump);
    }

    let after = std::fs::read(&path).expect("state file after reopen");
    assert_eq!(before, after, "身份 scope 跳变检测不得改写任何状态文件");

    cleanup(&path);
}
