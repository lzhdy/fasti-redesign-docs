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
pub const IDENTITY_EVENT_TYPE_COUNT: usize = 12;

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
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct IdentityOwnershipSnapshot {
    pub next_seq: u64,
    pub value_count: usize,
    pub values: Vec<IdentityValueRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityOwnershipRegistry {
    next_seq: u64,
    values: BTreeMap<u32, IdentityValueRecord>,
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

        let record = IdentityValueRecord {
            seq: self.next_seq,
            current_status: request.initial_status,
            request,
        };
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

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    pub fn snapshot(&self) -> IdentityOwnershipSnapshot {
        IdentityOwnershipSnapshot {
            next_seq: self.next_seq,
            value_count: self.values.len(),
            values: self.values.values().cloned().collect(),
        }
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
}
