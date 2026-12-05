pub mod action;
pub mod adapter;
pub mod attention;
pub mod audit;
pub mod bus;
pub mod clock;
pub mod cross_file;
pub mod decision;
pub mod drive;
pub mod endocrine;
pub mod event;
pub mod goal;
pub mod goal_store;
pub mod growth_registry;
pub mod identity_narrative;
pub mod identity_ownership;
pub mod identity_scope_jump;
pub mod l6_coordinator;
pub mod l6_model;
pub mod l6_outbound;
pub mod l6_proposal;
pub mod language_control;
pub mod language_interpreter;
pub mod language_session;
pub mod learning;
pub mod learning_store;
pub mod memory;
pub mod motivation;
pub mod neural;
pub mod other_model;
pub mod other_recovery;
pub mod port_contracts;
pub mod ports;
pub mod runtime;
pub mod sandbox;
pub mod scheduler;
pub mod self_model;
pub mod social_mirror;
pub mod somatic;
pub mod stable_provenance;
pub mod world_boundary;

pub use action::{
    decode_action_permission, decode_candidate_id, encode_action_permission, ActionCandidate,
    ActionGate, ActionGrant, ActionPermission, AuthorizationDenial, ACTION_PERMISSION_SHIFT,
};
pub use adapter::{
    validate_percept, AdapterCounters, AdapterError, AdapterPercept, AdapterPumpReport,
    AdapterReceipt, AdapterSlot, ExternalDenial, PerceptRejection, WorldAdapter,
    ADAPTER_PROTOCOL_VERSION,
};
pub use attention::{
    Appraisal, AttentionCandidate, AttentionConfig, AttentionDecision, AttentionDecisionKind,
    AttentionDisposition, AttentionManager, AttentionReason, AttentionSource, AttentionStats,
    EndocrineLoad, InteroceptiveLoad, ProgressWitness, DEFAULT_FOCUS_CAPACITY,
    DEFAULT_QUEUE_CAPACITY,
};
pub use audit::AuditRing;
pub use bus::{bounded_channel, PublishError, Publisher, Subscriber};
pub use clock::LogicalClock;
pub use cross_file::{evaluate_cross_file_watermarks, CrossFileWatermarkReport};
pub use decision::{
    ActionKind, ActionOption, Arbitration, ArbitrationPolicy, ClarificationRequest,
    ClarificationWait, DecisionContext, DecisionDisposition, DecisionEngine, DecisionOutcome,
    DecisionPolicy, DeniedCandidate, DeniedReason, ExplorationRecord, GoalContext,
    IdentityHintReason, IdentityValueHint, LedgerKind, Plan, PlanState, PlannedStep, StateEffect,
    ValueConflict, ValueLedgers, DEFAULT_EXPLORATION_RATE_BP, DEFAULT_EXPLORATION_SEED,
    DEFAULT_HIGH_AMBIGUITY_BP, DEFAULT_HIGH_CONSEQUENCE_BP, DEFAULT_MAX_DEPTH, DEFAULT_MAX_NODES,
    DEFAULT_MIN_EXECUTE_BP, DEFAULT_SWITCH_COST_BP, IDENTITY_CONSISTENCY_CAP_BP,
    IDENTITY_HINT_ALLOWED_KINDS, IDENTITY_HINT_SLOTS, IDENTITY_VALUE_CONSISTENCY_BP,
};
pub use drive::{DriveError, DriveKind, DriveState};
pub use endocrine::{
    EndocrineAdvanceReport, EndocrineBaselineSnapshot, EndocrineChannel, EndocrineSnapshot,
    EndocrineState, EndocrineTriggerReport,
};
pub use event::{
    is_outbound_derived_audit_kind, Event, Payload, KIND_ACTION_AUTHORIZATION, KIND_ACTION_OUTCOME,
    KIND_ADAPTER_ACTION, KIND_ADAPTER_FAULT, KIND_ADAPTER_PERCEPT, KIND_ATTENTION_DECISION,
    KIND_ATTENTION_SLEEP, KIND_AUDIT_FAULT, KIND_CLARIFICATION_REQUESTED, KIND_COMMITMENT_SWITCH,
    KIND_DECISION_DENIED, KIND_DECISION_MADE, KIND_DRIVE_CHANGED, KIND_ENDOCRINE_ADVANCED,
    KIND_ENDOCRINE_TRIGGERED, KIND_EXPLORATION, KIND_GOAL_PROPOSED, KIND_GOAL_RESTORED,
    KIND_GOAL_TRANSITION, KIND_LANGUAGE_CONTROL_DISPOSITION, KIND_LEARNING_CANDIDATE_DISPOSITION,
    KIND_LEARNING_UPDATED, KIND_MEMORY_CONSOLIDATED, KIND_MEMORY_PROMOTION_DISPOSITION,
    KIND_MEMORY_RECALLED, KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN,
    KIND_MOTIVATION_INTERRUPT, KIND_MOTIVATION_PRESSURE_RELEASED, KIND_NEURAL_AUTONOMIC_CHANGED,
    KIND_NEURAL_HANDLER_FAULT, KIND_NEURAL_MODE_BROADCAST, KIND_NEURAL_REFLEX,
    KIND_NEURAL_SALIENCE, KIND_OTHER_MODEL_QUERIED, KIND_OTHER_MODEL_UPDATED,
    KIND_OUTBOUND_PROMOTION_DISPOSITION, KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT,
    KIND_PLAN_SELECTED, KIND_PLAN_STEP, KIND_PLAN_TRUNCATED, KIND_PROGRESS_WITNESS,
    KIND_SANDBOX_EVENT, KIND_SELF_MIRROR_QUERIED, KIND_SELF_MIRROR_UPDATED,
    KIND_SELF_MODEL_QUERIED, KIND_SELF_MODEL_UPDATED, KIND_SOMATIC_CHANGED, KIND_VALUE_CONFLICT,
    KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_ACTION, MODULE_ATTENTION, MODULE_AUDIT,
    MODULE_BRAIN, MODULE_DECISION, MODULE_ENDOCRINE, MODULE_GOAL, MODULE_LANGUAGE, MODULE_LEARNING,
    MODULE_MEMORY, MODULE_MOTIVATION, MODULE_NEURAL, MODULE_OTHER, MODULE_SANDBOX, MODULE_SELF,
    MODULE_SOMATIC, MODULE_WORLD,
};
pub use goal::{
    Goal, GoalDraft, GoalError, GoalKind, GoalLedger, GoalLedgerSnapshot, GoalOrigin, GoalStatus,
    GoalTransition, GoalTransitionKind,
};
pub use goal_store::{FileGoalStore, GoalStorePort, InMemoryGoalStore};
pub use growth_registry::{
    CapabilityDomain, CapabilityRegistrationRequest, CapabilityStatus, ContextAuditClass,
    CorrectionChannel, CorrectionImpact, CorrectionStage, CorrectionTrigger, GrowthCapabilityEntry,
    GrowthCorrectionEvent, GrowthCorrectionProposalRequest, GrowthObservationRequest,
    GrowthObservationSample, GrowthRegistrationRecord, GrowthRegistry, GrowthRegistryError,
    ObservationResult, PlasticityProfile, PlasticityWindowState, ProvenanceVersionBundle,
    GROWTH_AUDIT_CLASS_COUNT, GROWTH_DOMAIN_COUNT, GROWTH_TRIGGER_COUNT, MAX_GROWTH_CAPABILITIES,
    MAX_GROWTH_EVIDENCE_REFS, MAX_GROWTH_OBSERVATION_SAMPLES, MIN_SLOW_VALIDATION_SAMPLES,
    MIN_SLOW_WINDOWED_SAMPLES,
};
pub use identity_narrative::{
    IdentityMigrationLedger, IdentityMigrationSnapshot, IdentityMigrationValueRef,
    IdentityNarrativeChain, IdentityNarrativeRequest, IdentityNarrativeSnapshot,
    IdentityNarrativeStatus, IdentityNarrativeValueRef, IdentityNarrativeVersion,
    MigrationReviewStatus, MigrationReviewStep, ModelMigrationResolveRequest, ModelMigrationReview,
    ModelMigrationReviewRequest, ModelMigrationReviewRow, IDENTITY_MIGRATION_REVIEW_STATUS_COUNT,
    IDENTITY_MIGRATION_REVIEW_STEP_COUNT, IDENTITY_NARRATIVE_STATUS_COUNT,
    MAX_IDENTITY_MIGRATION_RESULT_CODE, MAX_IDENTITY_MIGRATION_ROWS,
};
pub use identity_ownership::{
    IdentityConflict, IdentityConflictKind, IdentityConflictOpenRequest,
    IdentityConflictResolution, IdentityConflictResolveRequest, IdentityEventType,
    IdentityOwnershipEvent, IdentityOwnershipRegistry, IdentityOwnershipSnapshot,
    IdentityRegistryError, IdentityReviewReason, IdentityScopeCode, IdentityTransitionRequest,
    IdentityUnderstandingReceipt, IdentityValueKind, IdentityValueRecord,
    IdentityValueRegistrationRequest, IdentityValueStatus, IdentityVersionBundle,
    IDENTITY_CONFLICT_CODE_NONE, IDENTITY_CONFLICT_KIND_COUNT, IDENTITY_CONFLICT_RESOLUTION_COUNT,
    IDENTITY_EVENT_TYPE_COUNT, IDENTITY_LEDGER_SCHEMA_VERSION, IDENTITY_REVIEW_REASON_COUNT,
    IDENTITY_SCOPE_COUNT, IDENTITY_VALUE_KIND_COUNT, IDENTITY_VALUE_STATUS_COUNT,
    MAX_IDENTITY_ALTERNATIVE_CODE, MAX_IDENTITY_CONFLICTS, MAX_IDENTITY_DECISION_REFS,
    MAX_IDENTITY_EVENTS, MAX_IDENTITY_EVIDENCE_REFS, MAX_IDENTITY_FACT_REFS_PER_NARRATIVE,
    MAX_IDENTITY_MIGRATION_REVIEWS, MAX_IDENTITY_NARRATIVE_VERSIONS,
    MAX_IDENTITY_RECEIPT_TEXT_BYTES, MAX_IDENTITY_VALUES, MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE,
    MIN_IDENTITY_STABLE_SUPPORT_EVIDENCE,
};
pub use identity_scope_jump::{
    evaluate_identity_scope_jump, IdentityScopeJump, IDENTITY_SCOPE_JUMP_REASONS,
    IDENTITY_SCOPE_JUMP_REASON_SLOTS, IDENTITY_SCOPE_MIRROR_NOT_PERSISTED,
    IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED, IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED,
    IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED, IDENTITY_SCOPE_VALUES_SUPPRESSED,
};
pub use l6_coordinator::{
    L6CallBudget, L6CallDecision, L6CallReport, L6CircuitState, L6DegradationPosture,
    L6RuntimeCoordinator, L6RuntimeStats, L6_CIRCUIT_COOLDOWN_NS, L6_CIRCUIT_FAILURE_THRESHOLD,
    L6_LOGICAL_CALL_BUDGET_TICKS,
};
pub use l6_model::{
    L6ModelFaultReason, L6ModelHealth, L6ModelOutcome, L6ModelPort, L6ModelRequest,
    L6ModelResponse, L6ModelStatus, L6ReadOnlySnapshot, PlaceholderL6ModelPort,
    ScriptedL6ModelPort, L6_MODEL_VERSION_NOT_APPLICABLE, L6_PLACEHOLDER_MODEL_VERSION,
    L6_PROTOCOL_VERSION, L6_SNAPSHOT_SCHEMA_VERSION,
};
pub use l6_outbound::{
    L6OutboundAdmission, L6OutboundDisposition, L6OutboundHostHealth, L6OutboundLaneReport,
    L6OutboundLedger, L6OutboundModelPort, L6OutboundPingOutcome, L6OutboundRequest,
    L6OutboundResponse, L6OutboundResponseReport, L6OutboundSessionOutcome, L6OutboundStats,
    L6OutboundTerminalRecord, PlaceholderL6OutboundPort, ScriptedL6OutboundPort,
    L6_MAX_ENVELOPE_LINKS, L6_MAX_PENDING_REQUESTS, L6_MAX_TERMINAL_RECORDS,
    L6_OUTBOUND_DEFAULT_SESSION_NONCE, L6_OUTBOUND_PROTOCOL_VERSION, L6_OUTBOUND_WINDOW_TICKS,
};
pub use l6_proposal::{
    BoundedL6ProposalQueue, L6ExpiryReport, L6ProposalDisposition, L6ProposalDraft,
    L6ProposalEnvelope, L6ProposalError, L6ProposalKind, L6ProposalPayload, L6ProposalScope,
    L6ProposalSourceCategory, L6_ABSTAIN_ADAPTER_UNAVAILABLE, L6_ABSTAIN_BUDGET,
    L6_ABSTAIN_LOW_CONFIDENCE, L6_ABSTAIN_NO_EVIDENCE, L6_ABSTAIN_REASON_MAX, L6_MAX_CONFIDENCE_BP,
    L6_MAX_EVIDENCE_REFS, L6_MAX_PROPOSALS, L6_MAX_PROPOSAL_TTL_NS, L6_MAX_SIGNED_BP,
    L6_MAX_TERMINAL_AUDIT, L6_MIN_SIGNED_BP, L6_PROMPT_VERSION,
};
pub use language_control::{
    BoundedLanguageText, LanguageAuthorizationScope, LanguageControlDomain, LanguageControlRequest,
    LanguagePayloadClass, LanguageRequestReceipt, LanguageRequestStatus, LanguageSourceDomain,
    LanguageValidationError, LANGUAGE_CONTROL_PROMPT_VERSION, LANGUAGE_CONTROL_PROTOCOL_VERSION,
    LANGUAGE_CONTROL_SCHEMA_VERSION, LANGUAGE_MAX_TEXT_BYTES,
};
pub use language_interpreter::{
    L6LanguageInterpretRequest, L6LanguageInterpreter, LanguageAbstain, LanguageControlDecision,
    LanguageRejection, LanguageRejectionReason, LanguageStateRead,
    PlaceholderL6LanguageInterpreter, ScriptedL6LanguageInterpreter,
    LANGUAGE_CANDIDATE_CONFIDENCE_BP, LANGUAGE_CANDIDATE_RISK_BP,
    LANGUAGE_CONFIRMATION_CONFIDENCE_BP, LANGUAGE_CONFIRMATION_RISK_BP,
    LANGUAGE_DEFAULT_TARGET_VALUE, LANGUAGE_PLACEHOLDER_INTERPRETER_VERSION,
    LANGUAGE_QUESTION_AMBIGUOUS_INTENT, LANGUAGE_QUESTION_MISSING_EVIDENCE,
    LANGUAGE_QUESTION_PLAN_CONSTRAINTS, LANGUAGE_QUESTION_UNKNOWN_INTENT,
    LANGUAGE_SCRIPTED_INTERPRETER_VERSION,
};
pub use language_session::{
    LanguageAuditEntry, LanguageRuntimeSession, LanguageRuntimeStats, LanguageSessionDisposition,
    LanguageSessionError, LanguageSessionRecord, LanguageSubmissionReport, LANGUAGE_AUDIT_CAPACITY,
    LANGUAGE_DETAIL_CIRCUIT_OPEN, LANGUAGE_DETAIL_SESSION_CAPACITY, LANGUAGE_SESSION_CAPACITY,
};
pub use learning::{
    pack_key, LearningApplication, LearningEntryState, LearningError, LearningFallback,
    LearningFeedback, LearningHint, LearningLedger, LearningRateProfile, LearningSnapshot,
    LearningUpdate, DEFAULT_LEARNING_CAPACITY,
};
pub use learning_store::{
    FileLearningStore, InMemoryLearningStore, LearningCompactionHealth, LearningDisposition,
    LearningDispositionReason, LearningDispositionStatus, LearningJournalRow, LearningStorePort,
    COMPACT_JOURNAL_LINES, MAX_LEARNING_DISPOSITIONS, MAX_LEARNING_JOURNAL_LINES,
};
pub use memory::{
    MemoryHistory, MemoryKind, MemoryRecord, MemoryRestoreError, MemoryWriteError,
    MemoryWriteRequest, MAX_STRENGTH_BP,
};
pub use motivation::{
    MotivationEvidenceSnapshot, MotivationGoalRequest, MotivationGoalRevision,
    MotivationOutcomeRequest, MotivationPlanner, MotivationProposal, MotivationState,
    MotivationTrigger, MOTIVATION_REASON_ACTION_OUTCOME, MOTIVATION_REASON_DRIVE_PRESSURE,
    MOTIVATION_REASON_IDLE_EXPLORATION, MOTIVATION_REASON_MAINTENANCE_DEBT,
    MOTIVATION_REASON_WORLD_SIGNAL,
};
pub use neural::{
    AutonomicSnapshot, NeuralAutonomicBroadcast, NeuralDeliveryReport, NeuralFault,
    NeuralFaultReason, NeuralModeBroadcast, NeuralPlane, NeuralPlaneSnapshot, NeuralReflexDecision,
    NeuralReflexRequest, NeuralSalienceBroadcast, Neuromodulator, NeuromodulatorSnapshot,
    MAX_NEURAL_SUBSCRIBERS, NEURAL_AUTONOMIC_DECAY_STEP_BP, NEURAL_BASELINE_BP,
    NEURAL_MAILBOX_CAPACITY, NEURAL_MODE_DECAY_STEP_BP, NEURAL_MODULATOR_COUNT,
    NEURAL_REFLEX_ACTION_KIND_CODE, NEURAL_REFLEX_STATE, NEURAL_REFLEX_THREAT_THRESHOLD_BP,
    NEURAL_SALIENCE_THRESHOLD_BP,
};
pub use other_model::{
    OtherEvidenceLayer, OtherEvidenceRef, OtherHypothesisKind, OtherHypothesisRef,
    OtherHypothesisStatus, OtherIdentityRef, OtherModelSnapshot, OtherRelationshipRef,
    MAX_EVIDENCE_REFS_PER_OTHER, MAX_HYPOTHESES_PER_OTHER, MAX_OTHER_IDENTITIES,
    MAX_RECENT_EVIDENCE_REFS, OTHER_DECAY_PERIOD_NS, OTHER_DECAY_STEP_BP, OTHER_STALE_AFTER_NS,
};
pub use other_recovery::{
    evaluate_other_recovery, OtherRecoveryEntry, OtherRecoveryReport,
    OTHER_RECOVERY_COUNTER_IN_MEMORY_ONLY, OTHER_RECOVERY_DECAY_NOT_PERSISTED,
    OTHER_RECOVERY_EVIDENCE_ABOVE_CAP, OTHER_RECOVERY_IDENTITY_EVICTED_BY_CAP,
    OTHER_RECOVERY_REASONS, OTHER_RECOVERY_REASON_SLOTS, OTHER_RECOVERY_SUPPORT_ONLY,
    OTHER_RECOVERY_THREAT_NOT_PERSISTED,
};
pub use port_contracts::{
    all_port_contracts, ActionOutcome, ActionPort, AuditPort, EndocrinePort,
    InMemorySelfSocialPort, InMemoryWorldPort, MotivationPort, NeuralPort, NeuralSignal,
    PortContract, PortSideEffect, PortStatus, SelfSocialPort, SelfSocialQuery, SelfSocialSnapshot,
    SomaticPort, TimeScale,
};
pub use ports::{
    FaultMode, FaultingStore, FileMemoryStore, InMemoryStore, MaintenanceOutcome,
    MaintenanceResumeOutcome, MemoryStorePort, PortError,
};
pub use runtime::{
    GrowthEvidenceRef, GrowthRuntimeView, GROWTH_VIEW_LEARNING_REF, GROWTH_VIEW_OTHER_REF,
    GROWTH_VIEW_PROCEDURAL_MEMORY_REF, GROWTH_VIEW_PROVENANCE_REF, GROWTH_VIEW_SOCIAL_REF,
    MAX_GROWTH_VIEW_EVIDENCE_REFS,
};
pub use runtime::{
    MemoryPromotionReceipt, MemoryRollbackReceipt, MemoryTerminalReceipt, PendingLearningCandidate,
    Runtime, RuntimeGoalError, RuntimeMemoryPromotionError, RuntimeSnapshot, RuntimeStats,
    TickReport, WorldEventError, DEFAULT_GOAL_CAPACITY, DEFAULT_GOAL_HISTORY_CAPACITY,
    DEFAULT_PUMP_BATCH, OVERLOAD_HIGH_WATERMARK_PERCENT,
};
pub use sandbox::{
    DeterministicSandbox, SandboxError, SandboxEventKind, SandboxOutcome, SandboxZone,
    SandboxZoneKind, SANDBOX_ZONE_COUNT,
};
pub use scheduler::{LaneId, MultiRateScheduler};
pub use self_model::{
    SelfActionRef, SelfCapabilityRef, SelfExperienceRef, SelfModelSnapshot, SelfRevisionReason,
    SelfRevisionRecord,
};
pub use social_mirror::{
    MirrorBiasFlag, MirrorConflict, MirrorDisposition, MirrorFaultReason, MirrorPropositionRef,
    MirrorReasonCode, MirrorSourceGrade, MirrorSourceRef, MirrorTargetArea, SelfMirrorRef,
    SocialMirrorSnapshot, MIRROR_MAX_PROPOSITIONS, MIRROR_MAX_RECENT_REVISIONS,
    MIRROR_MAX_SOURCE_EVIDENCE_REFS, MIRROR_MIN_ACCEPT_CONFIDENCE_BP, MIRROR_MIN_ACCEPT_WEIGHT_BP,
};
pub use somatic::{
    SomaticField, SomaticRegulationSnapshot, SomaticSnapshot, SomaticState, SOMATIC_DAMAGE_STEP,
    SOMATIC_FATIGUE_ACTION_BASE, SOMATIC_FATIGUE_ACTION_CAP, SOMATIC_FATIGUE_ENERGY_NUMERATOR,
    SOMATIC_FATIGUE_GOAL_BLOCK, SOMATIC_FATIGUE_RECOVERY, SOMATIC_HIGH_RISK_THRESHOLD,
    SOMATIC_INTEGRITY_MAINTAIN_TRIGGER, SOMATIC_INTEGRITY_RISK_BLOCK,
    SOMATIC_MAINTENANCE_PRESSURE_STEP, SOMATIC_REPAIR_STEP, SOMATIC_SLEEP_PRESSURE_STEP,
    SOMATIC_SLEEP_TRIGGER,
};
pub use stable_provenance::{
    StableProvenanceDimensionReport, StableProvenanceHygieneReport,
    StableProvenanceLearningHygiene, StableProvenanceQueueHygiene,
};
pub use world_boundary::{
    decode_world_envelope, encode_world_payload, WorldAction, WorldActionReceipt, WorldBoundary,
    WorldEnvelopeMeta, WorldInput, WorldInputRequest, WorldObserverRole, WorldOutcome, WorldPort,
    WORLD_PROTOCOL_VERSION,
};

#[cfg(test)]
mod identity_acceptance_tests;
