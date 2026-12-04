//! Numeric, bounded identity value ownership contracts for M43.
//!
//! This module is an engineering ledger only. It stores value tokens, source
//! codes, numeric understanding receipts, evidence references, scope codes and
//! lifecycle status. It does not store prose, make personality claims, infer
//! subjective experience, grant decision authority, or expose a storage writer.

use std::collections::BTreeMap;

use crate::stable_provenance::StableProvenanceSource;

pub const IDENTITY_LEDGER_SCHEMA_VERSION: u16 = 1;
pub const MAX_IDENTITY_VALUES: usize = 32;
pub const MAX_IDENTITY_EVENTS: usize = 128;
pub const MAX_IDENTITY_CONFLICTS: usize = 32;
pub const MAX_IDENTITY_NARRATIVE_VERSIONS: usize = 32;
pub const MAX_IDENTITY_MIGRATION_REVIEWS: usize = 8;
pub const MAX_IDENTITY_EVIDENCE_REFS: usize = 8;
pub const MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE: usize = 8;
pub const MAX_IDENTITY_FACT_REFS_PER_NARRATIVE: usize = 8;
pub const MAX_IDENTITY_DECISION_REFS: usize = 4;
pub const MAX_IDENTITY_CONFIDENCE_BP: u16 = 10_000;
pub const MAX_IDENTITY_RECEIPT_TEXT_BYTES: usize = 4_096;
pub const IDENTITY_VALUE_KIND_COUNT: usize = 7;
pub const IDENTITY_VALUE_STATUS_COUNT: usize = 10;
pub const IDENTITY_SCOPE_COUNT: usize = 6;
pub const IDENTITY_EVENT_TYPE_COUNT: usize = 14;
pub const IDENTITY_CONFLICT_KIND_COUNT: usize = 6;
pub const IDENTITY_CONFLICT_RESOLUTION_COUNT: usize = 7;
pub const IDENTITY_REVIEW_REASON_COUNT: usize = 7;
pub const MIN_IDENTITY_STABLE_SUPPORT_EVIDENCE: usize = 2;
pub const MAX_IDENTITY_ALTERNATIVE_CODE: u16 = 1_024;
pub const IDENTITY_CONFLICT_CODE_NONE: u16 = u16::MAX;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityRegistryError {
    InvalidEntry = 0,
    DuplicateValue = 1,
    UnknownValue = 2,
    UnknownSequence = 3,
    InvalidTransition = 4,
    MissingEvidence = 5,
    MissingAlternative = 6,
    ActiveConflict = 7,
    ReviewDue = 8,
    Capacity = 9,
    InvalidScope = 10,
    InvalidNarrativeReference = 11,
    MigrationMismatch = 12,
    PersistenceFailed = 13,
    MissingUnderstanding = 14,
    MissingReviewCondition = 15,
    UnknownConflict = 16,
    ExitRequired = 17,
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityValueKind {
    GoalPriority = 0,
    EvidenceIntegrity = 1,
    SafetyBound = 2,
    ResourceBound = 3,
    CapabilityBound = 4,
    SocialCoordination = 5,
    SelfDescription = 6,
}

impl IdentityValueKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::GoalPriority,
            1 => Self::EvidenceIntegrity,
            2 => Self::SafetyBound,
            3 => Self::ResourceBound,
            4 => Self::CapabilityBound,
            5 => Self::SocialCoordination,
            6 => Self::SelfDescription,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityValueStatus {
    ExternalExpectation = 0,
    CandidateValue = 1,
    TentativelyAccepted = 2,
    StablyClaimed = 3,
    Held = 4,
    Countered = 5,
    Superseded = 6,
    Withdrawn = 7,
    RolledBack = 8,
    RecheckRequired = 9,
}

impl IdentityValueStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::ExternalExpectation,
            1 => Self::CandidateValue,
            2 => Self::TentativelyAccepted,
            3 => Self::StablyClaimed,
            4 => Self::Held,
            5 => Self::Countered,
            6 => Self::Superseded,
            7 => Self::Withdrawn,
            8 => Self::RolledBack,
            9 => Self::RecheckRequired,
            _ => return None,
        })
    }

    pub const fn allows_registration(self) -> bool {
        matches!(self, Self::ExternalExpectation | Self::CandidateValue)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityScopeCode {
    Unspecified = 0,
    CurrentTask = 1,
    ActiveGoal = 2,
    SandboxDomain = 3,
    SocialContext = 4,
    MaintenanceBoundary = 5,
}

impl IdentityScopeCode {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Unspecified,
            1 => Self::CurrentTask,
            2 => Self::ActiveGoal,
            3 => Self::SandboxDomain,
            4 => Self::SocialContext,
            5 => Self::MaintenanceBoundary,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityEventType {
    Registered = 0,
    InterpretationUpdated = 1,
    TentativelyAccepted = 2,
    StablyClaimed = 3,
    Countered = 4,
    ConflictOpened = 5,
    ConflictResolved = 6,
    Reviewed = 7,
    MigrationRechecked = 8,
    Superseded = 9,
    Withdrawn = 10,
    RolledBack = 11,
    Held = 12,
    RecheckRequired = 13,
}

impl IdentityEventType {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Registered,
            1 => Self::InterpretationUpdated,
            2 => Self::TentativelyAccepted,
            3 => Self::StablyClaimed,
            4 => Self::Countered,
            5 => Self::ConflictOpened,
            6 => Self::ConflictResolved,
            7 => Self::Reviewed,
            8 => Self::MigrationRechecked,
            9 => Self::Superseded,
            10 => Self::Withdrawn,
            11 => Self::RolledBack,
            12 => Self::Held,
            13 => Self::RecheckRequired,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityConflictKind {
    ExternalExpectationVsClaimedValue = 0,
    ExternalScriptVsPersonalExperience = 1,
    MutuallyExclusiveValues = 2,
    AlternativeInterpretation = 3,
    MigrationInconsistency = 4,
    SafetyHold = 5,
}

impl IdentityConflictKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::ExternalExpectationVsClaimedValue,
            1 => Self::ExternalScriptVsPersonalExperience,
            2 => Self::MutuallyExclusiveValues,
            3 => Self::AlternativeInterpretation,
            4 => Self::MigrationInconsistency,
            5 => Self::SafetyHold,
            _ => return None,
        })
    }

    pub const fn is_safety_hold(self) -> bool {
        matches!(self, Self::SafetyHold)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityConflictResolution {
    AcceptNewInterpretation = 0,
    ReviseScript = 1,
    LimitScope = 2,
    RetainPlurality = 3,
    WithdrawValue = 4,
    SafetyHold = 5,
    MaintainAfterReview = 6,
}

impl IdentityConflictResolution {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::AcceptNewInterpretation,
            1 => Self::ReviseScript,
            2 => Self::LimitScope,
            3 => Self::RetainPlurality,
            4 => Self::WithdrawValue,
            5 => Self::SafetyHold,
            6 => Self::MaintainAfterReview,
            _ => return None,
        })
    }

    /// Dissent stays on record unless the disposition itself changes or exits
    /// the claim. A safety hold or a retained plurality never erases dissent.
    pub const fn keeps_dissent_alive(self) -> bool {
        matches!(
            self,
            Self::LimitScope | Self::RetainPlurality | Self::SafetyHold | Self::MaintainAfterReview
        )
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityReviewReason {
    ReviewDue = 0,
    NewEvidence = 1,
    CounterEvidence = 2,
    ContextSwitch = 3,
    ModelMigration = 4,
    SafetyHold = 5,
    VersionRollback = 6,
}

impl IdentityReviewReason {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::ReviewDue,
            1 => Self::NewEvidence,
            2 => Self::CounterEvidence,
            3 => Self::ContextSwitch,
            4 => Self::ModelMigration,
            5 => Self::SafetyHold,
            6 => Self::VersionRollback,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdentityVersionBundle {
    pub schema_version: u16,
    pub protocol_version: u16,
    pub prompt_version: u16,
    pub model_version: u64,
    pub eval_set_version: u16,
    pub snapshot_fingerprint: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdentityUnderstandingReceipt {
    pub language_request_id: u64,
    pub text_byte_length: u32,
    pub text_fingerprint: u64,
    pub input_snapshot_fingerprint: u64,
    pub reason_code: u16,
    pub alternative_code: u16,
}

impl IdentityUnderstandingReceipt {
    fn validate(self) -> bool {
        self.text_fingerprint != 0
            && (self.text_byte_length as usize) <= MAX_IDENTITY_RECEIPT_TEXT_BYTES
            && (self.language_request_id != 0 || self.input_snapshot_fingerprint != 0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityValueRegistrationRequest {
    pub value_token: u32,
    pub content_token: u64,
    pub content_fingerprint: u64,
    pub kind: IdentityValueKind,
    pub initial_status: IdentityValueStatus,
    pub source: StableProvenanceSource,
    pub source_ref: u64,
    pub scope: IdentityScopeCode,
    pub scope_ref: u64,
    pub evidence_refs: Vec<u64>,
    pub understanding: Option<IdentityUnderstandingReceipt>,
    pub parent_event_id: u32,
    pub confidence_bp: u16,
    pub versions: IdentityVersionBundle,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityValueRecord {
    pub seq: u64,
    pub request: IdentityValueRegistrationRequest,
    pub current_status: IdentityValueStatus,
    pub current_scope: IdentityScopeCode,
    pub latest_event_seq: u64,
    pub last_event_at_ns: u64,
    pub interpretation_version: u16,
    pub interpretation_fingerprint: u64,
    pub review_due_at_ns: u64,
    pub rollback_to_seq: u64,
}

impl IdentityValueRecord {
    fn from_registration(seq: u64, request: IdentityValueRegistrationRequest) -> Self {
        let current_status = request.initial_status;
        let current_scope = request.scope;
        Self {
            seq,
            request,
            current_status,
            current_scope,
            latest_event_seq: 0,
            last_event_at_ns: 0,
            interpretation_version: 0,
            interpretation_fingerprint: 0,
            review_due_at_ns: 0,
            rollback_to_seq: 0,
        }
    }

    fn has_only_registration_state(&self) -> bool {
        self.current_scope == self.request.scope
            && self.latest_event_seq == 0
            && self.last_event_at_ns == 0
            && self.interpretation_version == 0
            && self.interpretation_fingerprint == 0
            && self.review_due_at_ns == 0
            && self.rollback_to_seq == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityOwnershipEvent {
    pub seq: u64,
    pub value_token: u32,
    pub event_type: IdentityEventType,
    pub from_status: IdentityValueStatus,
    pub to_status: IdentityValueStatus,
    pub reason: IdentityReviewReason,
    pub support_refs: Vec<u64>,
    pub counter_refs: Vec<u64>,
    pub alternative_code: u16,
    pub review_due_at_ns: u64,
    pub confidence_bp: u16,
    pub parent_event_seq: u64,
    pub rollback_to_seq: u64,
    pub scope: IdentityScopeCode,
    pub understanding: Option<IdentityUnderstandingReceipt>,
    pub versions: IdentityVersionBundle,
    pub conflict_seq: u64,
    pub conflict_code: u16,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityTransitionRequest {
    pub value_token: u32,
    pub event_type: IdentityEventType,
    pub to_status: IdentityValueStatus,
    pub reason: IdentityReviewReason,
    pub support_refs: Vec<u64>,
    pub counter_refs: Vec<u64>,
    pub alternative_code: u16,
    pub review_due_at_ns: u64,
    pub confidence_bp: u16,
    pub parent_event_seq: u64,
    pub rollback_to_seq: u64,
    pub scope: IdentityScopeCode,
    pub understanding: Option<IdentityUnderstandingReceipt>,
    pub versions: IdentityVersionBundle,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityConflictOpenRequest {
    pub value_token: u32,
    pub kind: IdentityConflictKind,
    pub reason: IdentityReviewReason,
    pub support_refs: Vec<u64>,
    pub counter_refs: Vec<u64>,
    pub versions: IdentityVersionBundle,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityConflictResolveRequest {
    pub conflict_seq: u64,
    pub resolution: IdentityConflictResolution,
    pub reason: IdentityReviewReason,
    pub support_refs: Vec<u64>,
    pub counter_refs: Vec<u64>,
    pub versions: IdentityVersionBundle,
    pub at_ns: u64,
}

/// Conflict state derived from the ownership event journal. Conflicts are never
/// deleted: resolution only appends, and `dissent_alive` records whether the
/// opposing position still stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityConflict {
    pub seq: u64,
    pub value_token: u32,
    pub kind: IdentityConflictKind,
    pub support_refs: Vec<u64>,
    pub counter_refs: Vec<u64>,
    pub safety_hold: bool,
    pub dissent_alive: bool,
    pub opened_at_ns: u64,
    pub opened_by_event_seq: u64,
    pub resolution: Option<IdentityConflictResolution>,
    pub resolved_at_ns: u64,
    pub resolved_by_event_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct IdentityOwnershipSnapshot {
    pub next_seq: u64,
    pub value_count: usize,
    pub values: Vec<IdentityValueRecord>,
    pub next_event_seq: u64,
    pub event_count: usize,
    pub events: Vec<IdentityOwnershipEvent>,
    pub next_conflict_seq: u64,
    pub conflict_count: usize,
    pub conflicts: Vec<IdentityConflict>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityOwnershipRegistry {
    next_seq: u64,
    values: BTreeMap<u32, IdentityValueRecord>,
    next_event_seq: u64,
    events: BTreeMap<u64, IdentityOwnershipEvent>,
    next_conflict_seq: u64,
    conflicts: BTreeMap<u64, IdentityConflict>,
}

impl Default for IdentityOwnershipRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityOwnershipRegistry {
    pub const fn new() -> Self {
        Self {
            next_seq: 1,
            values: BTreeMap::new(),
            next_event_seq: 1,
            events: BTreeMap::new(),
            next_conflict_seq: 1,
            conflicts: BTreeMap::new(),
        }
    }

    pub fn register_value(
        &mut self,
        request: IdentityValueRegistrationRequest,
    ) -> Result<IdentityValueRecord, IdentityRegistryError> {
        if self.values.len() >= MAX_IDENTITY_VALUES {
            return Err(IdentityRegistryError::Capacity);
        }
        validate_registration_request(&request)?;
        if self.values.contains_key(&request.value_token) {
            return Err(IdentityRegistryError::DuplicateValue);
        }

        let record = IdentityValueRecord::from_registration(self.next_seq, request);
        self.values
            .insert(record.request.value_token, record.clone());
        self.next_seq += 1;
        Ok(record)
    }

    pub fn value(&self, value_token: u32) -> Option<&IdentityValueRecord> {
        self.values.get(&value_token)
    }

    pub fn values(&self) -> impl Iterator<Item = &IdentityValueRecord> {
        self.values.values()
    }

    /// Current view: exited and rolled-back values stay in the audit chain but
    /// are excluded here.
    pub fn current_values(&self) -> impl Iterator<Item = &IdentityValueRecord> {
        self.values.values().filter(|record| {
            !matches!(
                record.current_status,
                IdentityValueStatus::Withdrawn | IdentityValueStatus::RolledBack
            )
        })
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    pub fn next_event_seq(&self) -> u64 {
        self.next_event_seq
    }

    pub fn next_conflict_seq(&self) -> u64 {
        self.next_conflict_seq
    }

    pub fn event(&self, seq: u64) -> Option<&IdentityOwnershipEvent> {
        self.events.get(&seq)
    }

    pub fn events(&self) -> impl Iterator<Item = &IdentityOwnershipEvent> {
        self.events.values()
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn conflict(&self, seq: u64) -> Option<&IdentityConflict> {
        self.conflicts.get(&seq)
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &IdentityConflict> {
        self.conflicts.values()
    }

    pub fn value_conflicts(&self, value_token: u32) -> impl Iterator<Item = &IdentityConflict> {
        self.conflicts
            .values()
            .filter(move |conflict| conflict.value_token == value_token)
    }

    pub fn active_conflict_count(&self, value_token: u32) -> usize {
        self.value_conflicts(value_token)
            .filter(|conflict| conflict.resolution.is_none())
            .count()
    }

    pub fn has_active_safety_hold(&self, value_token: u32) -> bool {
        self.value_conflicts(value_token)
            .any(|conflict| conflict.resolution.is_none() && conflict.safety_hold)
    }

    pub fn snapshot(&self) -> IdentityOwnershipSnapshot {
        IdentityOwnershipSnapshot {
            next_seq: self.next_seq,
            value_count: self.values.len(),
            values: self.values.values().cloned().collect(),
            next_event_seq: self.next_event_seq,
            event_count: self.events.len(),
            events: self.events.values().cloned().collect(),
            next_conflict_seq: self.next_conflict_seq,
            conflict_count: self.conflicts.len(),
            conflicts: self.conflicts.values().cloned().collect(),
        }
    }

    /// Appends one lifecycle transition. `seq` and `from_status` are assigned by
    /// the registry; every other field is validated before any state changes.
    /// Conflict events and registration rows cannot be forged through this entry
    /// point: they only come from `open_conflict`, `resolve_conflict` and
    /// `register_value`.
    pub fn apply_transition(
        &mut self,
        request: IdentityTransitionRequest,
    ) -> Result<IdentityOwnershipEvent, IdentityRegistryError> {
        if matches!(
            request.event_type,
            IdentityEventType::Registered
                | IdentityEventType::ConflictOpened
                | IdentityEventType::ConflictResolved
        ) {
            return Err(IdentityRegistryError::InvalidTransition);
        }
        let from_status = self
            .values
            .get(&request.value_token)
            .ok_or(IdentityRegistryError::UnknownValue)?
            .current_status;
        let event = IdentityOwnershipEvent {
            seq: self.next_event_seq,
            value_token: request.value_token,
            event_type: request.event_type,
            from_status,
            to_status: request.to_status,
            reason: request.reason,
            support_refs: request.support_refs,
            counter_refs: request.counter_refs,
            alternative_code: request.alternative_code,
            review_due_at_ns: request.review_due_at_ns,
            confidence_bp: request.confidence_bp,
            parent_event_seq: request.parent_event_seq,
            rollback_to_seq: request.rollback_to_seq,
            scope: request.scope,
            understanding: request.understanding,
            versions: request.versions,
            conflict_seq: 0,
            conflict_code: IDENTITY_CONFLICT_CODE_NONE,
            at_ns: request.at_ns,
        };
        self.apply_event(event.clone())?;
        Ok(event)
    }

    /// Records a conflict against one value. A conflict never changes the claim
    /// status; a safety hold only marks that action was limited while dissent
    /// stays alive.
    pub fn open_conflict(
        &mut self,
        request: IdentityConflictOpenRequest,
    ) -> Result<IdentityConflict, IdentityRegistryError> {
        let record = self
            .values
            .get(&request.value_token)
            .ok_or(IdentityRegistryError::UnknownValue)?;
        let from_status = record.current_status;
        let parent_event_seq = record.latest_event_seq;
        let scope = record.current_scope;
        let conflict_seq = self.next_conflict_seq;
        let event = IdentityOwnershipEvent {
            seq: self.next_event_seq,
            value_token: request.value_token,
            event_type: IdentityEventType::ConflictOpened,
            from_status,
            to_status: from_status,
            reason: request.reason,
            support_refs: request.support_refs,
            counter_refs: request.counter_refs,
            alternative_code: 0,
            review_due_at_ns: 0,
            confidence_bp: 0,
            parent_event_seq,
            rollback_to_seq: 0,
            scope,
            understanding: None,
            versions: request.versions,
            conflict_seq,
            conflict_code: request.kind.code(),
            at_ns: request.at_ns,
        };
        self.apply_event(event)?;
        self.conflicts
            .get(&conflict_seq)
            .cloned()
            .ok_or(IdentityRegistryError::UnknownConflict)
    }

    /// Disposes one conflict. Safety-hold conflicts can only be disposed with
    /// the safety-hold disposition, and that disposition never clears dissent.
    pub fn resolve_conflict(
        &mut self,
        request: IdentityConflictResolveRequest,
    ) -> Result<IdentityConflict, IdentityRegistryError> {
        let conflict = self
            .conflicts
            .get(&request.conflict_seq)
            .ok_or(IdentityRegistryError::UnknownConflict)?;
        let value_token = conflict.value_token;
        let record = self
            .values
            .get(&value_token)
            .ok_or(IdentityRegistryError::UnknownValue)?;
        let from_status = record.current_status;
        let parent_event_seq = record.latest_event_seq;
        let scope = record.current_scope;
        let event = IdentityOwnershipEvent {
            seq: self.next_event_seq,
            value_token,
            event_type: IdentityEventType::ConflictResolved,
            from_status,
            to_status: from_status,
            reason: request.reason,
            support_refs: request.support_refs,
            counter_refs: request.counter_refs,
            alternative_code: 0,
            review_due_at_ns: 0,
            confidence_bp: 0,
            parent_event_seq,
            rollback_to_seq: 0,
            scope,
            understanding: None,
            versions: request.versions,
            conflict_seq: request.conflict_seq,
            conflict_code: request.resolution.code(),
            at_ns: request.at_ns,
        };
        self.apply_event(event)?;
        self.conflicts
            .get(&request.conflict_seq)
            .cloned()
            .ok_or(IdentityRegistryError::UnknownConflict)
    }

    fn apply_event(&mut self, event: IdentityOwnershipEvent) -> Result<(), IdentityRegistryError> {
        if self.events.len() >= MAX_IDENTITY_EVENTS {
            return Err(IdentityRegistryError::Capacity);
        }
        if event.seq != self.next_event_seq {
            return Err(IdentityRegistryError::UnknownSequence);
        }
        let record = self
            .values
            .get(&event.value_token)
            .ok_or(IdentityRegistryError::UnknownValue)?;
        if event.from_status != record.current_status {
            return Err(IdentityRegistryError::InvalidTransition);
        }
        if event.at_ns == 0
            || event.at_ns < record.request.created_at_ns
            || event.at_ns < record.last_event_at_ns
        {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        if event.parent_event_seq != record.latest_event_seq {
            return Err(IdentityRegistryError::UnknownSequence);
        }
        if event.confidence_bp > MAX_IDENTITY_CONFIDENCE_BP
            || event.alternative_code > MAX_IDENTITY_ALTERNATIVE_CODE
            || event.versions.schema_version != IDENTITY_LEDGER_SCHEMA_VERSION
        {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        validate_ref_list(&event.support_refs)?;
        validate_ref_list(&event.counter_refs)?;
        if event
            .support_refs
            .iter()
            .any(|id| event.counter_refs.contains(id))
        {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        if let Some(receipt) = event.understanding {
            if !receipt.validate() {
                return Err(IdentityRegistryError::InvalidEntry);
            }
        }
        if !transition_allowed(event.event_type, record.current_status, event.to_status) {
            return Err(IdentityRegistryError::InvalidTransition);
        }
        if !reason_allowed(event.event_type, event.reason) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        let is_conflict_event = matches!(
            event.event_type,
            IdentityEventType::ConflictOpened | IdentityEventType::ConflictResolved
        );
        if is_conflict_event {
            if event.conflict_seq == 0 || event.conflict_code == IDENTITY_CONFLICT_CODE_NONE {
                return Err(IdentityRegistryError::InvalidEntry);
            }
        } else if event.conflict_seq != 0 || event.conflict_code != IDENTITY_CONFLICT_CODE_NONE {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        if event.event_type != IdentityEventType::RolledBack && event.rollback_to_seq != 0 {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        if event.event_type != IdentityEventType::Reviewed && event.scope != record.current_scope {
            return Err(IdentityRegistryError::InvalidScope);
        }
        let overdue = record.review_due_at_ns != 0 && event.at_ns >= record.review_due_at_ns;
        if overdue
            && !matches!(
                event.event_type,
                IdentityEventType::Reviewed
                    | IdentityEventType::Countered
                    | IdentityEventType::Held
                    | IdentityEventType::Withdrawn
                    | IdentityEventType::RolledBack
                    | IdentityEventType::ConflictOpened
                    | IdentityEventType::ConflictResolved
            )
        {
            return Err(IdentityRegistryError::ReviewDue);
        }

        let mut next_interpretation_version = record.interpretation_version;
        match event.event_type {
            IdentityEventType::Registered => return Err(IdentityRegistryError::InvalidTransition),
            IdentityEventType::InterpretationUpdated => {
                require_understanding(&event)?;
                require_support_refs(&event)?;
                next_interpretation_version = next_interpretation_version
                    .checked_add(1)
                    .ok_or(IdentityRegistryError::Capacity)?;
            }
            IdentityEventType::TentativelyAccepted => {
                require_understanding(&event)?;
                require_support_refs(&event)?;
                if event.alternative_code == 0 {
                    return Err(IdentityRegistryError::MissingAlternative);
                }
                require_review_condition(&event)?;
                self.ensure_exit_not_required(event.value_token)?;
            }
            IdentityEventType::StablyClaimed => {
                self.ensure_stable_claim_allowed(event.value_token)?;
                require_understanding(&event)?;
                require_stable_evidence(&event)?;
                if event.alternative_code == 0 {
                    return Err(IdentityRegistryError::MissingAlternative);
                }
                require_review_condition(&event)?;
            }
            IdentityEventType::MigrationRechecked => {
                if event.to_status == IdentityValueStatus::StablyClaimed {
                    self.ensure_stable_claim_allowed(event.value_token)?;
                    require_understanding(&event)?;
                    require_stable_evidence(&event)?;
                    if event.alternative_code == 0 {
                        return Err(IdentityRegistryError::MissingAlternative);
                    }
                    require_review_condition(&event)?;
                }
            }
            IdentityEventType::Countered => {
                if event.counter_refs.is_empty() {
                    return Err(IdentityRegistryError::MissingEvidence);
                }
            }
            IdentityEventType::RolledBack => {
                if record.latest_event_seq == 0 {
                    return Err(IdentityRegistryError::InvalidEntry);
                }
                if event.rollback_to_seq == 0 {
                    return Err(IdentityRegistryError::UnknownSequence);
                }
                let target = self
                    .events
                    .get(&event.rollback_to_seq)
                    .ok_or(IdentityRegistryError::UnknownSequence)?;
                if target.value_token != event.value_token
                    || event.rollback_to_seq >= record.latest_event_seq
                {
                    return Err(IdentityRegistryError::InvalidTransition);
                }
            }
            IdentityEventType::Reviewed => {
                if event.review_due_at_ns != 0 && event.review_due_at_ns <= event.at_ns {
                    return Err(IdentityRegistryError::MissingReviewCondition);
                }
                if overdue && event.review_due_at_ns == 0 {
                    return Err(IdentityRegistryError::MissingReviewCondition);
                }
            }
            IdentityEventType::ConflictOpened => {
                let kind = IdentityConflictKind::from_code(event.conflict_code)
                    .ok_or(IdentityRegistryError::InvalidEntry)?;
                if event.conflict_seq != self.next_conflict_seq {
                    return Err(IdentityRegistryError::UnknownSequence);
                }
                if self.conflicts.len() >= MAX_IDENTITY_CONFLICTS {
                    return Err(IdentityRegistryError::Capacity);
                }
                if event.support_refs.is_empty() || event.counter_refs.is_empty() {
                    return Err(IdentityRegistryError::MissingEvidence);
                }
                let conflict = IdentityConflict {
                    seq: event.conflict_seq,
                    value_token: event.value_token,
                    kind,
                    support_refs: event.support_refs.clone(),
                    counter_refs: event.counter_refs.clone(),
                    safety_hold: kind.is_safety_hold(),
                    dissent_alive: true,
                    opened_at_ns: event.at_ns,
                    opened_by_event_seq: event.seq,
                    resolution: None,
                    resolved_at_ns: 0,
                    resolved_by_event_seq: 0,
                };
                self.conflicts.insert(conflict.seq, conflict);
                self.next_conflict_seq += 1;
            }
            IdentityEventType::ConflictResolved => {
                let resolution = IdentityConflictResolution::from_code(event.conflict_code)
                    .ok_or(IdentityRegistryError::InvalidEntry)?;
                let conflict = self
                    .conflicts
                    .get(&event.conflict_seq)
                    .ok_or(IdentityRegistryError::UnknownConflict)?;
                if conflict.value_token != event.value_token {
                    return Err(IdentityRegistryError::InvalidEntry);
                }
                if conflict.resolution.is_some() {
                    return Err(IdentityRegistryError::InvalidTransition);
                }
                if event.at_ns < conflict.opened_at_ns {
                    return Err(IdentityRegistryError::InvalidEntry);
                }
                if conflict.safety_hold != (resolution == IdentityConflictResolution::SafetyHold) {
                    return Err(IdentityRegistryError::InvalidTransition);
                }
                if event.support_refs.is_empty() {
                    return Err(IdentityRegistryError::MissingEvidence);
                }
                let dissent_alive = resolution.keeps_dissent_alive();
                let conflict = self
                    .conflicts
                    .get_mut(&event.conflict_seq)
                    .ok_or(IdentityRegistryError::UnknownConflict)?;
                conflict.resolution = Some(resolution);
                conflict.dissent_alive = dissent_alive;
                conflict.resolved_at_ns = event.at_ns;
                conflict.resolved_by_event_seq = event.seq;
            }
            IdentityEventType::Held
            | IdentityEventType::Superseded
            | IdentityEventType::Withdrawn
            | IdentityEventType::RecheckRequired => {}
        }

        let record = self
            .values
            .get_mut(&event.value_token)
            .ok_or(IdentityRegistryError::UnknownValue)?;
        record.current_status = event.to_status;
        record.current_scope = event.scope;
        record.latest_event_seq = event.seq;
        record.last_event_at_ns = event.at_ns;
        record.interpretation_version = next_interpretation_version;
        if event.event_type == IdentityEventType::InterpretationUpdated {
            record.interpretation_fingerprint = event
                .understanding
                .map(|receipt| receipt.text_fingerprint)
                .unwrap_or(0);
        }
        if event.review_due_at_ns != 0 {
            record.review_due_at_ns = event.review_due_at_ns;
        }
        if event.rollback_to_seq != 0 {
            record.rollback_to_seq = event.rollback_to_seq;
        }
        self.events.insert(event.seq, event);
        self.next_event_seq += 1;
        Ok(())
    }

    fn ensure_exit_not_required(&self, value_token: u32) -> Result<(), IdentityRegistryError> {
        let exit_required = self
            .value_conflicts(value_token)
            .any(|conflict| conflict.resolution == Some(IdentityConflictResolution::WithdrawValue));
        if exit_required {
            return Err(IdentityRegistryError::ExitRequired);
        }
        Ok(())
    }

    fn ensure_stable_claim_allowed(&self, value_token: u32) -> Result<(), IdentityRegistryError> {
        self.ensure_exit_not_required(value_token)?;
        let blocked = self
            .value_conflicts(value_token)
            .any(|conflict| conflict.resolution.is_none() || conflict.dissent_alive);
        if blocked {
            return Err(IdentityRegistryError::ActiveConflict);
        }
        Ok(())
    }

    pub fn restore_registrations(
        records: Vec<IdentityValueRecord>,
    ) -> Result<Self, IdentityRegistryError> {
        let mut restored = Self::new();
        if records.len() > MAX_IDENTITY_VALUES {
            return Err(IdentityRegistryError::Capacity);
        }
        for expected_seq in 1..=records.len() as u64 {
            let index = (expected_seq - 1) as usize;
            let record = &records[index];
            if record.seq != expected_seq {
                return Err(IdentityRegistryError::UnknownSequence);
            }
            validate_registration_request(&record.request)?;
            if record.current_status != record.request.initial_status
                || !record.current_status.allows_registration()
            {
                return Err(IdentityRegistryError::InvalidTransition);
            }
            if !record.has_only_registration_state() {
                return Err(IdentityRegistryError::InvalidEntry);
            }
            if restored
                .values
                .insert(record.request.value_token, record.clone())
                .is_some()
            {
                return Err(IdentityRegistryError::DuplicateValue);
            }
            restored.next_seq = expected_seq + 1;
        }
        Ok(restored)
    }

    /// Registration rows in journal form: initial state only, so a replay can
    /// rebuild the current view from registration rows plus the event journal.
    pub fn registration_rows(&self) -> Vec<IdentityValueRecord> {
        self.values
            .values()
            .map(|record| {
                IdentityValueRecord::from_registration(record.seq, record.request.clone())
            })
            .collect()
    }

    /// Rebuilds the ledger from the registration rows and the ordered ownership
    /// event journal. Conflicts are derived from conflict events, so a replay
    /// cannot disagree with the journal.
    pub fn restore_journal(
        records: Vec<IdentityValueRecord>,
        events: Vec<IdentityOwnershipEvent>,
    ) -> Result<Self, IdentityRegistryError> {
        let mut restored = Self::restore_registrations(records)?;
        if events.len() > MAX_IDENTITY_EVENTS {
            return Err(IdentityRegistryError::Capacity);
        }
        for event in events {
            restored.apply_event(event)?;
        }
        Ok(restored)
    }
}

fn validate_ref_list(refs: &[u64]) -> Result<(), IdentityRegistryError> {
    if refs.len() > MAX_IDENTITY_EVIDENCE_REFS {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    let mut seen = Vec::with_capacity(refs.len());
    for evidence_id in refs {
        if *evidence_id == 0 || seen.contains(evidence_id) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(*evidence_id);
    }
    Ok(())
}

fn require_support_refs(event: &IdentityOwnershipEvent) -> Result<(), IdentityRegistryError> {
    if event.support_refs.is_empty() {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    Ok(())
}

fn require_stable_evidence(event: &IdentityOwnershipEvent) -> Result<(), IdentityRegistryError> {
    if event.support_refs.len() < MIN_IDENTITY_STABLE_SUPPORT_EVIDENCE
        || event.counter_refs.is_empty()
    {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    Ok(())
}

fn require_understanding(event: &IdentityOwnershipEvent) -> Result<(), IdentityRegistryError> {
    match event.understanding {
        Some(receipt) if receipt.validate() => Ok(()),
        _ => Err(IdentityRegistryError::MissingUnderstanding),
    }
}

fn require_review_condition(event: &IdentityOwnershipEvent) -> Result<(), IdentityRegistryError> {
    if event.review_due_at_ns == 0 || event.review_due_at_ns <= event.at_ns {
        return Err(IdentityRegistryError::MissingReviewCondition);
    }
    Ok(())
}

fn transition_allowed(
    event_type: IdentityEventType,
    from: IdentityValueStatus,
    to: IdentityValueStatus,
) -> bool {
    use IdentityEventType as Event;
    use IdentityValueStatus as Status;

    if matches!(from, Status::Withdrawn | Status::RolledBack) {
        return false;
    }
    match event_type {
        Event::Registered => false,
        Event::InterpretationUpdated => matches!(
            (from, to),
            (Status::ExternalExpectation, Status::CandidateValue)
                | (Status::CandidateValue, Status::CandidateValue)
                | (Status::TentativelyAccepted, Status::CandidateValue)
        ),
        Event::TentativelyAccepted => {
            matches!(
                from,
                Status::CandidateValue | Status::Held | Status::Countered
            ) && to == Status::TentativelyAccepted
        }
        Event::StablyClaimed => {
            matches!(
                from,
                Status::TentativelyAccepted | Status::Held | Status::Countered
            ) && to == Status::StablyClaimed
        }
        Event::Countered => {
            matches!(
                from,
                Status::CandidateValue
                    | Status::TentativelyAccepted
                    | Status::StablyClaimed
                    | Status::Held
                    | Status::RecheckRequired
            ) && to == Status::Countered
        }
        Event::Held => {
            matches!(
                from,
                Status::CandidateValue
                    | Status::TentativelyAccepted
                    | Status::StablyClaimed
                    | Status::Countered
                    | Status::RecheckRequired
            ) && to == Status::Held
        }
        Event::ConflictOpened | Event::ConflictResolved => from == to,
        Event::Reviewed => from == to && from != Status::ExternalExpectation,
        Event::MigrationRechecked => {
            from == Status::RecheckRequired
                && matches!(
                    to,
                    Status::StablyClaimed
                        | Status::Held
                        | Status::Countered
                        | Status::Withdrawn
                        | Status::RolledBack
                )
        }
        Event::RecheckRequired => {
            matches!(from, Status::StablyClaimed | Status::TentativelyAccepted)
                && to == Status::RecheckRequired
        }
        Event::Superseded => {
            matches!(
                from,
                Status::CandidateValue
                    | Status::TentativelyAccepted
                    | Status::StablyClaimed
                    | Status::Countered
                    | Status::Held
            ) && to == Status::Superseded
        }
        Event::Withdrawn => to == Status::Withdrawn,
        Event::RolledBack => to == Status::RolledBack,
    }
}

fn reason_allowed(event_type: IdentityEventType, reason: IdentityReviewReason) -> bool {
    use IdentityEventType as Event;
    use IdentityReviewReason as Reason;

    match event_type {
        Event::Registered => false,
        Event::InterpretationUpdated => {
            matches!(reason, Reason::NewEvidence | Reason::ContextSwitch)
        }
        Event::TentativelyAccepted | Event::StablyClaimed => matches!(
            reason,
            Reason::NewEvidence | Reason::ReviewDue | Reason::ContextSwitch
        ),
        Event::Countered => matches!(reason, Reason::CounterEvidence | Reason::NewEvidence),
        Event::Held => matches!(
            reason,
            Reason::ReviewDue
                | Reason::CounterEvidence
                | Reason::SafetyHold
                | Reason::ModelMigration
                | Reason::ContextSwitch
        ),
        Event::Superseded => matches!(
            reason,
            Reason::NewEvidence | Reason::ContextSwitch | Reason::VersionRollback
        ),
        Event::Withdrawn => true,
        Event::RolledBack => matches!(
            reason,
            Reason::VersionRollback
                | Reason::CounterEvidence
                | Reason::ModelMigration
                | Reason::SafetyHold
        ),
        Event::RecheckRequired | Event::MigrationRechecked => {
            matches!(reason, Reason::ModelMigration)
        }
        Event::Reviewed => matches!(
            reason,
            Reason::ReviewDue
                | Reason::NewEvidence
                | Reason::CounterEvidence
                | Reason::ContextSwitch
        ),
        Event::ConflictOpened => matches!(
            reason,
            Reason::CounterEvidence
                | Reason::SafetyHold
                | Reason::ContextSwitch
                | Reason::ModelMigration
                | Reason::NewEvidence
        ),
        Event::ConflictResolved => matches!(
            reason,
            Reason::CounterEvidence
                | Reason::SafetyHold
                | Reason::ContextSwitch
                | Reason::ModelMigration
                | Reason::NewEvidence
                | Reason::ReviewDue
                | Reason::VersionRollback
        ),
    }
}

fn validate_evidence_refs(evidence_refs: &[u64]) -> Result<(), IdentityRegistryError> {
    if evidence_refs.is_empty() || evidence_refs.len() > MAX_IDENTITY_EVIDENCE_REFS {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    let mut seen = Vec::with_capacity(evidence_refs.len());
    for evidence_id in evidence_refs {
        if *evidence_id == 0 || seen.contains(evidence_id) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(*evidence_id);
    }
    Ok(())
}

fn validate_registration_request(
    request: &IdentityValueRegistrationRequest,
) -> Result<(), IdentityRegistryError> {
    if request.value_token == 0
        || request.content_token == 0
        || request.content_fingerprint == 0
        || request.parent_event_id == 0
        || request.created_at_ns == 0
    {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    if request.expires_at_ns != 0 && request.expires_at_ns < request.created_at_ns {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    if request.confidence_bp > MAX_IDENTITY_CONFIDENCE_BP {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    if !request.initial_status.allows_registration() {
        return Err(IdentityRegistryError::InvalidTransition);
    }
    validate_evidence_refs(&request.evidence_refs)?;
    if let Some(understanding) = request.understanding {
        if !understanding.validate() {
            return Err(IdentityRegistryError::InvalidEntry);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_request() -> IdentityValueRegistrationRequest {
        IdentityValueRegistrationRequest {
            value_token: 10,
            content_token: 100,
            content_fingerprint: 1_000,
            kind: IdentityValueKind::EvidenceIntegrity,
            initial_status: IdentityValueStatus::ExternalExpectation,
            source: StableProvenanceSource::LanguageOtherMessage,
            source_ref: 200,
            scope: IdentityScopeCode::SocialContext,
            scope_ref: 300,
            evidence_refs: vec![400, 401],
            understanding: None,
            parent_event_id: 500,
            confidence_bp: 3_000,
            versions: IdentityVersionBundle {
                schema_version: IDENTITY_LEDGER_SCHEMA_VERSION,
                protocol_version: 1,
                prompt_version: 1,
                model_version: 7,
                eval_set_version: 1,
                snapshot_fingerprint: 9_000,
            },
            created_at_ns: 1_000,
            expires_at_ns: 2_000,
        }
    }

    #[test]
    fn empty_registry_has_no_values() {
        let registry = IdentityOwnershipRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
        assert_eq!(registry.next_seq(), 1);
        let snapshot = registry.snapshot();
        assert_eq!(snapshot.next_seq, 1);
        assert_eq!(snapshot.value_count, 0);
        assert!(snapshot.values.is_empty());
    }

    #[test]
    fn external_expectation_and_candidate_can_register_with_sequential_ids() {
        let mut registry = IdentityOwnershipRegistry::new();
        let first = registry
            .register_value(base_request())
            .expect("external expectation registered");
        assert_eq!(first.seq, 1);
        assert_eq!(
            first.current_status,
            IdentityValueStatus::ExternalExpectation
        );

        let mut candidate = base_request();
        candidate.value_token = 11;
        candidate.initial_status = IdentityValueStatus::CandidateValue;
        candidate.understanding = Some(IdentityUnderstandingReceipt {
            language_request_id: 1,
            text_byte_length: 32,
            text_fingerprint: 7_777,
            input_snapshot_fingerprint: 8_888,
            reason_code: 1,
            alternative_code: 2,
        });
        let second = registry
            .register_value(candidate)
            .expect("candidate registered");
        assert_eq!(second.seq, 2);
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.next_seq(), 3);
        assert!(registry.value(11).is_some());
    }

    #[test]
    fn invalid_required_fields_are_rejected() {
        let zero_fields = [
            (|request: &mut IdentityValueRegistrationRequest| request.value_token = 0),
            (|request: &mut IdentityValueRegistrationRequest| request.content_token = 0),
            (|request: &mut IdentityValueRegistrationRequest| request.content_fingerprint = 0),
            (|request: &mut IdentityValueRegistrationRequest| request.parent_event_id = 0),
            (|request: &mut IdentityValueRegistrationRequest| request.created_at_ns = 0),
        ];

        for mutate in zero_fields {
            let mut request = base_request();
            mutate(&mut request);
            assert_eq!(
                IdentityOwnershipRegistry::new()
                    .register_value(request)
                    .err(),
                Some(IdentityRegistryError::InvalidEntry)
            );
        }

        let mut expired = base_request();
        expired.expires_at_ns = 999;
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(expired)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut confidence = base_request();
        confidence.confidence_bp = MAX_IDENTITY_CONFIDENCE_BP + 1;
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(confidence)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );
    }

    #[test]
    fn evidence_refs_must_be_nonempty_unique_nonzero_and_bounded() {
        let mut empty = base_request();
        empty.evidence_refs.clear();
        assert_eq!(
            IdentityOwnershipRegistry::new().register_value(empty).err(),
            Some(IdentityRegistryError::MissingEvidence)
        );

        let mut zero = base_request();
        zero.evidence_refs = vec![0];
        assert_eq!(
            IdentityOwnershipRegistry::new().register_value(zero).err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut duplicate = base_request();
        duplicate.evidence_refs = vec![1, 1];
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(duplicate)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut too_many = base_request();
        too_many.evidence_refs = (1..=9).collect();
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(too_many)
                .err(),
            Some(IdentityRegistryError::MissingEvidence)
        );
    }

    #[test]
    fn understanding_receipt_is_numeric_and_bounded() {
        let mut bad_fingerprint = base_request();
        bad_fingerprint.understanding = Some(IdentityUnderstandingReceipt {
            language_request_id: 1,
            text_byte_length: 10,
            text_fingerprint: 0,
            input_snapshot_fingerprint: 2,
            reason_code: 0,
            alternative_code: 0,
        });
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(bad_fingerprint)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut too_large = base_request();
        too_large.understanding = Some(IdentityUnderstandingReceipt {
            language_request_id: 1,
            text_byte_length: (MAX_IDENTITY_RECEIPT_TEXT_BYTES + 1) as u32,
            text_fingerprint: 1,
            input_snapshot_fingerprint: 2,
            reason_code: 0,
            alternative_code: 0,
        });
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(too_large)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );
    }

    #[test]
    fn stable_claim_cannot_be_the_initial_registration_state() {
        let mut request = base_request();
        request.initial_status = IdentityValueStatus::StablyClaimed;
        assert_eq!(
            IdentityOwnershipRegistry::new()
                .register_value(request)
                .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn duplicate_value_tokens_and_capacity_are_rejected() {
        let mut registry = IdentityOwnershipRegistry::new();
        registry.register_value(base_request()).unwrap();
        assert_eq!(
            registry.register_value(base_request()).err(),
            Some(IdentityRegistryError::DuplicateValue)
        );

        let mut full = IdentityOwnershipRegistry::new();
        for value_token in 1..=MAX_IDENTITY_VALUES as u32 {
            let mut request = base_request();
            request.value_token = value_token;
            request.evidence_refs = vec![u64::from(value_token) + 1_000];
            full.register_value(request).unwrap();
        }
        let mut overflow = base_request();
        overflow.value_token = (MAX_IDENTITY_VALUES + 1) as u32;
        assert_eq!(
            full.register_value(overflow).err(),
            Some(IdentityRegistryError::Capacity)
        );
    }

    #[test]
    fn restore_rebuilds_strict_registration_journal() {
        let mut registry = IdentityOwnershipRegistry::new();
        registry.register_value(base_request()).unwrap();
        let mut second_request = base_request();
        second_request.value_token = 11;
        second_request.evidence_refs = vec![501];
        registry.register_value(second_request).unwrap();
        let records = registry.snapshot().values;

        let restored = IdentityOwnershipRegistry::restore_registrations(records.clone())
            .expect("journal restored");
        assert_eq!(restored.snapshot(), registry.snapshot());

        let mut bad_seq = records.clone();
        bad_seq[1].seq = 3;
        assert_eq!(
            IdentityOwnershipRegistry::restore_registrations(bad_seq).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut duplicate_token = records.clone();
        duplicate_token[1].request.value_token = duplicate_token[0].request.value_token;
        assert_eq!(
            IdentityOwnershipRegistry::restore_registrations(duplicate_token).err(),
            Some(IdentityRegistryError::DuplicateValue)
        );

        let mut invalid_status = records;
        invalid_status[0].current_status = IdentityValueStatus::StablyClaimed;
        assert_eq!(
            IdentityOwnershipRegistry::restore_registrations(invalid_status).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn closed_code_round_trips_cover_declared_counts() {
        for code in 0..IDENTITY_VALUE_KIND_COUNT as u16 {
            assert_eq!(IdentityValueKind::from_code(code).unwrap().code(), code);
        }
        for code in 0..IDENTITY_VALUE_STATUS_COUNT as u16 {
            assert_eq!(IdentityValueStatus::from_code(code).unwrap().code(), code);
        }
        for code in 0..IDENTITY_SCOPE_COUNT as u16 {
            assert_eq!(IdentityScopeCode::from_code(code).unwrap().code(), code);
        }
        for code in 0..IDENTITY_EVENT_TYPE_COUNT as u16 {
            assert_eq!(IdentityEventType::from_code(code).unwrap().code(), code);
        }
        assert!(IdentityValueKind::from_code(IDENTITY_VALUE_KIND_COUNT as u16).is_none());
        assert!(IdentityValueStatus::from_code(IDENTITY_VALUE_STATUS_COUNT as u16).is_none());
    }

    fn base_versions() -> IdentityVersionBundle {
        IdentityVersionBundle {
            schema_version: IDENTITY_LEDGER_SCHEMA_VERSION,
            protocol_version: 1,
            prompt_version: 1,
            model_version: 7,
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

    fn transition_request(
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
    ) -> IdentityTransitionRequest {
        IdentityTransitionRequest {
            value_token: 10,
            event_type,
            to_status,
            reason: IdentityReviewReason::NewEvidence,
            support_refs: vec![901, 902],
            counter_refs: vec![903],
            alternative_code: 5,
            review_due_at_ns: 9_000,
            confidence_bp: 6_000,
            parent_event_seq: 0,
            rollback_to_seq: 0,
            scope: IdentityScopeCode::SocialContext,
            understanding: Some(receipt()),
            versions: base_versions(),
            at_ns: 1_500,
        }
    }

    fn registry_with_expectation() -> IdentityOwnershipRegistry {
        let mut registry = IdentityOwnershipRegistry::new();
        registry
            .register_value(base_request())
            .expect("external expectation registered");
        registry
    }

    fn request_at(
        registry: &IdentityOwnershipRegistry,
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
        at_ns: u64,
    ) -> IdentityTransitionRequest {
        let mut request = transition_request(event_type, to_status);
        request.parent_event_seq = registry.value(10).expect("value").latest_event_seq;
        request.at_ns = at_ns;
        request
    }

    fn apply(
        registry: &mut IdentityOwnershipRegistry,
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
        at_ns: u64,
    ) -> Result<IdentityOwnershipEvent, IdentityRegistryError> {
        let request = request_at(registry, event_type, to_status, at_ns);
        registry.apply_transition(request)
    }

    fn to_candidate(registry: &mut IdentityOwnershipRegistry) {
        apply(
            registry,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
            1_500,
        )
        .expect("candidate value");
    }

    fn to_tentative(registry: &mut IdentityOwnershipRegistry) {
        to_candidate(registry);
        apply(
            registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        )
        .expect("tentatively accepted");
    }

    fn to_stable(registry: &mut IdentityOwnershipRegistry) {
        to_tentative(registry);
        apply(
            registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        )
        .expect("stably claimed");
    }

    fn conflict_request(kind: IdentityConflictKind, at_ns: u64) -> IdentityConflictOpenRequest {
        IdentityConflictOpenRequest {
            value_token: 10,
            kind,
            reason: if kind.is_safety_hold() {
                IdentityReviewReason::SafetyHold
            } else {
                IdentityReviewReason::CounterEvidence
            },
            support_refs: vec![701],
            counter_refs: vec![702],
            versions: base_versions(),
            at_ns,
        }
    }

    fn resolve_request(
        conflict_seq: u64,
        resolution: IdentityConflictResolution,
        at_ns: u64,
    ) -> IdentityConflictResolveRequest {
        IdentityConflictResolveRequest {
            conflict_seq,
            resolution,
            reason: IdentityReviewReason::CounterEvidence,
            support_refs: vec![801],
            counter_refs: Vec::new(),
            versions: base_versions(),
            at_ns,
        }
    }

    #[test]
    fn interpretation_update_promotes_expectation_to_candidate_with_receipt() {
        let mut registry = registry_with_expectation();
        let event = apply(
            &mut registry,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
            1_500,
        )
        .expect("candidate value");
        assert_eq!(event.seq, 1);
        assert_eq!(event.from_status, IdentityValueStatus::ExternalExpectation);
        assert_eq!(event.to_status, IdentityValueStatus::CandidateValue);

        let record = registry.value(10).expect("value");
        assert_eq!(record.current_status, IdentityValueStatus::CandidateValue);
        assert_eq!(record.interpretation_version, 1);
        assert_eq!(record.interpretation_fingerprint, 7_777);
        assert_eq!(record.latest_event_seq, 1);

        let mut missing_receipt = request_at(
            &registry,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
            1_600,
        );
        missing_receipt.understanding = None;
        assert_eq!(
            registry.apply_transition(missing_receipt).err(),
            Some(IdentityRegistryError::MissingUnderstanding)
        );

        let mut bad_parent = request_at(
            &registry,
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
            1_600,
        );
        bad_parent.parent_event_seq = 7;
        assert_eq!(
            registry.apply_transition(bad_parent).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );
        assert_eq!(registry.event_count(), 1);
    }

    #[test]
    fn tentative_acceptance_requires_receipt_alternative_and_review_condition() {
        let mut registry = registry_with_expectation();
        to_candidate(&mut registry);

        let mut no_receipt = request_at(
            &registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        );
        no_receipt.understanding = None;
        assert_eq!(
            registry.apply_transition(no_receipt).err(),
            Some(IdentityRegistryError::MissingUnderstanding)
        );

        let mut no_alternative = request_at(
            &registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        );
        no_alternative.alternative_code = 0;
        assert_eq!(
            registry.apply_transition(no_alternative).err(),
            Some(IdentityRegistryError::MissingAlternative)
        );

        let mut no_review = request_at(
            &registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        );
        no_review.review_due_at_ns = 0;
        assert_eq!(
            registry.apply_transition(no_review).err(),
            Some(IdentityRegistryError::MissingReviewCondition)
        );

        let mut past_review = request_at(
            &registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        );
        past_review.review_due_at_ns = 1_500;
        assert_eq!(
            registry.apply_transition(past_review).err(),
            Some(IdentityRegistryError::MissingReviewCondition)
        );

        let mut no_support = request_at(
            &registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        );
        no_support.support_refs.clear();
        assert_eq!(
            registry.apply_transition(no_support).err(),
            Some(IdentityRegistryError::MissingEvidence)
        );

        apply(
            &mut registry,
            IdentityEventType::TentativelyAccepted,
            IdentityValueStatus::TentativelyAccepted,
            2_000,
        )
        .expect("tentatively accepted");
        let record = registry.value(10).expect("value");
        assert_eq!(
            record.current_status,
            IdentityValueStatus::TentativelyAccepted
        );
        assert_eq!(record.review_due_at_ns, 9_000);
    }

    #[test]
    fn illegal_status_jumps_are_rejected() {
        let mut registry = registry_with_expectation();
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                1_500
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::TentativelyAccepted,
                IdentityValueStatus::TentativelyAccepted,
                1_500
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let forged_registration = request_at(
            &registry,
            IdentityEventType::Registered,
            IdentityValueStatus::CandidateValue,
            1_500,
        );
        assert_eq!(
            registry.apply_transition(forged_registration).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        let forged_conflict = request_at(
            &registry,
            IdentityEventType::ConflictOpened,
            IdentityValueStatus::ExternalExpectation,
            1_500,
        );
        assert_eq!(
            registry.apply_transition(forged_conflict).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let mut candidate_registry = registry_with_expectation();
        to_candidate(&mut candidate_registry);
        assert_eq!(
            apply(
                &mut candidate_registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                2_000
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(candidate_registry.event_count(), 1);
    }

    #[test]
    fn stable_claim_requires_two_support_refs_counter_refs_and_alternative() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);

        let mut one_support = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        );
        one_support.support_refs = vec![901];
        assert_eq!(
            registry.apply_transition(one_support).err(),
            Some(IdentityRegistryError::MissingEvidence)
        );

        let mut no_counter = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        );
        no_counter.counter_refs.clear();
        assert_eq!(
            registry.apply_transition(no_counter).err(),
            Some(IdentityRegistryError::MissingEvidence)
        );

        let mut no_alternative = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        );
        no_alternative.alternative_code = 0;
        assert_eq!(
            registry.apply_transition(no_alternative).err(),
            Some(IdentityRegistryError::MissingAlternative)
        );

        let mut no_receipt = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        );
        no_receipt.understanding = None;
        assert_eq!(
            registry.apply_transition(no_receipt).err(),
            Some(IdentityRegistryError::MissingUnderstanding)
        );

        let mut no_review = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        );
        no_review.review_due_at_ns = 0;
        assert_eq!(
            registry.apply_transition(no_review).err(),
            Some(IdentityRegistryError::MissingReviewCondition)
        );

        let event = apply(
            &mut registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        )
        .expect("stably claimed");
        assert_eq!(
            event.support_refs.len(),
            MIN_IDENTITY_STABLE_SUPPORT_EVIDENCE
        );
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::StablyClaimed
        );
    }

    #[test]
    fn active_conflict_blocks_stable_claim_until_dissent_is_disposed() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        let conflict = registry
            .open_conflict(conflict_request(
                IdentityConflictKind::AlternativeInterpretation,
                2_100,
            ))
            .expect("conflict opened");
        assert_eq!(conflict.seq, 1);
        assert!(conflict.resolution.is_none());
        assert!(conflict.dissent_alive);
        assert_eq!(registry.active_conflict_count(10), 1);
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                2_500
            )
            .err(),
            Some(IdentityRegistryError::ActiveConflict)
        );

        let retained = registry
            .resolve_conflict(resolve_request(
                1,
                IdentityConflictResolution::RetainPlurality,
                2_200,
            ))
            .expect("plurality retained");
        assert_eq!(
            retained.resolution,
            Some(IdentityConflictResolution::RetainPlurality)
        );
        assert!(retained.dissent_alive);
        assert_eq!(registry.active_conflict_count(10), 0);
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                2_500
            )
            .err(),
            Some(IdentityRegistryError::ActiveConflict)
        );

        let mut second = registry_with_expectation();
        to_tentative(&mut second);
        second
            .open_conflict(conflict_request(
                IdentityConflictKind::ExternalScriptVsPersonalExperience,
                2_100,
            ))
            .expect("conflict opened");
        let disposed = second
            .resolve_conflict(resolve_request(
                1,
                IdentityConflictResolution::AcceptNewInterpretation,
                2_200,
            ))
            .expect("new interpretation accepted");
        assert!(!disposed.dissent_alive);
        apply(
            &mut second,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            2_500,
        )
        .expect("stable claim after disposition");
        assert_eq!(
            second.value(10).expect("value").current_status,
            IdentityValueStatus::StablyClaimed
        );
    }

    #[test]
    fn safety_hold_limits_action_without_clearing_dissent() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        let hold = registry
            .open_conflict(conflict_request(IdentityConflictKind::SafetyHold, 2_100))
            .expect("safety hold recorded");
        assert!(hold.safety_hold);
        assert!(hold.dissent_alive);
        assert!(registry.has_active_safety_hold(10));
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::TentativelyAccepted
        );

        assert_eq!(
            registry
                .resolve_conflict(resolve_request(
                    1,
                    IdentityConflictResolution::AcceptNewInterpretation,
                    2_200
                ))
                .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let resolved = registry
            .resolve_conflict(resolve_request(
                1,
                IdentityConflictResolution::SafetyHold,
                2_200,
            ))
            .expect("safety hold disposition");
        assert_eq!(
            resolved.resolution,
            Some(IdentityConflictResolution::SafetyHold)
        );
        assert!(resolved.dissent_alive);
        assert!(!registry.has_active_safety_hold(10));
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::TentativelyAccepted
        );
        assert_eq!(registry.conflicts().count(), 1);
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                2_500
            )
            .err(),
            Some(IdentityRegistryError::ActiveConflict)
        );
    }

    #[test]
    fn review_due_blocks_advancement_until_review_renews() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                9_500
            )
            .err(),
            Some(IdentityRegistryError::ReviewDue)
        );

        let mut renew_without_condition = request_at(
            &registry,
            IdentityEventType::Reviewed,
            IdentityValueStatus::TentativelyAccepted,
            9_600,
        );
        renew_without_condition.review_due_at_ns = 0;
        assert_eq!(
            registry.apply_transition(renew_without_condition).err(),
            Some(IdentityRegistryError::MissingReviewCondition)
        );

        let mut renew = request_at(
            &registry,
            IdentityEventType::Reviewed,
            IdentityValueStatus::TentativelyAccepted,
            9_600,
        );
        renew.review_due_at_ns = 20_000;
        registry.apply_transition(renew).expect("review renewed");
        assert_eq!(registry.value(10).expect("value").review_due_at_ns, 20_000);

        let mut claim = request_at(
            &registry,
            IdentityEventType::StablyClaimed,
            IdentityValueStatus::StablyClaimed,
            10_000,
        );
        claim.review_due_at_ns = 30_000;
        registry
            .apply_transition(claim)
            .expect("stable claim after review");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::StablyClaimed
        );
    }

    #[test]
    fn withdrawal_keeps_history_and_excludes_current_view() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        let event = apply(
            &mut registry,
            IdentityEventType::Withdrawn,
            IdentityValueStatus::Withdrawn,
            3_000,
        )
        .expect("withdrawn");
        assert_eq!(event.to_status, IdentityValueStatus::Withdrawn);
        assert_eq!(registry.values().count(), 1);
        assert_eq!(registry.current_values().count(), 0);
        assert!(registry.value(10).is_some());
        assert_eq!(registry.event_count(), 3);

        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::Reviewed,
                IdentityValueStatus::Withdrawn,
                3_100
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(
            registry
                .open_conflict(conflict_request(
                    IdentityConflictKind::AlternativeInterpretation,
                    3_100
                ))
                .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(registry.event_count(), 3);
    }

    #[test]
    fn rollback_requires_earlier_event_of_same_value_and_appends_history() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        let mut hold = request_at(
            &registry,
            IdentityEventType::Held,
            IdentityValueStatus::Held,
            2_500,
        );
        hold.reason = IdentityReviewReason::ReviewDue;
        registry.apply_transition(hold).expect("held");

        let mut rollback = request_at(
            &registry,
            IdentityEventType::RolledBack,
            IdentityValueStatus::RolledBack,
            3_000,
        );
        rollback.reason = IdentityReviewReason::VersionRollback;
        rollback.rollback_to_seq = 1;
        let event = registry.apply_transition(rollback).expect("rolled back");
        assert_eq!(event.rollback_to_seq, 1);
        let record = registry.value(10).expect("value");
        assert_eq!(record.current_status, IdentityValueStatus::RolledBack);
        assert_eq!(record.rollback_to_seq, 1);
        assert_eq!(registry.event_count(), 4);
        assert_eq!(registry.current_values().count(), 0);

        let mut second = registry_with_expectation();
        to_tentative(&mut second);

        let mut no_target = request_at(
            &second,
            IdentityEventType::RolledBack,
            IdentityValueStatus::RolledBack,
            3_000,
        );
        no_target.reason = IdentityReviewReason::VersionRollback;
        assert_eq!(
            second.apply_transition(no_target).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut unknown_target = request_at(
            &second,
            IdentityEventType::RolledBack,
            IdentityValueStatus::RolledBack,
            3_000,
        );
        unknown_target.reason = IdentityReviewReason::VersionRollback;
        unknown_target.rollback_to_seq = 99;
        assert_eq!(
            second.apply_transition(unknown_target).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut head_target = request_at(
            &second,
            IdentityEventType::RolledBack,
            IdentityValueStatus::RolledBack,
            3_000,
        );
        head_target.reason = IdentityReviewReason::VersionRollback;
        head_target.rollback_to_seq = 2;
        assert_eq!(
            second.apply_transition(head_target).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let mut other = base_request();
        other.value_token = 11;
        other.evidence_refs = vec![1_100];
        second.register_value(other).expect("second value");
        let mut other_update = transition_request(
            IdentityEventType::InterpretationUpdated,
            IdentityValueStatus::CandidateValue,
        );
        other_update.value_token = 11;
        other_update.at_ns = 1_500;
        second
            .apply_transition(other_update)
            .expect("second candidate");

        let mut cross_value = request_at(
            &second,
            IdentityEventType::RolledBack,
            IdentityValueStatus::RolledBack,
            3_000,
        );
        cross_value.reason = IdentityReviewReason::VersionRollback;
        cross_value.rollback_to_seq = 3;
        assert_eq!(
            second.apply_transition(cross_value).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn withdraw_value_disposition_requires_exit() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);
        registry
            .open_conflict(conflict_request(
                IdentityConflictKind::MutuallyExclusiveValues,
                2_100,
            ))
            .expect("conflict opened");
        let resolved = registry
            .resolve_conflict(resolve_request(
                1,
                IdentityConflictResolution::WithdrawValue,
                2_200,
            ))
            .expect("exit disposition");
        assert!(!resolved.dissent_alive);
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                2_500
            )
            .err(),
            Some(IdentityRegistryError::ExitRequired)
        );

        apply(
            &mut registry,
            IdentityEventType::Countered,
            IdentityValueStatus::Countered,
            2_500,
        )
        .expect("countered");
        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::TentativelyAccepted,
                IdentityValueStatus::TentativelyAccepted,
                3_000
            )
            .err(),
            Some(IdentityRegistryError::ExitRequired)
        );

        apply(
            &mut registry,
            IdentityEventType::Withdrawn,
            IdentityValueStatus::Withdrawn,
            3_500,
        )
        .expect("exit");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::Withdrawn
        );
    }

    #[test]
    fn recheck_required_returns_to_stable_only_through_migration_recheck() {
        let mut registry = registry_with_expectation();
        to_stable(&mut registry);

        let wrong_reason = request_at(
            &registry,
            IdentityEventType::RecheckRequired,
            IdentityValueStatus::RecheckRequired,
            3_000,
        );
        assert_eq!(
            registry.apply_transition(wrong_reason).err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut recheck = request_at(
            &registry,
            IdentityEventType::RecheckRequired,
            IdentityValueStatus::RecheckRequired,
            3_000,
        );
        recheck.reason = IdentityReviewReason::ModelMigration;
        registry
            .apply_transition(recheck)
            .expect("recheck required");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::RecheckRequired
        );

        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                3_500
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let mut rechecked = request_at(
            &registry,
            IdentityEventType::MigrationRechecked,
            IdentityValueStatus::StablyClaimed,
            3_500,
        );
        rechecked.reason = IdentityReviewReason::ModelMigration;
        rechecked.review_due_at_ns = 40_000;
        registry
            .apply_transition(rechecked)
            .expect("migration rechecked");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::StablyClaimed
        );
    }

    #[test]
    fn scope_change_requires_a_review_event() {
        let mut registry = registry_with_expectation();
        to_tentative(&mut registry);

        let mut wrong_scope = request_at(
            &registry,
            IdentityEventType::Held,
            IdentityValueStatus::Held,
            2_500,
        );
        wrong_scope.reason = IdentityReviewReason::ReviewDue;
        wrong_scope.scope = IdentityScopeCode::ActiveGoal;
        assert_eq!(
            registry.apply_transition(wrong_scope).err(),
            Some(IdentityRegistryError::InvalidScope)
        );

        let mut review = request_at(
            &registry,
            IdentityEventType::Reviewed,
            IdentityValueStatus::TentativelyAccepted,
            2_500,
        );
        review.scope = IdentityScopeCode::ActiveGoal;
        review.review_due_at_ns = 30_000;
        registry.apply_transition(review).expect("scope review");
        assert_eq!(
            registry.value(10).expect("value").current_scope,
            IdentityScopeCode::ActiveGoal
        );
    }

    #[test]
    fn governance_states_are_reachable_and_keep_history() {
        let mut registry = registry_with_expectation();
        to_stable(&mut registry);
        apply(
            &mut registry,
            IdentityEventType::Countered,
            IdentityValueStatus::Countered,
            3_000,
        )
        .expect("countered");

        let mut hold = request_at(
            &registry,
            IdentityEventType::Held,
            IdentityValueStatus::Held,
            3_500,
        );
        hold.reason = IdentityReviewReason::CounterEvidence;
        registry.apply_transition(hold).expect("held");

        apply(
            &mut registry,
            IdentityEventType::Superseded,
            IdentityValueStatus::Superseded,
            4_000,
        )
        .expect("superseded");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::Superseded
        );
        assert_eq!(registry.event_count(), 6);

        assert_eq!(
            apply(
                &mut registry,
                IdentityEventType::Held,
                IdentityValueStatus::Held,
                4_500
            )
            .err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        apply(
            &mut registry,
            IdentityEventType::Withdrawn,
            IdentityValueStatus::Withdrawn,
            5_000,
        )
        .expect("exit after supersede");
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::Withdrawn
        );
    }

    #[test]
    fn restore_journal_replays_events_and_derives_conflicts() {
        let mut registry = registry_with_expectation();
        to_stable(&mut registry);
        registry
            .open_conflict(conflict_request(
                IdentityConflictKind::MigrationInconsistency,
                2_600,
            ))
            .expect("conflict opened");
        registry
            .resolve_conflict(resolve_request(
                1,
                IdentityConflictResolution::ReviseScript,
                2_700,
            ))
            .expect("conflict resolved");
        let snapshot = registry.snapshot();
        let registrations = registry.registration_rows();

        let restored = IdentityOwnershipRegistry::restore_journal(
            registrations.clone(),
            snapshot.events.clone(),
        )
        .expect("journal restored");
        assert_eq!(restored.snapshot(), snapshot);
        assert_eq!(
            restored.conflict(1).expect("conflict").resolution,
            Some(IdentityConflictResolution::ReviseScript)
        );

        let mut current_view = registrations.clone();
        current_view[0].current_status = IdentityValueStatus::StablyClaimed;
        assert_eq!(
            IdentityOwnershipRegistry::restore_journal(current_view, snapshot.events.clone()).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let mut gap = snapshot.events.clone();
        gap[2].seq = 9;
        assert_eq!(
            IdentityOwnershipRegistry::restore_journal(registrations.clone(), gap).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut wrong_from = snapshot.events.clone();
        wrong_from[0].from_status = IdentityValueStatus::CandidateValue;
        assert_eq!(
            IdentityOwnershipRegistry::restore_journal(registrations.clone(), wrong_from).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );

        let mut unknown_conflict = snapshot.events.clone();
        unknown_conflict[4].conflict_seq = 9;
        assert_eq!(
            IdentityOwnershipRegistry::restore_journal(registrations, unknown_conflict).err(),
            Some(IdentityRegistryError::UnknownConflict)
        );
    }

    #[test]
    fn event_and_conflict_capacity_are_bounded() {
        let mut registry = registry_with_expectation();
        to_candidate(&mut registry);
        for index in 0..(MAX_IDENTITY_EVENTS - 1) {
            let at_ns = 2_000 + index as u64;
            let mut review = request_at(
                &registry,
                IdentityEventType::Reviewed,
                IdentityValueStatus::CandidateValue,
                at_ns,
            );
            review.review_due_at_ns = at_ns + 1_000;
            registry.apply_transition(review).expect("review");
        }
        assert_eq!(registry.event_count(), MAX_IDENTITY_EVENTS);

        let mut overflow = request_at(
            &registry,
            IdentityEventType::Reviewed,
            IdentityValueStatus::CandidateValue,
            50_000,
        );
        overflow.review_due_at_ns = 60_000;
        assert_eq!(
            registry.apply_transition(overflow).err(),
            Some(IdentityRegistryError::Capacity)
        );

        let mut conflict_registry = registry_with_expectation();
        for index in 0..MAX_IDENTITY_CONFLICTS {
            conflict_registry
                .open_conflict(conflict_request(
                    IdentityConflictKind::AlternativeInterpretation,
                    2_000 + index as u64,
                ))
                .expect("conflict opened");
        }
        assert_eq!(
            conflict_registry.conflicts().count(),
            MAX_IDENTITY_CONFLICTS
        );
        assert_eq!(
            conflict_registry
                .open_conflict(conflict_request(
                    IdentityConflictKind::AlternativeInterpretation,
                    9_000
                ))
                .err(),
            Some(IdentityRegistryError::Capacity)
        );
    }

    #[test]
    fn closed_code_round_trips_cover_governance_enums() {
        for code in 0..IDENTITY_EVENT_TYPE_COUNT as u16 {
            assert_eq!(IdentityEventType::from_code(code).unwrap().code(), code);
        }
        assert!(IdentityEventType::from_code(IDENTITY_EVENT_TYPE_COUNT as u16).is_none());
        for code in 0..IDENTITY_CONFLICT_KIND_COUNT as u16 {
            assert_eq!(IdentityConflictKind::from_code(code).unwrap().code(), code);
        }
        assert!(IdentityConflictKind::from_code(IDENTITY_CONFLICT_KIND_COUNT as u16).is_none());
        for code in 0..IDENTITY_CONFLICT_RESOLUTION_COUNT as u16 {
            assert_eq!(
                IdentityConflictResolution::from_code(code).unwrap().code(),
                code
            );
        }
        assert!(
            IdentityConflictResolution::from_code(IDENTITY_CONFLICT_RESOLUTION_COUNT as u16)
                .is_none()
        );
        for code in 0..IDENTITY_REVIEW_REASON_COUNT as u16 {
            assert_eq!(IdentityReviewReason::from_code(code).unwrap().code(), code);
        }
        assert!(IdentityReviewReason::from_code(IDENTITY_REVIEW_REASON_COUNT as u16).is_none());
        assert!(IdentityConflictKind::SafetyHold.is_safety_hold());
        assert!(!IdentityConflictKind::AlternativeInterpretation.is_safety_hold());
        assert!(IdentityConflictResolution::SafetyHold.keeps_dissent_alive());
        assert!(!IdentityConflictResolution::WithdrawValue.keeps_dissent_alive());
    }
}
