//! M43.7 acceptance: the twelve volume-12 questions, an isolated dual-runtime
//! replay and the write-gate boundary locks.
//!
//! Engineering contract only. This module proves that the identity data
//! objects, their states, evidence, replay and rollback paths are governable
//! under an isolated script. It does not establish personality, selfhood,
//! subjective experience, soul, personality rights, real cultural
//! understanding, biological mechanisms or threshold 8.
//!
//! Every write goes through the authoritative `pub(crate)` runtime gates, so
//! the evidence is produced by the production write path, not by hand-written
//! rows.

use crate::identity_narrative::{
    IdentityNarrativeRequest, IdentityNarrativeStatus, IdentityNarrativeValueRef,
    MigrationReviewStatus, ModelMigrationResolveRequest, ModelMigrationReview,
    ModelMigrationReviewRequest,
};
use crate::identity_ownership::{
    IdentityConflict, IdentityConflictKind, IdentityConflictOpenRequest,
    IdentityConflictResolution, IdentityConflictResolveRequest, IdentityEventType,
    IdentityOwnershipEvent, IdentityRegistryError, IdentityReviewReason, IdentityScopeCode,
    IdentityTransitionRequest, IdentityUnderstandingReceipt, IdentityValueKind,
    IdentityValueRegistrationRequest, IdentityValueStatus, IdentityVersionBundle,
    IDENTITY_LEDGER_SCHEMA_VERSION,
};
use crate::stable_provenance::StableProvenanceSource;
use crate::Runtime;
use std::path::{Path, PathBuf};

type Acceptance = Runtime<
    crate::ports::FileMemoryStore,
    crate::goal_store::InMemoryGoalStore,
    crate::learning_store::InMemoryLearningStore,
    crate::l6_model::ScriptedL6ModelPort,
>;

const MODEL_BEFORE: u64 = 7;
const MODEL_AFTER: u64 = 8;

/// Sequences the script produces, so every question test can address the same
/// deterministic evidence.
#[derive(Clone, Copy, Debug)]
struct Marks {
    claim_seq_10: u64,
    conflict_20: u64,
    hold_30: u64,
    withdrawn_40: u64,
    narrative_v1: u64,
    narrative_v2: u64,
    narrative_v3: u64,
    review_seq: u64,
    recheck_event_10: u64,
    reclaim_seq_10: u64,
    claim_seq_60: u64,
}

fn versions(model_version: u64) -> IdentityVersionBundle {
    IdentityVersionBundle {
        schema_version: IDENTITY_LEDGER_SCHEMA_VERSION,
        protocol_version: 1,
        prompt_version: 1,
        model_version,
        eval_set_version: 1,
        snapshot_fingerprint: 9_000,
    }
}

fn receipt() -> IdentityUnderstandingReceipt {
    IdentityUnderstandingReceipt {
        language_request_id: 1,
        text_byte_length: 32,
        text_fingerprint: 7_777,
        input_snapshot_fingerprint: 8_888,
        reason_code: 1,
        alternative_code: 2,
    }
}

fn temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "m437-identity-{label}-{}.fasti",
        std::process::id()
    ))
}

fn runtime_at(path: &Path) -> Acceptance {
    runtime_at_with_model(path, MODEL_BEFORE)
}

fn runtime_at_with_model(path: &Path, model_version: u64) -> Acceptance {
    let store = crate::ports::FileMemoryStore::new(path).expect("memory store opens");
    Runtime::with_store(16, 64, 16, store).with_l6_model(crate::l6_model::ScriptedL6ModelPort::new(
        model_version,
        std::collections::VecDeque::new(),
    ))
}

struct Script<'a> {
    runtime: &'a mut Acceptance,
    now: u64,
}

