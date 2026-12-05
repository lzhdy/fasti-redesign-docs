//! M44.5 集成测试：多会话多他者关系条件对照验收（工单 §4.4）。
//!
//! 边界（必须与结论一起引用）：
//! - 只校验「不同关系条件下候选估值差异可观测且可归因到具体 `relation_key`」「跨会话恢复
//!   差异有封闭原因码」「关系数据未写入自我模型 / 身份注册表 / 任何全局标签」。
//! - **不要求最终行动必然不同**；要求差异与归因可审计。
//! - 不证明关系能力、信任、依恋、亲密关系、人格、门槛 7/8 或任何脑事实。
//! - 不接外部平台、不扩记忆 schema、不改 `ci-smoke.sh` 轨迹。

use fasti_core::{
    ActionKind, DecisionContext, DecisionEngine, DecisionPolicy, FileMemoryStore, GoalContext,
    GoalKind, IdentityScopeCode, IdentityValueHint, LearningHint, OtherRelationshipRef, PlanState,
    Runtime, WorldInputRequest, WorldObserverRole, GROWTH_VIEW_OTHER_REF,
    OTHER_RECOVERY_DECAY_NOT_PERSISTED, OTHER_RECOVERY_SUPPORT_ONLY,
    OTHER_RECOVERY_THREAT_NOT_PERSISTED,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(label: &str) -> PathBuf {
    let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fasti-m44-contrast-{label}-{}-{counter}.txt",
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

/// 关系条件：同一脚本、仅关系条件不同（他者身份 / 支持证据条数 / 反证条数）。
#[derive(Clone, Copy, Debug)]
struct Condition {
    observer_id: u16,
    support: u16,
    counters: u16,
}

const CONDITIONS: [Condition; 4] = [
    // 3 支持 / 0 反证 → 权重 1 500。
    Condition {
        observer_id: 23,
        support: 3,
        counters: 0,
    },
    // 3 支持 / 2 反证 → 权重 500，状态仍 Active（反证未达支持数）。
    Condition {
        observer_id: 24,
        support: 3,
        counters: 2,
    },
    // 2 支持 / 2 反证 → 权重 0，状态 Countered。
    Condition {
        observer_id: 25,
        support: 2,
        counters: 2,
    },
    // 1 支持 / 0 反证 → 权重 500：与条件 B 数值相同但 `relation_key` 不同，用于证明归因
    // 走 key 而不是数值。
    Condition {
        observer_id: 26,
        support: 1,
        counters: 0,
    },
];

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
            .unwrap();
        runtime.pump();
        last_event_id = event.id;
    }
    for index in 0..condition.counters {
        assert!(
            runtime.record_other_counter(
                condition.observer_id,
                u64::from(900 + index),
                last_event_id,
            ),
            "counter must be accepted for observer {}",
            condition.observer_id
        );
    }
    last_event_id
}

