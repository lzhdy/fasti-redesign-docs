//! M44.5 独立关系对照可重放工件（工单 §3.6 / §4.4）。
//!
//! 本二进制**不进** `scripts/ci-smoke.sh`、**不进** `ci.yml`：它只承载关系条件对照，
//! 以保持 ci-smoke trace hash `10618009838705198424` 不漂移；自身产出独立的
//! `contrast_trace_hash`，由 `scripts/m44-relationship-contrast.sh` 记录与复验。
//!
//! 场景：同一脚本、仅关系条件不同（他者身份 / 支持证据条数 / 反证条数）→ 比较候选估值与
//! 最终行动；随后真实重启（同一状态文件新进程内重建）→ 比较恢复值并给出封闭原因码。
//!
//! 边界：不证明关系能力、信任、依恋、亲密关系、人格、门槛 7/8 或任何脑事实；不扩记忆
//! schema；不改任何门禁判定。`passed` 只表示本工单列出的可核验断言全部成立。

use fasti_core::{
    ActionKind, DecisionContext, DecisionEngine, DecisionPolicy, FileMemoryStore, GoalContext,
    GoalKind, IdentityScopeCode, IdentityValueHint, LearningHint, OtherRelationshipRef, PlanState,
    Runtime, WorldInputRequest, WorldObserverRole, GROWTH_VIEW_OTHER_REF,
    OTHER_RECOVERY_DECAY_NOT_PERSISTED, OTHER_RECOVERY_SUPPORT_ONLY,
    OTHER_RECOVERY_THREAT_NOT_PERSISTED,
};
use std::path::PathBuf;

/// 关系条件：同一脚本、仅关系条件不同。
struct Condition {
    observer_id: u16,
    support: u16,
    counters: u16,
}

const CONDITIONS: [Condition; 4] = [
    Condition {
        observer_id: 23,
        support: 3,
        counters: 0,
    },
    Condition {
        observer_id: 24,
        support: 3,
        counters: 2,
    },
    Condition {
        observer_id: 25,
        support: 2,
        counters: 2,
    },
    Condition {
        observer_id: 26,
        support: 1,
        counters: 0,
    },
];

/// 工具链无关的确定性链式哈希（FNV-1a 64）。与 ci-smoke 的 `DefaultHasher` 口径不同，
/// 因此本哈希必须单独记录、单独复验。
struct TraceHasher(u64);

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

impl TraceHasher {
    fn new() -> Self {
        Self(FNV_OFFSET_BASIS)
    }

    fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u16(&mut self, value: u16) {
        self.write_u64(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn relation_key(observer_id: u16) -> u64 {
    (u64::from(observer_id) << 16) | u64::from(WorldObserverRole::Other.code())
}

fn expected_weight_bp(evidence_count: u32, counter_count: u32) -> u16 {
    let support = evidence_count.saturating_sub(counter_count);
    let support_bp = support.saturating_mul(500);
    let counter_bp = counter_count.saturating_mul(500);
    support_bp.saturating_sub(counter_bp).min(10_000) as u16
}

fn seed(runtime: &mut Runtime<FileMemoryStore>, condition: &Condition) -> u32 {
    let mut last_event_id = 0;
    for index in 0..condition.support {
        let event = runtime
            .inject_world_envelope(WorldInputRequest::other(
                condition.observer_id,
                0.0,
                u64::from(600 + index),
                77 + u32::from(index),
            ))
            .expect("world envelope");
        runtime.pump();
        last_event_id = event.id;
    }
    for index in 0..condition.counters {
        let accepted = runtime.record_other_counter(
            condition.observer_id,
            u64::from(900 + index),
            last_event_id,
        );
        assert!(accepted, "counter must be accepted");
    }
    last_event_id
}

fn baseline_context(other_relationship: Option<OtherRelationshipRef>) -> DecisionContext {
    DecisionContext {
        now_ns: 10_000_000,
        state: PlanState {
            goal_progress_bp: 0,
            threat_bp: 0,
            uncertainty_bp: 8_500,
            energy_bp: 6_000,
            maintenance_bp: 0,
            fatigue_bp: 0,
            sleep_pressure_bp: 0,
            integrity_bp: 10_000,
            hpa_bp: 0,
            social_bp: 0,
            evidence: 0,
        },
        active_goal: Some(GoalContext {
            id: 7,
            kind: GoalKind::Exploration,
            priority_bp: 5_000,
            progress_bp: 0,
            review_at_ns: 0,
        }),
        committed_goal_id: None,
        next_review_ns: 0,
        memory_evidence: 0,
        abandon_recommended: false,
        learning: LearningHint::default(),
        other_relationship,
        self_mirror: None,
        identity: IdentityValueHint::default(),
    }
}

fn is_cautious(kind: ActionKind) -> bool {
    matches!(kind, ActionKind::Observe | ActionKind::RequestConfirmation)
}

/// 单条件观测；全部为纯数值，可逐位重放。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Observation {
    relation_key: u64,
    evidence_count: u32,
    counter_count: u32,
    relation_weight_bp: u16,
    confidence_bp: u16,
    cautious_relationship_bp: u16,
    non_cautious_relationship_bp: u16,
    cautious_total_benefit: u16,
    cautious_candidates: u32,
    disposition_code: u16,
    first_kind_code: u16,
    outcome_confidence_bp: u16,
    plan_relationship_bp: u16,
}

fn observe(
    runtime: &Runtime<FileMemoryStore>,
    engine: &DecisionEngine,
    key: Option<u64>,
) -> Observation {
    let scoped = key.and_then(|key| runtime.scoped_other_relationship(Some(key)));
    let context = baseline_context(scoped);
    let options = engine.generate(context, 1);

    let mut cautious_relationship_bp = 0;
    let mut cautious_total_benefit = 0;
    let mut non_cautious_relationship_bp = 0;
    let mut cautious_candidates = 0u32;
    for option in &options {
        if is_cautious(option.kind) {
            cautious_candidates += 1;
            if cautious_candidates == 1 {
                cautious_relationship_bp = option.ledgers.relationship_bp;
                cautious_total_benefit = option.ledgers.total_benefit();
            } else {
                assert_eq!(
                    cautious_relationship_bp, option.ledgers.relationship_bp,
                    "谨慎类候选的关系账本必须一致"
                );
            }
        } else {
            non_cautious_relationship_bp =
                non_cautious_relationship_bp.max(option.ledgers.relationship_bp);
        }
    }

    let outcome = engine.decide(context);
    Observation {
        relation_key: scoped.map_or(0, |reference| reference.relation_key),
        evidence_count: scoped.map_or(0, |reference| reference.evidence_count),
        counter_count: scoped.map_or(0, |reference| reference.counter_count),
        relation_weight_bp: scoped.map_or(0, |reference| reference.relation_weight_bp),
        confidence_bp: scoped.map_or(0, |reference| reference.confidence_bp),
        cautious_relationship_bp,
        non_cautious_relationship_bp,
        cautious_total_benefit,
        cautious_candidates,
        disposition_code: outcome.disposition.code(),
        first_kind_code: outcome
            .plan
            .first_kind()
            .map_or(u16::MAX, |kind| kind.code()),
        outcome_confidence_bp: outcome.confidence_bp,
        plan_relationship_bp: outcome.plan.ledgers.relationship_bp,
    }
}

fn hash_observation(hasher: &mut TraceHasher, observation: &Observation) {
    hasher.write_u64(observation.relation_key);
    hasher.write_u32(observation.evidence_count);
    hasher.write_u32(observation.counter_count);
    hasher.write_u16(observation.relation_weight_bp);
    hasher.write_u16(observation.confidence_bp);
    hasher.write_u16(observation.cautious_relationship_bp);
    hasher.write_u16(observation.non_cautious_relationship_bp);
    hasher.write_u16(observation.cautious_total_benefit);
    hasher.write_u32(observation.cautious_candidates);
    hasher.write_u16(observation.disposition_code);
    hasher.write_u16(observation.first_kind_code);
    hasher.write_u16(observation.outcome_confidence_bp);
    hasher.write_u16(observation.plan_relationship_bp);
}

fn hash_audit(hasher: &mut TraceHasher, runtime: &Runtime<FileMemoryStore>) -> u64 {
    let mut count = 0u64;
    for event in runtime.audit().iter() {
        count += 1;
        hasher.write_u32(event.id);
        hasher.write_u64(event.time_ns);
        hasher.write_u16(event.source);
        hasher.write_u16(event.target);
        hasher.write_u16(event.kind);
        for word in event.payload.0 {
            hasher.write_u64(word);
        }
        for parent in event.parents {
            hasher.write_u32(parent);
        }
        hasher.write_u32(u32::from(event.parent_len));
    }
    count
}

fn observation_json(observation: &Observation) -> String {
    format!(
        "{{\"relation_key\":{},\"evidence_count\":{},\"counter_count\":{},\
\"relation_weight_bp\":{},\"confidence_bp\":{},\"cautious_relationship_bp\":{},\
\"non_cautious_relationship_bp\":{},\"cautious_total_benefit\":{},\"cautious_candidates\":{},\
\"disposition_code\":{},\"first_kind_code\":{},\"outcome_confidence_bp\":{},\
\"plan_relationship_bp\":{}}}",
        observation.relation_key,
        observation.evidence_count,
        observation.counter_count,
        observation.relation_weight_bp,
        observation.confidence_bp,
        observation.cautious_relationship_bp,
        observation.non_cautious_relationship_bp,
        observation.cautious_total_benefit,
        observation.cautious_candidates,
        observation.disposition_code,
        observation.first_kind_code,
        observation.outcome_confidence_bp,
        observation.plan_relationship_bp,
    )
}

fn main() {
    // M39.5 冻结边界：本 bin 属于生产代码，**不得**调用任何写文件 API、**不得**出现任何
    // 状态文件名字面量。状态文件路径由调用方（`scripts/m44-relationship-contrast.sh`）以
    // `--state-file` 传入；本 bin 只通过 `FileMemoryStore` 存储端口读写。
    let mut state_file: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--state-file" => {
                state_file = args.next().map(PathBuf::from);
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    let Some(state_file) = state_file else {
        eprintln!("missing required argument: --state-file <path>");
        std::process::exit(2);
    };

    let engine = DecisionEngine::new(DecisionPolicy::default());
    let mut hasher = TraceHasher::new();
    let mut audit_events = 0u64;

    // ---- 会话 1：注入关系条件并取观测 ----
    let mut session1 = Vec::new();
    let no_leak_self_model;
    let no_leak_identity;
    let no_leak_growth_registry;
    let no_leak_goals;
    let no_leak_identity_hints;
    let no_leak_growth_view_labels;
    {
        let mut runtime = Runtime::with_store(
            64,
            512,
            64,
            FileMemoryStore::new(&state_file).expect("memory store"),
        );
        let mut last_event_id = 0;
        for condition in CONDITIONS.iter() {
            last_event_id = seed(&mut runtime, condition);
        }

        // 条件观测（纯只读：只在本地构造的上下文上跑 generate / decide，不改 runtime）。
        // 必须在无泄漏用的追加反证之前取，否则条件 A 的权重会被那次反证改动。
        for condition in CONDITIONS.iter() {
            session1.push(observe(
                &runtime,
                &engine,
                Some(relation_key(condition.observer_id)),
            ));
        }

        // 无泄漏基线（关系侧写入前）。
        let self_before = runtime.self_model_snapshot();
        let identity_before = runtime.identity_registry().clone();
        let growth_before = runtime.growth_registry().clone();
        let goals_before = runtime.goal_snapshot();
        let view_before = runtime.growth_view();
        let hints_before: Vec<_> = [
            IdentityScopeCode::Unspecified,
            IdentityScopeCode::CurrentTask,
            IdentityScopeCode::ActiveGoal,
            IdentityScopeCode::SandboxDomain,
            IdentityScopeCode::SocialContext,
            IdentityScopeCode::MaintenanceBoundary,
        ]
        .iter()
        .map(|scope| runtime.identity_decision_hint(*scope))
        .collect();

        // 只写关系侧：追加反证。
        let accepted = runtime.record_other_counter(23, 950, last_event_id);
        assert!(accepted, "counter must be accepted");

        no_leak_self_model = runtime.self_model_snapshot() == self_before;
        no_leak_identity = runtime.identity_registry() == &identity_before;
        no_leak_growth_registry = runtime.growth_registry() == &growth_before;
        no_leak_goals = runtime.goal_snapshot() == goals_before;
        let hints_after: Vec<_> = [
            IdentityScopeCode::Unspecified,
            IdentityScopeCode::CurrentTask,
            IdentityScopeCode::ActiveGoal,
            IdentityScopeCode::SandboxDomain,
            IdentityScopeCode::SocialContext,
            IdentityScopeCode::MaintenanceBoundary,
        ]
        .iter()
        .map(|scope| runtime.identity_decision_hint(*scope))
        .collect();
        no_leak_identity_hints = hints_after == hints_before;

        // 成长只读视图：标签侧字段必须不变；证据索引只允许他者模型指针前进。
        let view_after = runtime.growth_view();
        no_leak_growth_view_labels = view_after.registry_len == view_before.registry_len
            && view_after.registry_event_len == view_before.registry_event_len
            && view_after.registry_sample_len == view_before.registry_sample_len
            && view_after.learning_entries == view_before.learning_entries
            && view_after.procedural_memory_records == view_before.procedural_memory_records
            && view_after.other_identities == view_before.other_identities
            && view_after.social_propositions == view_before.social_propositions
            && view_after.provenance_events == view_before.provenance_events
            && view_after.evidence_refs.len() == view_before.evidence_refs.len()
            && view_after
                .evidence_refs
                .iter()
                .zip(view_before.evidence_refs.iter())
                .all(|(after, before)| {
                    after.source_code == before.source_code
                        && after.ref_id == before.ref_id
                        && (after.source_code == GROWTH_VIEW_OTHER_REF || after == before)
                });

        audit_events += hash_audit(&mut hasher, &runtime);
        for observation in &session1 {
            hash_observation(&mut hasher, observation);
        }
    }
    let neutral_session1 = {
        // 无当前他者事件：中性观测（会话 1 结束前的关系引用仍存在，但作用域化为 None）。
        let runtime = Runtime::with_store(
            64,
            512,
            64,
            FileMemoryStore::new(&state_file).expect("memory store"),
        );
        observe(&runtime, &engine, None)
    };
    hash_observation(&mut hasher, &neutral_session1);

    // ---- 会话 2：真实重启后重建，比较恢复值并给封闭原因码 ----
    let mut session2 = Vec::new();
    let recovery_reason_union;
    let recovery_persisted_relation_keys;
    let recovery_restored_identities;
    let recovery_evicted_identities;
    let recovery_invalid_records;
    let mut recovery_entries_json = String::new();
    {
        let mut runtime = Runtime::with_store(
            64,
            512,
            64,
            FileMemoryStore::new(&state_file).expect("memory store"),
        );
        runtime.restore_memory().expect("restore memory");
        let report = runtime.other_recovery_report().clone();
        recovery_reason_union = report.reason_union;
        recovery_persisted_relation_keys = report.persisted_relation_keys;
        recovery_restored_identities = report.restored_identities;
        recovery_evicted_identities = report.evicted_identities;
        recovery_invalid_records = report.invalid_records;
        for (index, entry) in report.entries.iter().enumerate() {
            if index > 0 {
                recovery_entries_json.push(',');
            }
            recovery_entries_json.push_str(&format!(
                "{{\"relation_key\":{},\"persisted_records\":{},\"restored\":{},\
\"restored_evidence_count\":{},\"restored_counter_count\":{},\"restored_weight_bp\":{},\
\"restored_confidence_bp\":{},\"reason_mask\":{}}}",
                entry.relation_key,
                entry.persisted_records,
                entry.restored,
                entry.restored_evidence_count,
                entry.restored_counter_count,
                entry.restored_weight_bp,
                entry.restored_confidence_bp,
                entry.reason_mask,
            ));
        }

        for condition in CONDITIONS.iter() {
            session2.push(observe(
                &runtime,
                &engine,
                Some(relation_key(condition.observer_id)),
            ));
        }
        audit_events += hash_audit(&mut hasher, &runtime);
        for observation in &session2 {
            hash_observation(&mut hasher, observation);
        }
    }

    // ---- 断言（可核验） ----
    let mut passed = true;
    let expected_weights = [1_500u16, 500, 0, 500];
    for (index, observation) in session1.iter().enumerate() {
        let weight_ok = observation.relation_weight_bp == expected_weights[index]
            && observation.relation_weight_bp
                == expected_weight_bp(observation.evidence_count, observation.counter_count);
        let attribution_ok = observation.cautious_relationship_bp == observation.relation_weight_bp;
        let isolation_ok = observation.non_cautious_relationship_bp == 0;
        let candidates_ok = observation.cautious_candidates >= 2;
        let plan_ok = observation.plan_relationship_bp <= observation.relation_weight_bp;
        if !(weight_ok && attribution_ok && isolation_ok && candidates_ok && plan_ok) {
            passed = false;
        }
    }
    if neutral_session1.cautious_relationship_bp != 0
        || neutral_session1.non_cautious_relationship_bp != 0
        || neutral_session1.plan_relationship_bp != 0
        || neutral_session1.relation_key != 0
    {
        passed = false;
    }
    let benefits: Vec<u16> = session1
        .iter()
        .map(|observation| observation.cautious_total_benefit)
        .collect();
    if !benefits.windows(2).any(|pair| pair[0] != pair[1]) {
        passed = false;
    }
    for (index, observation) in session2.iter().enumerate() {
        let before = session1[index];
        let counter_ok = observation.counter_count == 0;
        let weight_ok =
            observation.relation_weight_bp == expected_weight_bp(observation.evidence_count, 0);
        let attribution_ok = observation.cautious_relationship_bp == observation.relation_weight_bp;
        let isolation_ok = observation.non_cautious_relationship_bp == 0;
        let delta_ok = if before.counter_count > 0 {
            observation.relation_weight_bp > before.relation_weight_bp
        } else {
            observation.relation_weight_bp == before.relation_weight_bp
        };
        if !(counter_ok && weight_ok && attribution_ok && isolation_ok && delta_ok) {
            passed = false;
        }
    }
    let reasons_ok = recovery_reason_union & OTHER_RECOVERY_SUPPORT_ONLY != 0
        && recovery_reason_union & OTHER_RECOVERY_DECAY_NOT_PERSISTED != 0
        && recovery_reason_union & OTHER_RECOVERY_THREAT_NOT_PERSISTED != 0;
    if !reasons_ok {
        passed = false;
    }
    // 最终行动归因：若计划首步是谨慎类动作，其关系账本必须等于该 key 的关系权重。
    // 最终行动种类是否随条件变化**不做要求**，只做记录（`final_action_kind_differs`）。
    let mut final_action_kinds = Vec::new();
    for observation in session1.iter().chain(session2.iter()) {
        final_action_kinds.push(observation.first_kind_code);
        if observation.first_kind_code == ActionKind::Observe.code()
            || observation.first_kind_code == ActionKind::RequestConfirmation.code()
        {
            if observation.plan_relationship_bp != observation.relation_weight_bp {
                passed = false;
            }
        }
    }
    let final_action_kind_differs = final_action_kinds.windows(2).any(|pair| pair[0] != pair[1]);
    if !(no_leak_self_model
        && no_leak_identity
        && no_leak_growth_registry
        && no_leak_goals
        && no_leak_identity_hints
        && no_leak_growth_view_labels)
    {
        passed = false;
    }

    let session1_json = session1
        .iter()
        .map(observation_json)
        .collect::<Vec<_>>()
        .join(",");
    let session2_json = session2
        .iter()
        .map(observation_json)
        .collect::<Vec<_>>()
        .join(",");
    let trace_hash = hasher.finish();

    println!(
        "{{\"conditions\":[{}],\"neutral\":{},\"restored\":[{}],\
\"recovery_reason_union\":{},\"recovery_persisted_relation_keys\":{},\
\"recovery_restored_identities\":{},\"recovery_evicted_identities\":{},\
\"recovery_invalid_records\":{},\"recovery_entries\":[{}],\
\"no_leak_self_model\":{},\"no_leak_identity_registry\":{},\
\"no_leak_growth_registry\":{},\"no_leak_goals\":{},\"no_leak_identity_hints\":{},\
\"no_leak_growth_view_labels\":{},\"final_action_kind_differs\":{},\"audit_events\":{},\
\"contrast_trace_hash\":{},\"passed\":{}}}",
        session1_json,
        observation_json(&neutral_session1),
        session2_json,
        recovery_reason_union,
        recovery_persisted_relation_keys,
        recovery_restored_identities,
        recovery_evicted_identities,
        recovery_invalid_records,
        recovery_entries_json,
        no_leak_self_model,
        no_leak_identity,
        no_leak_growth_registry,
        no_leak_goals,
        no_leak_identity_hints,
        no_leak_growth_view_labels,
        final_action_kind_differs,
        audit_events,
        trace_hash,
        passed,
    );

    if !passed {
        std::process::exit(1);
    }
}
