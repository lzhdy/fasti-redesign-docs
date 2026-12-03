//! M36.2 接线冒烟测试：Other 信封形成只读他者引用；Observer/Environment 不建账。
//!
//! 边界：这里只校验身份键、行为证据引用、假设槽位和审计因果；不生成信任、亲近、
//! 人格、情绪或必然意图结论。持久恢复、反例、衰减、重放与静态隔离留 M36.3。

use fasti_core::{
    Runtime, WorldInputRequest, WorldObserverRole, KIND_OTHER_MODEL_QUERIED,
    KIND_OTHER_MODEL_UPDATED,
};

#[test]
fn other_envelope_records_identity_behavior_reference_and_audit() {
    let mut runtime = Runtime::new(32, 256, 32);

    let event = runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();

    let snapshot = runtime.other_model_snapshot();
    assert_eq!(snapshot.identities.len(), 1);
    let identity = &snapshot.identities[0];
    assert_eq!(identity.observer_id, 23);
    assert_eq!(identity.role_code, WorldObserverRole::Other.code());
    assert_eq!(identity.evidence_count, 1);
    assert_eq!(snapshot.hypotheses.len(), 1);
    assert_eq!(snapshot.hypotheses[0].support_count, 1);
    assert_eq!(snapshot.recent_evidence.len(), 1);
    assert_eq!(snapshot.recent_evidence[0].content_token, 602);
    assert_eq!(snapshot.recent_evidence[0].layer_code, 0);

    let update = runtime
        .audit()
        .iter()
        .find(|audit_event| audit_event.kind == KIND_OTHER_MODEL_UPDATED)
        .expect("other model update audit event");
    assert_eq!(update.parents[0], event.id);
    assert_ne!(update.payload.word(0), 0);

    let queried = runtime.query_other_model(identity.relation_key);
    assert_eq!(queried.identities.len(), 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|audit_event| audit_event.kind == KIND_OTHER_MODEL_QUERIED));
    assert_eq!(runtime.stats().other_model_faults, 0);
}

#[test]
fn observer_and_envelope_do_not_create_other_identity() {
    let mut runtime = Runtime::new(32, 256, 32);

    runtime
        .inject_world_envelope(WorldInputRequest::other(23, 0.0, 602, 77))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::observer(44, 0.0, 603, 78))
        .unwrap();
    runtime.pump();
    runtime
        .inject_world_envelope(WorldInputRequest::environment(0.0, 604))
        .unwrap();
    runtime.pump();

    let snapshot = runtime.other_model_snapshot();
    assert_eq!(snapshot.identities.len(), 1);
    assert_eq!(snapshot.identities[0].observer_id, 23);
}