/// 固定基线决策上下文：除 `other_relationship` 外所有字段在所有条件下完全相同。
fn baseline_context(other_relationship: Option<OtherRelationshipRef>) -> DecisionContext {
    DecisionContext {
        now_ns: 10_000_000,
        state: PlanState {
            goal_progress_bp: 0,
            threat_bp: 0,
            // ≥ 2 000 才会生成 Observe；≥ high_ambiguity（8 000）才会生成 RequestConfirmation。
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

/// 单个条件下的可核验观测；全部为纯数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Observation {
    relation_key: u64,
    evidence_count: u32,
    counter_count: u32,
    relation_weight_bp: u16,
    confidence_bp: u16,
    /// 谨慎类候选（Observe / RequestConfirmation）的关系账本读数（各候选一致）。
    cautious_relationship_bp: u16,
    /// 非谨慎类候选的关系账本读数；必须恒为 0。
    non_cautious_relationship_bp: u16,
    /// 谨慎类候选的 `total_benefit`（各候选一致）。
    cautious_total_benefit: u16,
    /// 最终行动：disposition code、计划首步动作 code、outcome 置信度、计划关系账本。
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

    let mut cautious_relationship_bp = None;
    let mut cautious_total_benefit = None;
    let mut non_cautious_relationship_bp = 0;
    let mut cautious_seen = 0usize;
    for option in &options {
        if is_cautious(option.kind) {
            cautious_seen += 1;
            let relationship_bp = option.ledgers.relationship_bp;
            match cautious_relationship_bp {
                None => {
                    cautious_relationship_bp = Some(relationship_bp);
                    cautious_total_benefit = Some(option.ledgers.total_benefit());
                }
                Some(previous) => assert_eq!(
                    previous, relationship_bp,
                    "谨慎类候选的关系账本必须一致，否则无法归因"
                ),
            }
        } else {
            non_cautious_relationship_bp =
                non_cautious_relationship_bp.max(option.ledgers.relationship_bp);
        }
    }
    assert!(
        cautious_seen >= 2,
        "基线上下文必须同时生成 Observe 与 RequestConfirmation，实际 {cautious_seen}"
    );

    let outcome = engine.decide(context);
    Observation {
        relation_key: scoped.map_or(0, |reference| reference.relation_key),
        evidence_count: scoped.map_or(0, |reference| reference.evidence_count),
        counter_count: scoped.map_or(0, |reference| reference.counter_count),
        relation_weight_bp: scoped.map_or(0, |reference| reference.relation_weight_bp),
        confidence_bp: scoped.map_or(0, |reference| reference.confidence_bp),
        cautious_relationship_bp: cautious_relationship_bp.unwrap_or(0),
        non_cautious_relationship_bp,
        cautious_total_benefit: cautious_total_benefit.unwrap_or(0),
        disposition_code: outcome.disposition.code(),
        first_kind_code: outcome
            .plan
            .first_kind()
            .map_or(u16::MAX, |kind| kind.code()),
        outcome_confidence_bp: outcome.confidence_bp,
        plan_relationship_bp: outcome.plan.ledgers.relationship_bp,
    }
}

/// 关系权重必须是（支持数, 反证数）的纯函数，且支持数 = 证据条数 − 反证条数。
fn expected_weight_bp(evidence_count: u32, counter_count: u32) -> u16 {
    let support = evidence_count.saturating_sub(counter_count);
    let support_bp = support.saturating_mul(500);
    let counter_bp = counter_count.saturating_mul(500);
    support_bp.saturating_sub(counter_bp).min(10_000) as u16
}

fn seed_all(runtime: &mut Runtime<FileMemoryStore>) {
    for condition in CONDITIONS.iter() {
        seed(runtime, condition);
    }
}

#[test]
fn relationship_conditions_change_candidate_valuation_attributably() {
    let path = temp_path("conditions");
    {
        let mut runtime = Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
        seed_all(&mut runtime);
        let engine = DecisionEngine::new(DecisionPolicy::default());

        let observations: Vec<Observation> = CONDITIONS
            .iter()
            .map(|condition| observe(&runtime, &engine, Some(relation_key(condition.observer_id))))
            .collect();

        // 1) 权重可由（证据条数, 反证条数）复算，且与关系引用读数一致。
        for observation in &observations {
            assert_eq!(
                observation.relation_weight_bp,
                expected_weight_bp(observation.evidence_count, observation.counter_count),
                "关系权重必须可复算"
            );
            // 2) 谨慎类候选的关系账本读数 == 该 key 的关系权重（可归因）。
            assert_eq!(
                observation.cautious_relationship_bp,
                observation.relation_weight_bp
            );
            // 3) 非谨慎类候选永远拿不到关系账本。
            assert_eq!(observation.non_cautious_relationship_bp, 0);
        }

        // 4) 条件之间候选估值存在可观测差异（不要求最终行动不同）。
        let weights: Vec<u16> = observations
            .iter()
            .map(|observation| observation.cautious_relationship_bp)
            .collect();
        assert_eq!(weights, vec![1_500, 500, 0, 500], "条件权重应可复现");
        let benefits: Vec<u16> = observations
            .iter()
            .map(|observation| observation.cautious_total_benefit)
            .collect();
        assert!(
            benefits.windows(2).any(|pair| pair[0] != pair[1]),
            "谨慎类候选估值必须存在可观测差异：{benefits:?}"
        );

        // 5) 数值相同（500）但 key 不同的两个条件，归因必须落在各自的 relation_key 上。
        assert_eq!(observations[1].relation_weight_bp, 500);
        assert_eq!(observations[3].relation_weight_bp, 500);
        assert_eq!(observations[1].relation_key, relation_key(24));
        assert_eq!(observations[3].relation_key, relation_key(26));
        assert_ne!(observations[1].relation_key, observations[3].relation_key);
        assert_ne!(
            observations[1].evidence_count,
            observations[3].evidence_count
        );

        // 6) 最终行动只做记录与一致性校验：计划关系账本不得超过该 key 的权重；若计划首步是
        //    谨慎类动作，其关系账本必须等于该 key 的权重（最终行动同样可归因）。
        //    最终行动种类是否随条件变化**不做要求**。
        for observation in &observations {
            assert!(observation.plan_relationship_bp <= observation.relation_weight_bp);
            if observation.first_kind_code == ActionKind::Observe.code()
                || observation.first_kind_code == ActionKind::RequestConfirmation.code()
            {
                assert_eq!(
                    observation.plan_relationship_bp, observation.relation_weight_bp,
                    "谨慎类最终行动的关系账本必须等于该 key 的关系权重"
                );
            }
        }
    }
    cleanup(&path);
}

#[test]
fn relationship_weight_stays_off_non_cautious_options_and_neutral_without_other() {
    let path = temp_path("neutral");
    {
        let mut runtime = Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
        seed_all(&mut runtime);
        let engine = DecisionEngine::new(DecisionPolicy::default());

        // 无当前他者事件：全部候选的关系账本必须为 0（中性），且与「有他者」条件不同。
        let neutral = observe(&runtime, &engine, None);
        assert_eq!(neutral.relation_key, 0);
        assert_eq!(neutral.cautious_relationship_bp, 0);
        assert_eq!(neutral.non_cautious_relationship_bp, 0);
        assert_eq!(neutral.plan_relationship_bp, 0);

        let scoped = observe(&runtime, &engine, Some(relation_key(23)));
        assert_ne!(scoped.cautious_relationship_bp, 0);
        assert_eq!(scoped.non_cautious_relationship_bp, 0);

        // 未知 key：仍然中性，不回落到任何历史他者。
        let unknown = observe(&runtime, &engine, Some(relation_key(99)));
        assert_eq!(unknown.cautious_relationship_bp, 0);
        assert_eq!(unknown.relation_key, 0);
    }
    cleanup(&path);
}

#[test]
fn relationship_only_writes_leave_self_model_identity_and_labels_untouched() {
    let path = temp_path("noleak");
    {
        let mut runtime = Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
        // 先建立他者身份（世界事件路径会触碰多个模块），再取基线。
        let last_event_id = seed(
            &mut runtime,
            &Condition {
                observer_id: 23,
                support: 3,
                counters: 0,
            },
        );

        let self_before = runtime.self_model_snapshot();
        let identity_before = runtime.identity_registry().clone();
        let narratives_before = runtime.identity_narratives().clone();
        let migrations_before = runtime.identity_migrations().clone();
        let growth_before = runtime.growth_registry().clone();
        let growth_view_before = runtime.growth_view();
        let goals_before = runtime.goal_snapshot();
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

        // 只写关系侧：反证 + 社会镜映命题。
        assert!(runtime.record_other_counter(23, 901, last_event_id));
        assert!(runtime.record_other_counter(23, 902, last_event_id));

        // 断言：关系侧写入不得改变自我模型、身份注册表、身份叙事 / 迁移、成长注册表、目标账本，
        // 也不得改变任何 scope 下的身份决策提示。
        assert_eq!(runtime.self_model_snapshot(), self_before);
        assert_eq!(runtime.identity_registry(), &identity_before);
        assert_eq!(runtime.identity_narratives(), &narratives_before);
        assert_eq!(runtime.identity_migrations(), &migrations_before);
        assert_eq!(runtime.growth_registry(), &growth_before);
        // 成长只读视图：标签侧字段必须逐位不变；`evidence_refs` 是证据索引，允许且只允许
        // 他者模型指针（`GROWTH_VIEW_OTHER_REF`）的 `parent_event_id` / `evidence_id` 前进——
        // 那是「最新证据是谁」的指针，不是关系权重、也不是任何标签写入。
        let growth_view_after = runtime.growth_view();
        assert_eq!(
            growth_view_after.registry_len,
            growth_view_before.registry_len
        );
        assert_eq!(
            growth_view_after.registry_event_len,
            growth_view_before.registry_event_len
        );
        assert_eq!(
            growth_view_after.registry_sample_len,
            growth_view_before.registry_sample_len
        );
        assert_eq!(
            growth_view_after.learning_entries,
            growth_view_before.learning_entries
        );
        assert_eq!(
            growth_view_after.procedural_memory_records,
            growth_view_before.procedural_memory_records
        );
        assert_eq!(
            growth_view_after.other_identities,
            growth_view_before.other_identities
        );
        assert_eq!(
            growth_view_after.social_propositions,
            growth_view_before.social_propositions
        );
        assert_eq!(
            growth_view_after.provenance_events,
            growth_view_before.provenance_events
        );
        assert_eq!(
            growth_view_after.evidence_refs.len(),
            growth_view_before.evidence_refs.len(),
            "关系侧写入不得新增证据索引条目"
        );
        for (after, before) in growth_view_after
            .evidence_refs
            .iter()
            .zip(growth_view_before.evidence_refs.iter())
        {
            assert_eq!(after.source_code, before.source_code);
            assert_eq!(
                after.ref_id, before.ref_id,
                "证据索引的 ref_id 不得改变（否则等于换了一个标签指向）"
            );
            if after.source_code != GROWTH_VIEW_OTHER_REF {
                assert_eq!(after, before, "非他者来源的证据索引必须逐位不变");
            }
        }
        assert_eq!(runtime.goal_snapshot(), goals_before);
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
        assert_eq!(hints_after, hints_before);

        // 关系权重确实变了（证明上面的「未变」不是因为写入没生效）。
        let reference = runtime
            .scoped_other_relationship(Some(relation_key(23)))
            .expect("scoped relationship");
        assert_eq!(reference.counter_count, 2);
        assert_eq!(reference.relation_weight_bp, 500);
    }
    cleanup(&path);
}

#[test]
fn relationship_handles_stay_out_of_self_identity_and_label_modules() {
    // 静态边界：关系权重 / 关系引用句柄只允许出现在关系侧与决策消费侧的白名单模块里。
    let src_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let allowed = [
        "other_model.rs",
        "other_recovery.rs",
        "runtime.rs",
        "decision.rs",
        "lib.rs",
        "social_mirror.rs",
    ];
    let forbidden_symbols = [
        "OtherRelationshipRef",
        "relation_weight_bp",
        "other_relation_key",
        "relationship_refs",
        "relationship_ref(",
        "OtherIdentityState",
    ];
    for entry in std::fs::read_dir(&src_root).expect("src dir") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|value| value.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if allowed.contains(&name.as_str()) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for symbol in forbidden_symbols {
            assert!(
                !source.contains(symbol),
                "{name} 不得持有关系权重 / 关系引用句柄：{symbol}"
            );
        }
    }

    // 自我模型、身份域、成长注册表、目标、学习、L6 提案 / 协调、语言各模块：非测试代码不得
    // 引用 other_model。唯一例外是 `l6_model.rs` —— 它按 M40 冻结口径只携带只读
    // `OtherModelSnapshot` 投影，不写入任何标签。
    let label_modules = [
        "self_model.rs",
        "identity_ownership.rs",
        "identity_narrative.rs",
        "growth_registry.rs",
        "goal.rs",
        "goal_store.rs",
        "learning.rs",
        "l6_coordinator.rs",
        "l6_proposal.rs",
        "language_control.rs",
        "language_interpreter.rs",
        "language_session.rs",
    ];
    for module in label_modules {
        let source = std::fs::read_to_string(src_root.join(module)).unwrap();
        let production = match source.find("#[cfg(test)]") {
            Some(index) => &source[..index],
            None => source.as_str(),
        };
        assert!(
            !production.contains("other_model"),
            "{module} 的非测试代码不得引用 other_model"
        );
    }

    let l6_model = std::fs::read_to_string(src_root.join("l6_model.rs")).unwrap();
    let l6_production = match l6_model.find("#[cfg(test)]") {
        Some(index) => &l6_model[..index],
        None => l6_model.as_str(),
    };
    assert!(
        l6_production.contains("OtherModelSnapshot"),
        "l6_model.rs 只允许以只读快照形式携带他者模型"
    );
    for symbol in forbidden_symbols {
        assert!(
            !l6_production.contains(symbol),
            "l6_model.rs 不得持有关系权重 / 关系引用句柄：{symbol}"
        );
    }
}

#[test]
fn cross_session_restore_keeps_the_contrast_attributable() {
    let path = temp_path("restore");
    let mut before = Vec::new();
    {
        let mut runtime = Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
        seed_all(&mut runtime);
        for condition in CONDITIONS.iter() {
            let reference = runtime
                .scoped_other_relationship(Some(relation_key(condition.observer_id)))
                .expect("scoped relationship before restart");
            before.push((
                reference.relation_key,
                reference.evidence_count,
                reference.counter_count,
                reference.relation_weight_bp,
            ));
        }
    }

    {
        let mut reopened = Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
        reopened.restore_memory().unwrap();
        let report = reopened.other_recovery_report().clone();
        assert!(report.persisted_relation_keys >= CONDITIONS.len() as u64);

        for (index, condition) in CONDITIONS.iter().enumerate() {
            let key = relation_key(condition.observer_id);
            let (before_key, before_evidence, before_counters, before_weight) = before[index];
            assert_eq!(before_key, key);

            let restored = reopened
                .scoped_other_relationship(Some(key))
                .expect("scoped relationship after restart");
            assert_eq!(restored.relation_key, key);
            // 反证不跨会话：恢复值只由持久支持证据重算。
            assert_eq!(restored.counter_count, 0);
            assert_eq!(
                restored.relation_weight_bp,
                expected_weight_bp(restored.evidence_count, 0)
            );
            // 恢复差异必须由封闭原因码解释，而不是「未观察到」。
            let entry = report
                .entries
                .iter()
                .find(|entry| entry.relation_key == key)
                .expect("recovery entry");
            assert!(entry.restored);
            assert_ne!(entry.reason_mask & OTHER_RECOVERY_SUPPORT_ONLY, 0);
            assert_ne!(entry.reason_mask & OTHER_RECOVERY_DECAY_NOT_PERSISTED, 0);
            assert_ne!(entry.reason_mask & OTHER_RECOVERY_THREAT_NOT_PERSISTED, 0);
            assert_eq!(entry.restored_weight_bp, restored.relation_weight_bp);

            // 有反证的条件：恢复权重高于重启前，差异归因到「反证未持久化」。
            if before_counters > 0 {
                assert!(
                    restored.relation_weight_bp > before_weight,
                    "反证不跨会话 → 恢复权重应高于重启前（key {key}）"
                );
            } else {
                assert_eq!(restored.relation_weight_bp, before_weight);
            }
            assert!(restored.evidence_count <= before_evidence + before_counters);
        }

        // 恢复后的对照仍可归因：谨慎类候选拿到的就是恢复权重。
        let engine = DecisionEngine::new(DecisionPolicy::default());
        for condition in CONDITIONS.iter() {
            let observation = observe(
                &reopened,
                &engine,
                Some(relation_key(condition.observer_id)),
            );
            assert_eq!(
                observation.cautious_relationship_bp,
                observation.relation_weight_bp
            );
            assert_eq!(observation.non_cautious_relationship_bp, 0);
        }
    }
    cleanup(&path);
}

#[test]
fn contrast_observations_are_deterministic_across_two_runs() {
    let engine = DecisionEngine::new(DecisionPolicy::default());
    let run = |label: &str| {
        let path = temp_path(label);
        let mut observations = Vec::new();
        {
            let mut runtime =
                Runtime::with_store(64, 512, 64, FileMemoryStore::new(&path).unwrap());
            seed_all(&mut runtime);
            for condition in CONDITIONS.iter() {
                observations.push(observe(
                    &runtime,
                    &engine,
                    Some(relation_key(condition.observer_id)),
                ));
            }
            observations.push(observe(&runtime, &engine, None));
        }
        cleanup(&path);
        observations
    };

    let first = run("determinism-a");
    let second = run("determinism-b");
    assert_eq!(first, second, "同一脚本、同一条件必须逐位可重放");
}