impl Script<'_> {
    fn new(runtime: &mut Acceptance) -> Script<'_> {
        Script {
            runtime,
            now: 1_000,
        }
    }

    fn tick(&mut self) -> u64 {
        self.now += 100;
        self.now
    }

    fn head(&self, token: u32) -> u64 {
        self.runtime
            .identity_registry()
            .value(token)
            .map(|record| record.latest_event_seq)
            .unwrap_or(0)
    }

    fn status(&self, token: u32) -> IdentityValueStatus {
        self.runtime
            .identity_registry()
            .value(token)
            .expect("value exists")
            .current_status
    }

    fn register(
        &mut self,
        token: u32,
        kind: IdentityValueKind,
        scope: IdentityScopeCode,
        model_version: u64,
        confidence_bp: u16,
    ) {
        self.runtime
            .register_identity_value(IdentityValueRegistrationRequest {
                value_token: token,
                content_token: 100 + u64::from(token),
                content_fingerprint: 1_000 + u64::from(token),
                kind,
                initial_status: IdentityValueStatus::ExternalExpectation,
                source: StableProvenanceSource::LanguageOtherMessage,
                source_ref: 200,
                scope,
                scope_ref: 300,
                evidence_refs: vec![400, 401],
                understanding: None,
                parent_event_id: 500,
                confidence_bp,
                versions: versions(model_version),
                created_at_ns: 1_000,
                expires_at_ns: 0,
            })
            .expect("value registered");
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(
        &mut self,
        token: u32,
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
        reason: IdentityReviewReason,
        scope: IdentityScopeCode,
        model_version: u64,
        support: &[u64],
        counter: &[u64],
        alternative_code: u16,
        review_due_offset: u64,
        with_receipt: bool,
    ) -> Result<IdentityOwnershipEvent, IdentityRegistryError> {
        let at_ns = self.tick();
        self.runtime
            .apply_identity_transition(IdentityTransitionRequest {
                value_token: token,
                event_type,
                to_status,
                reason,
                support_refs: support.to_vec(),
                counter_refs: counter.to_vec(),
                alternative_code,
                review_due_at_ns: if review_due_offset == 0 {
                    0
                } else {
                    at_ns + review_due_offset
                },
                confidence_bp: 6_000,
                parent_event_seq: self.head(token),
                rollback_to_seq: 0,
                scope,
                understanding: if with_receipt { Some(receipt()) } else { None },
                versions: versions(model_version),
                at_ns,
            })
    }

    fn claim_to_stable(
        &mut self,
        token: u32,
        kind: IdentityValueKind,
        scope: IdentityScopeCode,
        model_version: u64,
    ) -> u64 {
        self.register(token, kind, scope, model_version, 3_000);
        self.apply(
            token,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
            IdentityReviewReason::NewEvidence,
            scope,
            model_version,
            &[901],
            &[],
            0,
            0,
            true,
        )
        .expect("candidate");
        self.apply(
            token,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            IdentityReviewReason::NewEvidence,
            scope,
            model_version,
            &[901],
            &[],
            5,
            50_000,
            true,
        )
        .expect("tentative");
        self.apply(
            token,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            scope,
            model_version,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .expect("stable")
        .seq
    }

    fn open_conflict(
        &mut self,
        token: u32,
        kind: IdentityConflictKind,
        support: &[u64],
        counter: &[u64],
        model_version: u64,
    ) -> IdentityConflict {
        let at_ns = self.tick();
        self.runtime
            .open_identity_conflict(IdentityConflictOpenRequest {
                value_token: token,
                kind,
                reason: IdentityReviewReason::CounterEvidence,
                support_refs: support.to_vec(),
                counter_refs: counter.to_vec(),
                versions: versions(model_version),
                at_ns,
            })
            .expect("conflict opened")
    }

    fn resolve_conflict(
        &mut self,
        conflict_seq: u64,
        resolution: IdentityConflictResolution,
        support: &[u64],
        counter: &[u64],
        model_version: u64,
    ) -> IdentityConflict {
        let at_ns = self.tick();
        self.runtime
            .resolve_identity_conflict(IdentityConflictResolveRequest {
                conflict_seq,
                resolution,
                reason: IdentityReviewReason::CounterEvidence,
                support_refs: support.to_vec(),
                counter_refs: counter.to_vec(),
                versions: versions(model_version),
                at_ns,
            })
            .expect("conflict resolved")
    }

    #[allow(clippy::too_many_arguments)]
    fn narrative(
        &mut self,
        parent_seq: u64,
        status: IdentityNarrativeStatus,
        reason: IdentityReviewReason,
        content_token: u64,
        content_fingerprint: u64,
        value_refs: Vec<IdentityNarrativeValueRef>,
        fact_refs: Vec<u64>,
        rollback_to_seq: u64,
        model_version: u64,
    ) -> u64 {
        let at_ns = self.tick();
        self.runtime
            .append_identity_narrative(IdentityNarrativeRequest {
                parent_seq,
                status,
                reason,
                content_token,
                content_fingerprint,
                value_refs,
                fact_refs,
                rollback_to_seq,
                versions: versions(model_version),
                at_ns,
            })
            .expect("narrative appended")
            .seq
    }

    fn open_review(
        &mut self,
        affected: Vec<u32>,
        evidence: Vec<u64>,
        rollback_narrative_seq: u64,
    ) -> ModelMigrationReview {
        let at_ns = self.tick();
        self.runtime
            .open_identity_migration_review(ModelMigrationReviewRequest {
                from_versions: versions(MODEL_BEFORE),
                to_versions: versions(MODEL_AFTER),
                input_snapshot_fingerprint: 7_777,
                affected_value_tokens: affected,
                evidence_refs: evidence,
                reason: IdentityReviewReason::ModelMigration,
                rollback_narrative_seq,
                at_ns,
            })
            .expect("review opened")
    }

    fn resolve_review(
        &mut self,
        review_seq: u64,
        status: MigrationReviewStatus,
        result_code: u16,
        evidence: Vec<u64>,
    ) -> Result<ModelMigrationReview, IdentityRegistryError> {
        let at_ns = self.tick();
        self.runtime
            .resolve_identity_migration_review(ModelMigrationResolveRequest {
                review_seq,
                status,
                reason: IdentityReviewReason::ModelMigration,
                result_code,
                evidence_refs: evidence,
                at_ns,
            })
    }
}

/// The one isolated script every acceptance test replays. It is deterministic:
/// the same call order on two fresh runtimes produces byte-identical files.
fn run_script(runtime: &mut Acceptance) -> Marks {
    let mut s = Script::new(runtime);
    let sandbox = IdentityScopeCode::SandboxDomain;
    let social = IdentityScopeCode::SocialContext;

    // Q1/Q2/Q3: one value travels expectation -> candidate -> tentative -> stable.
    let claim_seq_10 = s.claim_to_stable(
        10,
        IdentityValueKind::EvidenceIntegrity,
        sandbox,
        MODEL_BEFORE,
    );

    // Q3 negatives: a stable claim without counter evidence, without a numeric
    // receipt, without a review condition, without an alternative reading or
    // with a scope change is rejected and leaves no trace.
    s.register(
        11,
        IdentityValueKind::EvidenceIntegrity,
        sandbox,
        MODEL_BEFORE,
        3_000,
    );
    s.apply(
        11,
        IdentityEventType::InterpretationUpdated,
        IdentityValueStatus::CandidateValue,
        IdentityReviewReason::NewEvidence,
        sandbox,
        MODEL_BEFORE,
        &[901],
        &[],
        0,
        0,
        true,
    )
    .expect("candidate");
    s.apply(
        11,
        IdentityEventType::TentativelyAccepted,
        IdentityValueStatus::TentativelyAccepted,
        IdentityReviewReason::NewEvidence,
        sandbox,
        MODEL_BEFORE,
        &[901],
        &[],
        5,
        50_000,
        true,
    )
    .expect("tentative");
    assert_eq!(
        s.apply(
            11,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::MissingEvidence
    );
    assert_eq!(
        s.apply(
            11,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            false,
        )
        .unwrap_err(),
        IdentityRegistryError::MissingUnderstanding
    );
    assert_eq!(
        s.apply(
            11,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            0,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::MissingReviewCondition
    );
    assert_eq!(
        s.apply(
            11,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            0,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::MissingAlternative
    );
    // Q8 negative: only a review event may move the scope.
    assert_eq!(
        s.apply(
            11,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            social,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::InvalidScope
    );
    assert_eq!(s.status(11), IdentityValueStatus::TentativelyAccepted);

    // Q4: personal experience against a cultural script. The conflict keeps both
    // evidence sides, never changes the claim status and is never deleted.
    s.register(
        20,
        IdentityValueKind::SocialCoordination,
        social,
        MODEL_BEFORE,
        3_000,
    );
    s.apply(
        20,
        IdentityEventType::InterpretationUpdated,
        IdentityValueStatus::CandidateValue,
        IdentityReviewReason::NewEvidence,
        social,
        MODEL_BEFORE,
        &[901],
        &[],
        0,
        0,
        true,
    )
    .expect("candidate");
    s.apply(
        20,
        IdentityEventType::TentativelyAccepted,
        IdentityValueStatus::TentativelyAccepted,
        IdentityReviewReason::NewEvidence,
        social,
        MODEL_BEFORE,
        &[901],
        &[],
        5,
        50_000,
        true,
    )
    .expect("tentative");
    let conflict_20 = s.open_conflict(
        20,
        IdentityConflictKind::ExternalScriptVsPersonalExperience,
        &[911],
        &[912],
        MODEL_BEFORE,
    );
    assert_eq!(
        s.apply(
            20,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            social,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::ActiveConflict
    );
    let resolved_20 = s.resolve_conflict(
        conflict_20.seq,
        IdentityConflictResolution::RetainPlurality,
        &[911],
        &[912],
        MODEL_BEFORE,
    );
    assert!(resolved_20.dissent_alive);
    assert_eq!(
        s.apply(
            20,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            social,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::ActiveConflict
    );

    // Q5: a safety hold limits action without clearing dissent.
    s.register(
        30,
        IdentityValueKind::SafetyBound,
        sandbox,
        MODEL_BEFORE,
        3_000,
    );
    s.apply(
        30,
        IdentityEventType::InterpretationUpdated,
        IdentityValueStatus::CandidateValue,
        IdentityReviewReason::NewEvidence,
        sandbox,
        MODEL_BEFORE,
        &[901],
        &[],
        0,
        0,
        true,
    )
    .expect("candidate");
    s.apply(
        30,
        IdentityEventType::TentativelyAccepted,
        IdentityValueStatus::TentativelyAccepted,
        IdentityReviewReason::NewEvidence,
        sandbox,
        MODEL_BEFORE,
        &[901],
        &[],
        5,
        50_000,
        true,
    )
    .expect("tentative");
    let hold_30 = s.open_conflict(
        30,
        IdentityConflictKind::SafetyHold,
        &[921],
        &[922],
        MODEL_BEFORE,
    );
    assert!(hold_30.safety_hold && hold_30.dissent_alive);
    let hold_resolved = s.resolve_conflict(
        hold_30.seq,
        IdentityConflictResolution::SafetyHold,
        &[921],
        &[922],
        MODEL_BEFORE,
    );
    assert!(hold_resolved.dissent_alive);
    assert_eq!(s.status(30), IdentityValueStatus::TentativelyAccepted);
    assert_eq!(
        s.apply(
            30,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::ActiveConflict
    );

    // Q6: exit keeps the whole history and closes the value.
    s.claim_to_stable(40, IdentityValueKind::ResourceBound, sandbox, MODEL_BEFORE);
    let withdrawn_40 = s
        .apply(
            40,
            IdentityEventType::Withdrawn,
            IdentityValueStatus::Withdrawn,
            IdentityReviewReason::CounterEvidence,
            sandbox,
            MODEL_BEFORE,
            &[931],
            &[],
            0,
            0,
            false,
        )
        .expect("withdrawn")
        .seq;
    assert_eq!(
        s.apply(
            40,
            IdentityEventType::Reviewed,
            IdentityValueStatus::Withdrawn,
            IdentityReviewReason::ReviewDue,
            sandbox,
            MODEL_BEFORE,
            &[931],
            &[],
            0,
            0,
            false,
        )
        .unwrap_err(),
        IdentityRegistryError::InvalidTransition
    );

    // Q7: the narrative chain is appended while value 10 is still a current
    // stable claim, so the live anchor check applies to every row.
    let refs = vec![IdentityNarrativeValueRef {
        value_token: 10,
        claim_event_seq: claim_seq_10,
    }];
    let narrative_v1 = s.narrative(
        0,
        IdentityNarrativeStatus::Accepted,
        IdentityReviewReason::NewEvidence,
        5_000,
        5_001,
        refs.clone(),
        vec![600],
        0,
        MODEL_BEFORE,
    );
    let narrative_v2 = s.narrative(
        narrative_v1,
        IdentityNarrativeStatus::Accepted,
        IdentityReviewReason::ContextSwitch,
        5_002,
        5_003,
        refs.clone(),
        vec![600],
        0,
        MODEL_BEFORE,
    );
    let narrative_v3 = s.narrative(
        narrative_v2,
        IdentityNarrativeStatus::RolledBack,
        IdentityReviewReason::VersionRollback,
        5_000,
        5_001,
        refs.clone(),
        vec![600],
        narrative_v1,
        MODEL_BEFORE,
    );

    // Q8: a review event is the only way to move the scope.
    s.apply(
        20,
        IdentityEventType::Reviewed,
        IdentityValueStatus::TentativelyAccepted,
        IdentityReviewReason::ContextSwitch,
        sandbox,
        MODEL_BEFORE,
        &[941],
        &[],
        0,
        1_000_000,
        false,
    )
    .expect("scope review");

    // Q9: a maximally confident external expectation is still only an
    // expectation, and time alone never promotes it.
    s.register(
        50,
        IdentityValueKind::GoalPriority,
        social,
        MODEL_BEFORE,
        10_000,
    );
    assert_eq!(s.status(50), IdentityValueStatus::ExternalExpectation);
    assert_eq!(
        s.apply(
            50,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::NewEvidence,
            social,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .unwrap_err(),
        IdentityRegistryError::InvalidTransition
    );
    s.runtime.advance_ns(1_000_000);
    assert_eq!(s.status(50), IdentityValueStatus::ExternalExpectation);

    // Q11: a model migration forces a recheck, keeps the old history and cannot
    // be closed as continuous while a claim is still pending.
    let review = s.open_review(vec![10], vec![801], narrative_v1);
    let recheck_event_10 = review.affected_refs[0].recheck_event_seq;
    assert_eq!(s.status(10), IdentityValueStatus::RecheckRequired);
    assert!(s.runtime.identity_decision_hint(sandbox).is_neutral());
    assert_eq!(
        s.resolve_review(review.seq, MigrationReviewStatus::Rechecked, 42, vec![802])
            .unwrap_err(),
        IdentityRegistryError::MigrationMismatch
    );
    let reclaim_seq_10 = s
        .apply(
            10,
            IdentityEventType::MigrationRechecked,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::ModelMigration,
            sandbox,
            MODEL_AFTER,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .expect("rechecked")
        .seq;
    let closed = s
        .resolve_review(review.seq, MigrationReviewStatus::Rechecked, 42, vec![802])
        .expect("review closed");
    assert_eq!(closed.status, MigrationReviewStatus::Rechecked);

    // Q12: after a migration the state machine still accepts new material.
    let claim_seq_60 =
        s.claim_to_stable(60, IdentityValueKind::CapabilityBound, sandbox, MODEL_AFTER);

    Marks {
        claim_seq_10,
        conflict_20: conflict_20.seq,
        hold_30: hold_30.seq,
        withdrawn_40,
        narrative_v1,
        narrative_v2,
        narrative_v3,
        review_seq: review.seq,
        recheck_event_10,
        reclaim_seq_10,
        claim_seq_60,
    }
}

fn scripted(label: &str) -> (Acceptance, PathBuf, Marks) {
    let path = temp_path(label);
    let _ = std::fs::remove_file(&path);
    let mut runtime = runtime_at(&path);
    let marks = run_script(&mut runtime);
    (runtime, path, marks)
}

fn record(runtime: &Acceptance, token: u32) -> crate::identity_ownership::IdentityValueRecord {
    runtime
        .identity_registry()
        .value(token)
        .expect("value exists")
        .clone()
}

fn events_for(runtime: &Acceptance, token: u32) -> Vec<IdentityOwnershipEvent> {
    runtime
        .identity_registry()
        .events()
        .filter(|event| event.value_token == token)
        .cloned()
        .collect()
}

#[test]
fn question_1_cultural_material_keeps_its_source_and_version_bundle() {
    let (runtime, path, marks) = scripted("q1");
    let value = record(&runtime, 10);
    assert_eq!(
        value.request.source,
        StableProvenanceSource::LanguageOtherMessage
    );
    assert_eq!(value.request.source_ref, 200);
    assert_eq!(value.request.evidence_refs, vec![400, 401]);
    assert_eq!(value.request.content_token, 110);
    assert_eq!(value.request.content_fingerprint, 1_010);
    assert_eq!(value.request.parent_event_id, 500);
    assert_eq!(value.request.created_at_ns, 1_000);
    assert_eq!(value.request.versions, versions(MODEL_BEFORE));
    assert_eq!(
        value.request.versions.schema_version,
        IDENTITY_LEDGER_SCHEMA_VERSION
    );
    assert!(value.request.understanding.is_none());

    // The interpretation event carries a numeric receipt, never prose.
    let first = events_for(&runtime, 10)
        .into_iter()
        .find(|event| event.event_type == IdentityEventType::InterpretationUpdated)
        .expect("interpretation event");
    let receipt = first.understanding.expect("numeric receipt");
    assert_eq!(receipt, self::receipt());
    assert_eq!(receipt.text_byte_length, 32);
    assert_eq!(receipt.text_fingerprint, 7_777);
    assert_eq!(receipt.input_snapshot_fingerprint, 8_888);
    assert_eq!(first.versions, versions(MODEL_BEFORE));
    assert_eq!(value.latest_event_seq, marks.reclaim_seq_10);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_2_borrowed_expectations_and_own_claims_stay_separate() {
    let (runtime, path, _) = scripted("q2");
    assert_eq!(
        record(&runtime, 50).current_status,
        IdentityValueStatus::ExternalExpectation
    );
    assert_eq!(
        record(&runtime, 10).current_status,
        IdentityValueStatus::StablyClaimed
    );
    assert_eq!(
        record(&runtime, 11).current_status,
        IdentityValueStatus::TentativelyAccepted
    );

    // Both live in the same ledger; the state, not a separate file, separates
    // "someone else's expectation" from "a claim of my own".
    assert_eq!(runtime.identity_registry().len(), 7);
    let statuses: Vec<IdentityValueStatus> = runtime
        .identity_registry()
        .values()
        .map(|value| value.current_status)
        .collect();
    assert!(statuses.contains(&IdentityValueStatus::ExternalExpectation));
    assert!(statuses.contains(&IdentityValueStatus::StablyClaimed));
    assert!(statuses.contains(&IdentityValueStatus::Withdrawn));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_3_a_claim_explains_why_with_receipt_reason_and_evidence() {
    let (runtime, path, marks) = scripted("q3");
    let claim = runtime
        .identity_registry()
        .event(marks.claim_seq_10)
        .expect("claim event")
        .clone();
    assert_eq!(claim.event_type, IdentityEventType::StablyClaimed);
    assert_eq!(claim.reason, IdentityReviewReason::NewEvidence);
    assert_eq!(claim.understanding, Some(receipt()));
    assert!(claim.support_refs.len() >= 2);
    assert!(!claim.counter_refs.is_empty());
    assert_eq!(claim.alternative_code, 5);
    assert!(claim.review_due_at_ns > claim.at_ns);

    // The four rejected attempts left no event and no state change behind.
    assert_eq!(events_for(&runtime, 11).len(), 2);
    assert_eq!(
        record(&runtime, 11).current_status,
        IdentityValueStatus::TentativelyAccepted
    );
    assert_eq!(
        record(&runtime, 11).current_scope,
        IdentityScopeCode::SandboxDomain
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_4_personal_experience_and_cultural_script_conflicts_are_recorded() {
    let (runtime, path, marks) = scripted("q4");
    let conflict = runtime
        .identity_registry()
        .conflict(marks.conflict_20)
        .expect("conflict")
        .clone();
    assert_eq!(
        conflict.kind,
        IdentityConflictKind::ExternalScriptVsPersonalExperience
    );
    assert_eq!(conflict.support_refs, vec![911]);
    assert_eq!(conflict.counter_refs, vec![912]);
    assert_eq!(
        conflict.resolution,
        Some(IdentityConflictResolution::RetainPlurality)
    );
    assert!(conflict.dissent_alive);
    assert!(conflict.opened_by_event_seq != 0);
    assert!(conflict.resolved_by_event_seq != 0);
    // A conflict never deletes itself and never changes the claim status.
    assert_eq!(runtime.identity_registry().conflicts().count(), 2);
    assert_eq!(
        record(&runtime, 20).current_status,
        IdentityValueStatus::TentativelyAccepted
    );
    assert_eq!(runtime.identity_registry().active_conflict_count(20), 0);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_5_dissent_survives_a_safety_hold() {
    let (runtime, path, marks) = scripted("q5");
    let hold = runtime
        .identity_registry()
        .conflict(marks.hold_30)
        .expect("safety hold")
        .clone();
    assert!(hold.safety_hold);
    assert!(hold.dissent_alive);
    assert_eq!(
        hold.resolution,
        Some(IdentityConflictResolution::SafetyHold)
    );
    assert_eq!(hold.counter_refs, vec![922]);
    // Action was limited; the opposing position and the claim status are intact.
    assert_eq!(
        record(&runtime, 30).current_status,
        IdentityValueStatus::TentativelyAccepted
    );
    assert!(!runtime.identity_registry().has_active_safety_hold(30));
    assert!(runtime
        .identity_registry()
        .value_conflicts(30)
        .any(|conflict| conflict.dissent_alive));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_6_a_value_can_exit_without_erasing_its_history() {
    let (runtime, path, marks) = scripted("q6");
    assert_eq!(
        record(&runtime, 40).current_status,
        IdentityValueStatus::Withdrawn
    );
    assert!(runtime
        .identity_registry()
        .current_values()
        .all(|value| value.request.value_token != 40));
    assert!(runtime
        .identity_registry()
        .values()
        .any(|value| value.request.value_token == 40));
    let events = events_for(&runtime, 40);
    assert_eq!(events.len(), 4);
    assert_eq!(events[3].seq, marks.withdrawn_40);
    assert_eq!(events[3].event_type, IdentityEventType::Withdrawn);
    assert_eq!(events[3].reason, IdentityReviewReason::CounterEvidence);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_7_the_narrative_chain_is_versioned_and_never_overwrites() {
    let (runtime, path, marks) = scripted("q7");
    let chain = runtime.identity_narratives();
    assert_eq!(chain.len(), 3);
    assert_eq!(chain.head_seq(), marks.narrative_v3);
    let v1 = chain.version(marks.narrative_v1).expect("v1").clone();
    let v2 = chain.version(marks.narrative_v2).expect("v2").clone();
    let v3 = chain.version(marks.narrative_v3).expect("v3").clone();
    assert_eq!(v1.parent_seq, 0);
    assert_eq!(v2.parent_seq, v1.seq);
    assert_eq!(v3.parent_seq, v2.seq);
    assert_eq!(v3.status, IdentityNarrativeStatus::RolledBack);
    assert_eq!(v3.rollback_to_seq, v1.seq);
    assert!(chain.is_superseded(v1.seq));
    assert!(chain.is_superseded(v2.seq));
    assert!(!chain.is_superseded(v3.seq));
    assert_eq!(chain.current_version().map(|row| row.seq), Some(v3.seq));
    // Nothing was overwritten: the superseded rows are still readable.
    assert_eq!(v1.content_token, 5_000);
    assert_eq!(v2.content_token, 5_002);
    assert_eq!(v1.value_refs[0].claim_event_seq, marks.claim_seq_10);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_8_scope_changes_only_through_a_review_event() {
    let (runtime, path, _) = scripted("q8");
    assert_eq!(
        record(&runtime, 20).current_scope,
        IdentityScopeCode::SandboxDomain
    );
    let review = events_for(&runtime, 20)
        .into_iter()
        .find(|event| event.event_type == IdentityEventType::Reviewed)
        .expect("scope review event");
    assert_eq!(review.reason, IdentityReviewReason::ContextSwitch);
    assert_eq!(review.from_status, review.to_status);
    // The rejected non-review scope change left the other value untouched.
    assert_eq!(
        record(&runtime, 11).current_scope,
        IdentityScopeCode::SandboxDomain
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_9_group_pressure_cannot_promote_an_expectation() {
    let (runtime, path, _) = scripted("q9");
    let value = record(&runtime, 50);
    assert_eq!(
        value.current_status,
        IdentityValueStatus::ExternalExpectation
    );
    assert_eq!(value.request.confidence_bp, 10_000);
    assert!(events_for(&runtime, 50).is_empty());
    // Time passing does not promote it either.
    assert_eq!(
        record(&runtime, 50).current_status,
        IdentityValueStatus::ExternalExpectation
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_10_a_rejected_write_leaves_memory_and_disk_unchanged() {
    let (mut runtime, path, _) = scripted("q10");
    let before_bytes = std::fs::read(&path).expect("file readable");
    let before_registry = runtime.identity_registry().snapshot();
    let before_events = runtime.identity_registry().event_count();

    let rejected = runtime.apply_identity_transition(IdentityTransitionRequest {
        value_token: 11,
        event_type: IdentityEventType::StablyClaimed,
        to_status: IdentityValueStatus::StablyClaimed,
        reason: IdentityReviewReason::NewEvidence,
        support_refs: vec![901, 902],
        counter_refs: Vec::new(),
        alternative_code: 5,
        review_due_at_ns: 5_000_000,
        confidence_bp: 6_000,
        parent_event_seq: record(&runtime, 11).latest_event_seq,
        rollback_to_seq: 0,
        scope: IdentityScopeCode::SandboxDomain,
        understanding: Some(receipt()),
        versions: versions(MODEL_BEFORE),
        at_ns: record(&runtime, 11).last_event_at_ns + 1_000,
    });
    assert_eq!(
        rejected.unwrap_err(),
        IdentityRegistryError::MissingEvidence
    );

    assert_eq!(runtime.identity_registry().snapshot(), before_registry);
    assert_eq!(runtime.identity_registry().event_count(), before_events);
    assert_eq!(std::fs::read(&path).expect("file readable"), before_bytes);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_11_model_migration_keeps_history_and_requires_recheck() {
    let (runtime, path, marks) = scripted("q11");
    let ledger = runtime.identity_migrations();
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger.row_count(), 2);
    let review = ledger.review(marks.review_seq).expect("review");
    assert_eq!(review.status, MigrationReviewStatus::Rechecked);
    assert_eq!(review.from_versions, versions(MODEL_BEFORE));
    assert_eq!(review.to_versions, versions(MODEL_AFTER));
    assert_eq!(review.affected_refs.len(), 1);
    assert_eq!(review.affected_refs[0].value_token, 10);
    assert_eq!(
        review.affected_refs[0].recheck_event_seq,
        marks.recheck_event_10
    );
    assert_eq!(
        review.affected_refs[0].resolved_status,
        IdentityValueStatus::StablyClaimed
    );
    assert!(review.opened_at_ns < review.resolved_at_ns);
    assert_eq!(review.rollback_narrative_seq, marks.narrative_v1);

    // The old claim, the forced recheck and the new claim are all still there.
    let events = events_for(&runtime, 10);
    assert!(events.iter().any(|event| event.seq == marks.claim_seq_10));
    assert!(events
        .iter()
        .any(|event| event.seq == marks.recheck_event_10
            && event.event_type == IdentityEventType::RecheckRequired));
    assert!(events.iter().any(|event| event.seq == marks.reclaim_seq_10
        && event.event_type == IdentityEventType::MigrationRechecked
        && event.versions.model_version == MODEL_AFTER));
    assert_eq!(
        record(&runtime, 10).current_status,
        IdentityValueStatus::StablyClaimed
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn question_12_new_material_can_still_be_learned_after_a_migration() {
    let (runtime, path, marks) = scripted("q12");
    let value = record(&runtime, 60);
    assert_eq!(value.current_status, IdentityValueStatus::StablyClaimed);
    assert_eq!(value.request.versions, versions(MODEL_AFTER));
    assert!(runtime
        .identity_registry()
        .current_values()
        .any(|row| row.request.value_token == 60));
    let claim = runtime
        .identity_registry()
        .event(marks.claim_seq_60)
        .expect("claim event");
    assert_eq!(claim.versions.model_version, MODEL_AFTER);
    assert_eq!(claim.understanding, Some(receipt()));
    // The current model port is still the old one, so nothing is used as a
    // stable decision hint yet.
    assert!(runtime
        .identity_decision_hint(IdentityScopeCode::SandboxDomain)
        .is_neutral());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_pending_migration_excludes_only_the_affected_claim_from_the_hint() {
    let path = temp_path("hint");
    let _ = std::fs::remove_file(&path);
    let mut runtime = runtime_at_with_model(&path, MODEL_AFTER);
    let sandbox = IdentityScopeCode::SandboxDomain;
    let mut script = Script::new(&mut runtime);
    script.claim_to_stable(
        10,
        IdentityValueKind::EvidenceIntegrity,
        sandbox,
        MODEL_AFTER,
    );
    script.claim_to_stable(11, IdentityValueKind::SafetyBound, sandbox, MODEL_AFTER);

    let before = script.runtime.identity_decision_hint(sandbox);
    assert!(before.active);
    assert_eq!(before.stable_count, 2);
    assert_eq!(before.value_tokens[0], 10);
    assert_eq!(before.value_tokens[1], 11);

    // Opening a review moves only value 10 out of the hint.
    let review = script.open_review(vec![10], vec![801], 0);
    let during = script.runtime.identity_decision_hint(sandbox);
    assert!(during.active);
    assert_eq!(during.stable_count, 1);
    assert_eq!(during.value_tokens[0], 11);
    assert_eq!(script.status(10), IdentityValueStatus::RecheckRequired);

    // Rechecking under the new model version keeps it out while the port is
    // still the old one: an un-rechecked-for-this-model claim is never a hint.
    script
        .apply(
            10,
            IdentityEventType::MigrationRechecked,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::ModelMigration,
            sandbox,
            MODEL_BEFORE,
            &[901, 902],
            &[903],
            5,
            1_000_000_000,
            true,
        )
        .expect("rechecked");
    let after = script.runtime.identity_decision_hint(sandbox);
    assert!(after.active);
    assert_eq!(after.stable_count, 1);
    assert_eq!(after.value_tokens[0], 11);
    assert_eq!(review.status, MigrationReviewStatus::Pending);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn two_runtimes_replaying_the_same_script_match_on_disk_and_in_memory() {
    let first_path = temp_path("replay-a");
    let second_path = temp_path("replay-b");
    for path in [&first_path, &second_path] {
        let _ = std::fs::remove_file(path);
    }

    let mut first = runtime_at(&first_path);
    let first_marks = run_script(&mut first);
    let mut second = runtime_at(&second_path);
    let second_marks = run_script(&mut second);

    // Same script, same marks.
    assert_eq!(first_marks.claim_seq_10, second_marks.claim_seq_10);
    assert_eq!(first_marks.review_seq, second_marks.review_seq);
    assert_eq!(first_marks.reclaim_seq_10, second_marks.reclaim_seq_10);
    assert_eq!(first_marks.claim_seq_60, second_marks.claim_seq_60);

    // Identity entries, events, conflicts, narratives and migration records.
    assert_eq!(
        first.identity_registry().snapshot(),
        second.identity_registry().snapshot()
    );
    assert_eq!(
        first.identity_narratives().snapshot(),
        second.identity_narratives().snapshot()
    );
    assert_eq!(
        first.identity_migrations().snapshot(),
        second.identity_migrations().snapshot()
    );

    // Read-only views, stats and audit numbers.
    for scope in [
        IdentityScopeCode::Unspecified,
        IdentityScopeCode::SandboxDomain,
        IdentityScopeCode::SocialContext,
    ] {
        assert_eq!(
            first.identity_decision_hint(scope),
            second.identity_decision_hint(scope)
        );
    }
    assert_eq!(first.stats(), second.stats());
    let first_audit: Vec<_> = first.audit().iter().copied().collect();
    let second_audit: Vec<_> = second.audit().iter().copied().collect();
    assert_eq!(first_audit, second_audit);

    // Persisted strings.
    let first_raw = std::fs::read_to_string(&first_path).expect("first file");
    let second_raw = std::fs::read_to_string(&second_path).expect("second file");
    assert_eq!(first_raw, second_raw);
    for prefix in ["IV,", "IE,", "IC,", "IN,", "IT,"] {
        assert!(
            first_raw.lines().any(|line| line.starts_with(prefix)),
            "missing {prefix} row"
        );
    }

    // A restart from the same file reproduces the same views.
    let restarted = runtime_at(&first_path);
    assert_eq!(
        restarted.identity_registry().snapshot(),
        first.identity_registry().snapshot()
    );
    assert_eq!(
        restarted.identity_narratives().snapshot(),
        first.identity_narratives().snapshot()
    );
    assert_eq!(
        restarted.identity_migrations().snapshot(),
        first.identity_migrations().snapshot()
    );

    let _ = std::fs::remove_file(&first_path);
    let _ = std::fs::remove_file(&second_path);
}

#[test]
fn a_restarted_runtime_can_continue_the_same_ledger() {
    let path = temp_path("continue");
    let _ = std::fs::remove_file(&path);
    let mut runtime = runtime_at(&path);
    let marks = run_script(&mut runtime);
    drop(runtime);

    let mut restarted = runtime_at(&path);
    let mut script = Script::new(&mut restarted);
    script.now = 5_000_000;
    let seq = script
        .apply(
            60,
            IdentityEventType::Reviewed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::ReviewDue,
            IdentityScopeCode::SandboxDomain,
            MODEL_AFTER,
            &[951],
            &[],
            0,
            1_000_000,
            false,
        )
        .expect("post-restart review")
        .seq;
    assert!(seq > marks.claim_seq_60);
    // One appended review event after the restart, nothing else moved.
    assert_eq!(
        restarted.identity_registry().event_count() as u64,
        marks.claim_seq_60 + 1
    );
    let _ = std::fs::remove_file(&path);
}
