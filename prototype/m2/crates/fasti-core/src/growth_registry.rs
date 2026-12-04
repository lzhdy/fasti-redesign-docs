//! Numeric, bounded capability and correction registry contracts for M42b.
//!
//! This module is an engineering ledger only. It stores capability tokens,
//! evidence references, audit classifications, observation samples and rollback
//! links. It does not store natural-language text, make maturity scores, label
//! personality, claim identity continuity, or grant any direct write handle to
//! Memory, Goal, Learning, SelfModel, OtherModel, SocialMirror or a storage
//! adapter.

use std::collections::{BTreeMap, BTreeSet};

pub const GROWTH_REGISTRY_SCHEMA_VERSION: u16 = 1;
pub const MAX_GROWTH_CAPABILITIES: usize = 32;
pub const MAX_GROWTH_CORRECTION_EVENTS: usize = 128;
pub const MAX_GROWTH_OBSERVATION_SAMPLES: usize = 128;
pub const MAX_GROWTH_EVIDENCE_REFS: usize = 8;
pub const MAX_GROWTH_CONFIDENCE_BP: u16 = 10_000;
pub const MIN_SLOW_VALIDATION_SAMPLES: u64 = 2;
pub const MIN_SLOW_WINDOWED_SAMPLES: u64 = 3;
pub const GROWTH_DOMAIN_COUNT: usize = 6;
pub const GROWTH_TRIGGER_COUNT: usize = 4;
pub const GROWTH_AUDIT_CLASS_COUNT: usize = 6;
pub const GROWTH_CHANNEL_COUNT: usize = 2;
pub const GROWTH_STAGE_COUNT: usize = 10;
pub const GROWTH_IMPACT_COUNT: usize = 5;
pub const GROWTH_OBSERVATION_RESULT_COUNT: usize = 6;
pub const GROWTH_STATUS_COUNT: usize = 8;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowthRegistryError {
    InvalidEntry = 0,
    UnknownCapability = 1,
    UnknownSequence = 2,
    InvalidTransition = 3,
    Capacity = 4,
    InvalidAudit = 5,
    InvalidImpact = 6,
    DuplicateToken = 7,
    DuplicateSequence = 8,
    PersistenceFailed = 9,
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityDomain {
    Goal = 0,
    Skill = 1,
    Style = 2,
    SocialNorm = 3,
    DefenseStrategy = 4,
    SelfDescription = 5,
}

impl CapabilityDomain {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Goal,
            1 => Self::Skill,
            2 => Self::Style,
            3 => Self::SocialNorm,
            4 => Self::DefenseStrategy,
            5 => Self::SelfDescription,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionTrigger {
    TaskFailure = 0,
    UserCorrection = 1,
    EnvironmentFeedback = 2,
    OtherDisagreement = 3,
}

impl CorrectionTrigger {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::TaskFailure,
            1 => Self::UserCorrection,
            2 => Self::EnvironmentFeedback,
            3 => Self::OtherDisagreement,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextAuditClass {
    CapabilityGap = 0,
    InterfaceIssue = 1,
    ResourceShortage = 2,
    PermissionLimit = 3,
    OpportunityMissing = 4,
    MeasurementIssue = 5,
}

impl ContextAuditClass {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::CapabilityGap,
            1 => Self::InterfaceIssue,
            2 => Self::ResourceShortage,
            3 => Self::PermissionLimit,
            4 => Self::OpportunityMissing,
            5 => Self::MeasurementIssue,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionChannel {
    Immediate = 0,
    SlowConsolidation = 1,
}

impl CorrectionChannel {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Immediate,
            1 => Self::SlowConsolidation,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionStage {
    Triggered = 0,
    EvidenceCollected = 1,
    Proposed = 2,
    Validating = 3,
    Held = 4,
    Accepted = 5,
    Rejected = 6,
    Countered = 7,
    RolledBack = 8,
    Expired = 9,
}

impl CorrectionStage {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Triggered,
            1 => Self::EvidenceCollected,
            2 => Self::Proposed,
            3 => Self::Validating,
            4 => Self::Held,
            5 => Self::Accepted,
            6 => Self::Rejected,
            7 => Self::Countered,
            8 => Self::RolledBack,
            9 => Self::Expired,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionImpact {
    CurrentTask = 0,
    CapabilityDomain = 1,
    ExperienceRecord = 2,
    RelationVersion = 3,
    IdentitySlot = 4,
}

impl CorrectionImpact {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::CurrentTask,
            1 => Self::CapabilityDomain,
            2 => Self::ExperienceRecord,
            3 => Self::RelationVersion,
            4 => Self::IdentitySlot,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationResult {
    Success = 0,
    Failure = 1,
    Partial = 2,
    Uncertain = 3,
    Rejected = 4,
    Duplicate = 5,
}

impl ObservationResult {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Success,
            1 => Self::Failure,
            2 => Self::Partial,
            3 => Self::Uncertain,
            4 => Self::Rejected,
            5 => Self::Duplicate,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityStatus {
    Unobserved = 0,
    CandidateHeld = 1,
    EvidenceAccumulating = 2,
    Validated = 3,
    Countered = 4,
    RolledBack = 5,
    Expired = 6,
    Rejected = 7,
}

impl CapabilityStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Unobserved,
            1 => Self::CandidateHeld,
            2 => Self::EvidenceAccumulating,
            3 => Self::Validated,
            4 => Self::Countered,
            5 => Self::RolledBack,
            6 => Self::Expired,
            7 => Self::Rejected,
            _ => return None,
        })
    }
}

impl CorrectionImpact {
    fn expected_channel(self) -> Result<CorrectionChannel, GrowthRegistryError> {
        match self {
            Self::CurrentTask => Ok(CorrectionChannel::Immediate),
            Self::CapabilityDomain | Self::ExperienceRecord | Self::RelationVersion => {
                Ok(CorrectionChannel::SlowConsolidation)
            }
            Self::IdentitySlot => Err(GrowthRegistryError::InvalidImpact),
        }
    }
}

impl CorrectionStage {
    fn can_transition(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Triggered, Self::EvidenceCollected)
                | (Self::EvidenceCollected, Self::Proposed)
                | (Self::Proposed, Self::Validating)
                | (Self::Proposed, Self::Held)
                | (Self::Proposed, Self::Rejected)
                | (Self::Proposed, Self::Expired)
                | (Self::Held, Self::Proposed)
                | (Self::Held, Self::Rejected)
                | (Self::Held, Self::Expired)
                | (Self::Validating, Self::Accepted)
                | (Self::Validating, Self::Held)
                | (Self::Validating, Self::Rejected)
                | (Self::Validating, Self::Countered)
                | (Self::Validating, Self::Expired)
                | (Self::Accepted, Self::Countered)
                | (Self::Accepted, Self::RolledBack)
                | (Self::Countered, Self::RolledBack)
        )
    }
}

/// Bounded integer plasticity parameters. This is a scheduling and budget hint,
/// not a biological developmental stage and not a permanent closure flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlasticityProfile {
    pub window_start_ns: u64,
    pub high_efficiency_until_ns: u64,
    pub decay_curve_code: u16,
    pub compensation_bp: u16,
    pub recovery_path_code: u16,
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlasticityWindowState {
    NoSchedule = 0,
    HighEfficiency = 1,
    OutsideHighEfficiency = 2,
}

impl PlasticityWindowState {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::NoSchedule,
            1 => Self::HighEfficiency,
            2 => Self::OutsideHighEfficiency,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProvenanceVersionBundle {
    pub schema_version: u16,
    pub protocol_version: u16,
    pub prompt_version: u16,
    pub model_version: u16,
    pub eval_set_version: u16,
    pub snapshot_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityRegistrationRequest {
    pub domain: CapabilityDomain,
    pub capability_token: u32,
    pub trigger: CorrectionTrigger,
    pub audit_class: ContextAuditClass,
    pub channel: CorrectionChannel,
    pub impact: CorrectionImpact,
    pub scope_ref: u64,
    pub task_code: u16,
    pub condition_code: u16,
    pub evidence_refs: Vec<u64>,
    pub parent_event_id: u64,
    pub confidence_bp: u16,
    pub versions: ProvenanceVersionBundle,
    pub failure_code: u16,
    pub resource_code: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub plasticity: PlasticityProfile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthCorrectionEvent {
    pub seq: u64,
    pub domain: CapabilityDomain,
    pub capability_token: u32,
    pub trigger: CorrectionTrigger,
    pub audit_class: ContextAuditClass,
    pub channel: CorrectionChannel,
    pub impact: CorrectionImpact,
    pub stage: CorrectionStage,
    pub evidence_refs: Vec<u64>,
    pub counter_evidence_refs: Vec<u64>,
    pub parent_event_id: u64,
    pub confidence_bp: u16,
    pub scope_ref: u64,
    pub task_code: u16,
    pub condition_code: u16,
    pub versions: ProvenanceVersionBundle,
    pub failure_code: u16,
    pub resource_code: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub counter_seq: u64,
    pub rollback_to_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthCapabilityEntry {
    pub request: CapabilityRegistrationRequest,
    pub status: CapabilityStatus,
    pub version: u16,
    pub sample_count: u64,
    pub counter_sample_count: u64,
    pub recurrence_count: u64,
    pub migration_sample_count: u64,
    pub version_match_count: u64,
    pub version_mismatch_count: u64,
    pub registration_seq: u64,
    pub latest_seq: u64,
    pub counter_seq: u64,
    pub rollback_to_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthObservationRequest {
    pub task_code: u16,
    pub condition_code: u16,
    pub versions: ProvenanceVersionBundle,
    pub evidence_refs: Vec<u64>,
    pub result: ObservationResult,
    pub error_code: u16,
    pub recurrence_ref: u64,
    pub migration_ref: u64,
    pub observed_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthObservationSample {
    pub seq: u64,
    pub domain: CapabilityDomain,
    pub capability_token: u32,
    pub observed_at_ns: u64,
    pub task_code: u16,
    pub condition_code: u16,
    pub versions: ProvenanceVersionBundle,
    pub evidence_refs: Vec<u64>,
    pub result: ObservationResult,
    pub error_code: u16,
    pub recurrence_ref: u64,
    pub migration_ref: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthRegistrationRecord {
    pub seq: u64,
    pub request: CapabilityRegistrationRequest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthCorrectionProposalRequest {
    pub trigger: CorrectionTrigger,
    pub audit_class: ContextAuditClass,
    pub channel: CorrectionChannel,
    pub impact: CorrectionImpact,
    pub scope_ref: u64,
    pub task_code: u16,
    pub condition_code: u16,
    pub evidence_refs: Vec<u64>,
    pub parent_event_id: u64,
    pub confidence_bp: u16,
    pub versions: ProvenanceVersionBundle,
    pub failure_code: u16,
    pub resource_code: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthRegistry {
    next_seq: u64,
    entries: BTreeMap<(u16, u32), GrowthCapabilityEntry>,
    events: BTreeMap<u64, GrowthCorrectionEvent>,
    samples: BTreeMap<u64, GrowthObservationSample>,
}

impl Default for GrowthRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl GrowthCapabilityEntry {
    pub fn window_state_at(&self, at_ns: u64) -> PlasticityWindowState {
        let until = self.request.plasticity.high_efficiency_until_ns;
        if until == 0 {
            return PlasticityWindowState::NoSchedule;
        }
        if at_ns <= until {
            PlasticityWindowState::HighEfficiency
        } else {
            PlasticityWindowState::OutsideHighEfficiency
        }
    }
}

impl GrowthRegistry {
    pub const fn new() -> Self {
        Self {
            next_seq: 1,
            entries: BTreeMap::new(),
            events: BTreeMap::new(),
            samples: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn event_len(&self) -> usize {
        self.events.len()
    }

    pub fn sample_len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(
        &self,
        domain: CapabilityDomain,
        capability_token: u32,
    ) -> Option<&GrowthCapabilityEntry> {
        self.entries.get(&(domain.code(), capability_token))
    }

    pub fn entries(&self) -> Vec<GrowthCapabilityEntry> {
        self.entries.values().cloned().collect()
    }

    pub fn events(&self) -> Vec<GrowthCorrectionEvent> {
        self.events.values().cloned().collect()
    }

    pub fn samples(&self) -> Vec<GrowthObservationSample> {
        self.samples.values().cloned().collect()
    }

    pub fn event(&self, seq: u64) -> Option<&GrowthCorrectionEvent> {
        self.events.get(&seq)
    }

    pub fn register_capability(
        &mut self,
        request: CapabilityRegistrationRequest,
    ) -> Result<GrowthCapabilityEntry, GrowthRegistryError> {
        let key = (request.domain.code(), request.capability_token);
        validate_registration_request(&request)?;
        if self.entries.contains_key(&key) {
            return Err(GrowthRegistryError::DuplicateToken);
        }
        if self.entries.len() >= MAX_GROWTH_CAPABILITIES {
            return Err(GrowthRegistryError::Capacity);
        }
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }

        let seq = self.next_seq;
        let event = GrowthCorrectionEvent {
            seq,
            domain: request.domain,
            capability_token: request.capability_token,
            trigger: request.trigger,
            audit_class: request.audit_class,
            channel: request.channel,
            impact: request.impact,
            stage: CorrectionStage::Triggered,
            evidence_refs: request.evidence_refs.clone(),
            counter_evidence_refs: Vec::new(),
            parent_event_id: request.parent_event_id,
            confidence_bp: request.confidence_bp,
            scope_ref: request.scope_ref,
            task_code: request.task_code,
            condition_code: request.condition_code,
            versions: request.versions,
            failure_code: request.failure_code,
            resource_code: request.resource_code,
            created_at_ns: request.created_at_ns,
            expires_at_ns: request.expires_at_ns,
            counter_seq: 0,
            rollback_to_seq: 0,
        };
        self.record_event(event)?;

        let entry = GrowthCapabilityEntry {
            request: request.clone(),
            status: CapabilityStatus::CandidateHeld,
            version: 1,
            sample_count: 0,
            counter_sample_count: 0,
            recurrence_count: 0,
            migration_sample_count: 0,
            version_match_count: 0,
            version_mismatch_count: 0,
            registration_seq: seq,
            latest_seq: seq,
            counter_seq: 0,
            rollback_to_seq: 0,
        };
        self.entries.insert(key, entry.clone());
        Ok(entry)
    }

    pub fn add_observation(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        request: GrowthObservationRequest,
    ) -> Result<GrowthObservationSample, GrowthRegistryError> {
        let key = (domain.code(), capability_token);
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        if self.samples.len() >= MAX_GROWTH_OBSERVATION_SAMPLES {
            return Err(GrowthRegistryError::Capacity);
        }
        validate_observation_request(&request)?;

        let sample = GrowthObservationSample {
            seq: self.next_seq,
            domain,
            capability_token,
            observed_at_ns: request.observed_at_ns,
            task_code: request.task_code,
            condition_code: request.condition_code,
            versions: request.versions,
            evidence_refs: request.evidence_refs.clone(),
            result: request.result,
            error_code: request.error_code,
            recurrence_ref: request.recurrence_ref,
            migration_ref: request.migration_ref,
        };
        let seq = sample.seq;
        self.samples.insert(seq, sample.clone());
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(GrowthRegistryError::Capacity)?;

        apply_observation_metrics(entry, &sample);
        Ok(sample)
    }

    pub fn collect_evidence(
        &mut self,
        event_seq: u64,
        evidence_refs: Vec<u64>,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let base = self
            .events
            .get(&event_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }
        if !base
            .stage
            .can_transition(CorrectionStage::EvidenceCollected)
        {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        validate_evidence_refs(&evidence_refs, true)?;

        let event = self.transitioned_event(
            base,
            CorrectionStage::EvidenceCollected,
            evidence_refs,
            at_ns,
        );
        self.record_event(event.clone())?;
        self.update_entry_after_event(&event)?;
        Ok(event)
    }

    pub fn begin_validation(
        &mut self,
        event_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let base = self
            .events
            .get(&event_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }
        if !base.stage.can_transition(CorrectionStage::Validating) {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }

        let event = self.transitioned_event(
            base,
            CorrectionStage::Validating,
            base.evidence_refs.clone(),
            at_ns,
        );
        self.record_event(event.clone())?;
        self.update_entry_after_event(&event)?;
        Ok(event)
    }

    pub fn accept_correction(
        &mut self,
        event_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let base = self
            .events
            .get(&event_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }
        if !base.stage.can_transition(CorrectionStage::Accepted) {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        let entry = self
            .entries
            .get(&(base.domain.code(), base.capability_token))
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        if base.impact != CorrectionImpact::CurrentTask {
            let required_samples = slow_validation_sample_threshold(entry, at_ns);
            if entry.sample_count < required_samples {
                return Err(GrowthRegistryError::InvalidTransition);
            }
            if entry.version_mismatch_count > 0 && entry.version_match_count == 0 {
                return Err(GrowthRegistryError::InvalidTransition);
            }
        }

        let event = self.transitioned_event(
            base,
            CorrectionStage::Accepted,
            base.evidence_refs.clone(),
            at_ns,
        );
        self.record_event(event.clone())?;
        let key = (event.domain.code(), event.capability_token);
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        entry.status = CapabilityStatus::Validated;
        entry.version = entry.version.saturating_add(1);
        entry.latest_seq = event.seq;
        Ok(event)
    }

    pub fn propose_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        request: GrowthCorrectionProposalRequest,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let key = (domain.code(), capability_token);
        let entry = self
            .entries
            .get(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        let latest = self
            .events
            .get(&entry.latest_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }
        if !latest.stage.can_transition(CorrectionStage::Proposed) {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if request.impact != latest.impact || request.channel != latest.channel {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        validate_proposal_request(&request)?;

        let event = GrowthCorrectionEvent {
            seq: self.next_seq,
            domain,
            capability_token,
            trigger: request.trigger,
            audit_class: request.audit_class,
            channel: request.channel,
            impact: request.impact,
            stage: CorrectionStage::Proposed,
            evidence_refs: request.evidence_refs.clone(),
            counter_evidence_refs: Vec::new(),
            parent_event_id: request.parent_event_id,
            confidence_bp: request.confidence_bp,
            scope_ref: request.scope_ref,
            task_code: request.task_code,
            condition_code: request.condition_code,
            versions: request.versions,
            failure_code: request.failure_code,
            resource_code: request.resource_code,
            created_at_ns: request.created_at_ns,
            expires_at_ns: request.expires_at_ns,
            counter_seq: 0,
            rollback_to_seq: 0,
        };
        self.record_event(event.clone())?;
        self.update_entry_after_event(&event)?;
        Ok(event)
    }

    pub fn counter_correction(
        &mut self,
        event_seq: u64,
        evidence_refs: Vec<u64>,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let base = self
            .events
            .get(&event_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if !base.stage.can_transition(CorrectionStage::Countered) {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        let domain = base.domain;
        let capability_token = base.capability_token;
        validate_evidence_refs(&evidence_refs, true)?;
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }

        let event = GrowthCorrectionEvent {
            seq: self.next_seq,
            domain,
            capability_token,
            trigger: base.trigger,
            audit_class: base.audit_class,
            channel: base.channel,
            impact: base.impact,
            stage: CorrectionStage::Countered,
            evidence_refs: base.evidence_refs.clone(),
            counter_evidence_refs: evidence_refs,
            parent_event_id: base.parent_event_id,
            confidence_bp: 0,
            scope_ref: base.scope_ref,
            task_code: base.task_code,
            condition_code: base.condition_code,
            versions: base.versions,
            failure_code: base.failure_code,
            resource_code: base.resource_code,
            created_at_ns: at_ns,
            expires_at_ns: 0,
            counter_seq: event_seq,
            rollback_to_seq: 0,
        };
        self.record_event(event.clone())?;

        let key = (domain.code(), capability_token);
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        entry.status = CapabilityStatus::Countered;
        entry.counter_seq = event.seq;
        entry.latest_seq = event.seq;
        entry.counter_sample_count = entry.counter_sample_count.saturating_add(1);
        Ok(event)
    }

    pub fn rollback_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        base_seq: u64,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let key = (domain.code(), capability_token);
        if !self.entries.contains_key(&key) {
            return Err(GrowthRegistryError::UnknownCapability);
        }
        let base = self
            .events
            .get(&base_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if base.domain != domain || base.capability_token != capability_token {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if !base.stage.can_transition(CorrectionStage::RolledBack) {
            return Err(GrowthRegistryError::InvalidTransition);
        }
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }

        let event = GrowthCorrectionEvent {
            seq: self.next_seq,
            domain,
            capability_token,
            trigger: base.trigger,
            audit_class: base.audit_class,
            channel: base.channel,
            impact: base.impact,
            stage: CorrectionStage::RolledBack,
            evidence_refs: base.evidence_refs.clone(),
            counter_evidence_refs: base.counter_evidence_refs.clone(),
            parent_event_id: base.parent_event_id,
            confidence_bp: 0,
            scope_ref: base.scope_ref,
            task_code: base.task_code,
            condition_code: base.condition_code,
            versions: base.versions,
            failure_code: base.failure_code,
            resource_code: base.resource_code,
            created_at_ns: at_ns,
            expires_at_ns: 0,
            counter_seq: base.counter_seq,
            rollback_to_seq: base_seq,
        };
        self.record_event(event.clone())?;
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        entry.status = CapabilityStatus::RolledBack;
        entry.rollback_to_seq = base_seq;
        entry.latest_seq = event.seq;
        Ok(event)
    }

    pub fn hold_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.terminal_event(
            domain,
            capability_token,
            at_ns,
            CorrectionStage::Held,
            CapabilityStatus::CandidateHeld,
        )
    }

    pub fn reject_correction(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.terminal_event(
            domain,
            capability_token,
            at_ns,
            CorrectionStage::Rejected,
            CapabilityStatus::Rejected,
        )
    }

    pub fn expire_entry(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        self.terminal_event(
            domain,
            capability_token,
            at_ns,
            CorrectionStage::Expired,
            CapabilityStatus::Expired,
        )
    }

    pub fn restore(
        &mut self,
        entries: Vec<GrowthCapabilityEntry>,
        events: Vec<GrowthCorrectionEvent>,
        samples: Vec<GrowthObservationSample>,
    ) -> Result<(), GrowthRegistryError> {
        let mut restored = Self::new();
        for entry in &entries {
            let key = (entry.request.domain.code(), entry.request.capability_token);
            if restored.entries.contains_key(&key) {
                return Err(GrowthRegistryError::DuplicateToken);
            }
            if restored.entries.len() >= MAX_GROWTH_CAPABILITIES {
                return Err(GrowthRegistryError::Capacity);
            }
            restored.entries.insert(key, entry.clone());
        }
        enum Replay {
            Event(GrowthCorrectionEvent),
            Sample(GrowthObservationSample),
        }
        let mut replay: Vec<Replay> = events
            .into_iter()
            .map(Replay::Event)
            .chain(samples.into_iter().map(Replay::Sample))
            .collect();
        replay.sort_by_key(|item| match item {
            Replay::Event(event) => event.seq,
            Replay::Sample(sample) => sample.seq,
        });
        for item in replay {
            match item {
                Replay::Event(event) => {
                    let key = (event.domain.code(), event.capability_token);
                    if !restored.entries.contains_key(&key) {
                        return Err(GrowthRegistryError::UnknownCapability);
                    }
                    if restored.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
                        return Err(GrowthRegistryError::Capacity);
                    }
                    restored.record_event(event)?;
                }
                Replay::Sample(sample) => {
                    let key = (sample.domain.code(), sample.capability_token);
                    if !restored.entries.contains_key(&key) {
                        return Err(GrowthRegistryError::UnknownCapability);
                    }
                    if restored.samples.len() >= MAX_GROWTH_OBSERVATION_SAMPLES {
                        return Err(GrowthRegistryError::Capacity);
                    }
                    sample.validate()?;
                    if sample.seq != restored.next_seq || restored.samples.contains_key(&sample.seq)
                    {
                        return Err(GrowthRegistryError::DuplicateSequence);
                    }
                    let seq = sample.seq;
                    restored.samples.insert(seq, sample);
                    restored.next_seq = restored
                        .next_seq
                        .checked_add(1)
                        .ok_or(GrowthRegistryError::Capacity)?;
                }
            }
        }
        *self = restored;
        Ok(())
    }

    pub fn restore_journal(
        &mut self,
        registrations: Vec<GrowthRegistrationRecord>,
        events: Vec<GrowthCorrectionEvent>,
        samples: Vec<GrowthObservationSample>,
    ) -> Result<(), GrowthRegistryError> {
        let mut restored = Self::new();
        let mut registration_by_seq = BTreeMap::new();
        for record in registrations {
            validate_registration_request(&record.request)?;
            if record.seq == 0
                || registration_by_seq
                    .insert(record.seq, record.clone())
                    .is_some()
            {
                return Err(GrowthRegistryError::DuplicateSequence);
            }
            let key = (
                record.request.domain.code(),
                record.request.capability_token,
            );
            if restored.entries.contains_key(&key) {
                return Err(GrowthRegistryError::DuplicateToken);
            }
            if restored.entries.len() >= MAX_GROWTH_CAPABILITIES {
                return Err(GrowthRegistryError::Capacity);
            }
            restored.entries.insert(
                key,
                GrowthCapabilityEntry {
                    request: record.request.clone(),
                    status: CapabilityStatus::CandidateHeld,
                    version: 1,
                    sample_count: 0,
                    counter_sample_count: 0,
                    recurrence_count: 0,
                    migration_sample_count: 0,
                    version_match_count: 0,
                    version_mismatch_count: 0,
                    registration_seq: record.seq,
                    latest_seq: record.seq,
                    counter_seq: 0,
                    rollback_to_seq: 0,
                },
            );
        }

        enum Replay {
            Event(GrowthCorrectionEvent),
            Sample(GrowthObservationSample),
        }
        let mut replay: Vec<Replay> = events
            .into_iter()
            .map(Replay::Event)
            .chain(samples.into_iter().map(Replay::Sample))
            .collect();
        replay.sort_by_key(|item| match item {
            Replay::Event(event) => event.seq,
            Replay::Sample(sample) => sample.seq,
        });

        for item in replay {
            match item {
                Replay::Event(event) => {
                    event.validate()?;
                    let key = (event.domain.code(), event.capability_token);
                    let entry = restored
                        .entries
                        .get(&key)
                        .ok_or(GrowthRegistryError::UnknownCapability)?;
                    let registration = registration_by_seq
                        .get(&entry.registration_seq)
                        .ok_or(GrowthRegistryError::UnknownSequence)?;
                    if entry.registration_seq == event.seq {
                        if event.stage != CorrectionStage::Triggered
                            || !registration_matches_event(&registration.request, &event)
                        {
                            return Err(GrowthRegistryError::InvalidTransition);
                        }
                    } else {
                        let base = restored
                            .events
                            .get(&entry.latest_seq)
                            .ok_or(GrowthRegistryError::UnknownSequence)?;
                        if base.domain != event.domain
                            || base.capability_token != event.capability_token
                            || !base.stage.can_transition(event.stage)
                        {
                            return Err(GrowthRegistryError::InvalidTransition);
                        }
                    }
                    if restored.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
                        return Err(GrowthRegistryError::Capacity);
                    }
                    let seq = event.seq;
                    restored.record_event(event.clone())?;
                    let entry = restored
                        .entries
                        .get_mut(&key)
                        .ok_or(GrowthRegistryError::UnknownCapability)?;
                    if seq != entry.registration_seq {
                        entry.status = status_for_stage(event.stage);
                    }
                    entry.latest_seq = seq;
                    if event.stage == CorrectionStage::Accepted {
                        entry.version = entry.version.saturating_add(1);
                    }
                    if event.stage == CorrectionStage::Countered {
                        entry.status = CapabilityStatus::Countered;
                        entry.counter_seq = seq;
                        entry.counter_sample_count = entry.counter_sample_count.saturating_add(1);
                    }
                    if event.stage == CorrectionStage::RolledBack {
                        entry.status = CapabilityStatus::RolledBack;
                        entry.rollback_to_seq = event.rollback_to_seq;
                    }
                }
                Replay::Sample(sample) => {
                    sample.validate()?;
                    let key = (sample.domain.code(), sample.capability_token);
                    if !restored.entries.contains_key(&key) {
                        return Err(GrowthRegistryError::UnknownCapability);
                    }
                    if restored.samples.len() >= MAX_GROWTH_OBSERVATION_SAMPLES {
                        return Err(GrowthRegistryError::Capacity);
                    }
                    if sample.seq != restored.next_seq || restored.samples.contains_key(&sample.seq)
                    {
                        return Err(GrowthRegistryError::DuplicateSequence);
                    }
                    let seq = sample.seq;
                    restored.samples.insert(seq, sample.clone());
                    restored.next_seq = restored
                        .next_seq
                        .checked_add(1)
                        .ok_or(GrowthRegistryError::Capacity)?;
                    let entry = restored
                        .entries
                        .get_mut(&key)
                        .ok_or(GrowthRegistryError::UnknownCapability)?;
                    apply_observation_metrics(entry, &sample);
                }
            }
        }

        for record in registration_by_seq.values() {
            let event = restored
                .events
                .get(&record.seq)
                .ok_or(GrowthRegistryError::UnknownSequence)?;
            if event.stage != CorrectionStage::Triggered
                || !registration_matches_event(&record.request, event)
            {
                return Err(GrowthRegistryError::InvalidTransition);
            }
        }
        *self = restored;
        Ok(())
    }

    fn terminal_event(
        &mut self,
        domain: CapabilityDomain,
        capability_token: u32,
        at_ns: u64,
        stage: CorrectionStage,
        status: CapabilityStatus,
    ) -> Result<GrowthCorrectionEvent, GrowthRegistryError> {
        let key = (domain.code(), capability_token);
        if !self.entries.contains_key(&key) {
            return Err(GrowthRegistryError::UnknownCapability);
        }
        if at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.events.len() >= MAX_GROWTH_CORRECTION_EVENTS {
            return Err(GrowthRegistryError::Capacity);
        }
        let latest_seq = self
            .entries
            .get(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?
            .latest_seq;
        let base = self
            .events
            .get(&latest_seq)
            .ok_or(GrowthRegistryError::UnknownSequence)?;
        if !base.stage.can_transition(stage) {
            return Err(GrowthRegistryError::InvalidTransition);
        }

        let event = GrowthCorrectionEvent {
            seq: self.next_seq,
            domain,
            capability_token,
            trigger: base.trigger,
            audit_class: base.audit_class,
            channel: base.channel,
            impact: base.impact,
            stage,
            evidence_refs: base.evidence_refs.clone(),
            counter_evidence_refs: base.counter_evidence_refs.clone(),
            parent_event_id: base.parent_event_id,
            confidence_bp: base.confidence_bp,
            scope_ref: base.scope_ref,
            task_code: base.task_code,
            condition_code: base.condition_code,
            versions: base.versions,
            failure_code: base.failure_code,
            resource_code: base.resource_code,
            created_at_ns: at_ns,
            expires_at_ns: 0,
            counter_seq: base.counter_seq,
            rollback_to_seq: base.rollback_to_seq,
        };
        self.record_event(event.clone())?;
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        entry.status = status;
        entry.latest_seq = event.seq;
        Ok(event)
    }

    fn transitioned_event(
        &self,
        base: &GrowthCorrectionEvent,
        stage: CorrectionStage,
        evidence_refs: Vec<u64>,
        at_ns: u64,
    ) -> GrowthCorrectionEvent {
        GrowthCorrectionEvent {
            seq: self.next_seq,
            domain: base.domain,
            capability_token: base.capability_token,
            trigger: base.trigger,
            audit_class: base.audit_class,
            channel: base.channel,
            impact: base.impact,
            stage,
            evidence_refs,
            counter_evidence_refs: base.counter_evidence_refs.clone(),
            parent_event_id: base.parent_event_id,
            confidence_bp: base.confidence_bp,
            scope_ref: base.scope_ref,
            task_code: base.task_code,
            condition_code: base.condition_code,
            versions: base.versions,
            failure_code: base.failure_code,
            resource_code: base.resource_code,
            created_at_ns: at_ns,
            expires_at_ns: 0,
            counter_seq: base.counter_seq,
            rollback_to_seq: base.rollback_to_seq,
        }
    }

    fn update_entry_after_event(
        &mut self,
        event: &GrowthCorrectionEvent,
    ) -> Result<(), GrowthRegistryError> {
        let key = (event.domain.code(), event.capability_token);
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(GrowthRegistryError::UnknownCapability)?;
        entry.status = status_for_stage(event.stage);
        entry.latest_seq = event.seq;
        Ok(())
    }

    fn record_event(&mut self, event: GrowthCorrectionEvent) -> Result<(), GrowthRegistryError> {
        event.validate()?;
        if event.seq != self.next_seq || self.events.contains_key(&event.seq) {
            return Err(GrowthRegistryError::DuplicateSequence);
        }
        let seq = event.seq;
        self.events.insert(seq, event);
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(GrowthRegistryError::Capacity)?;
        Ok(())
    }
}

impl GrowthObservationSample {
    pub fn validate(&self) -> Result<(), GrowthRegistryError> {
        if self.capability_token == 0 || self.observed_at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        validate_evidence_refs(&self.evidence_refs, true)
    }
}

impl GrowthCorrectionEvent {
    pub fn validate(&self) -> Result<(), GrowthRegistryError> {
        if self.capability_token == 0 || self.parent_event_id == 0 || self.scope_ref == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.created_at_ns == 0 {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.expires_at_ns != 0 && self.expires_at_ns < self.created_at_ns {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.confidence_bp > MAX_GROWTH_CONFIDENCE_BP {
            return Err(GrowthRegistryError::InvalidEntry);
        }
        if self.impact == CorrectionImpact::IdentitySlot {
            return Err(GrowthRegistryError::InvalidImpact);
        }
        if self.audit_class != ContextAuditClass::CapabilityGap {
            return Err(GrowthRegistryError::InvalidAudit);
        }
        validate_channel_impact(self.impact, self.channel)?;
        let evidence_required = !matches!(
            self.stage,
            CorrectionStage::Held | CorrectionStage::Rejected | CorrectionStage::Expired
        );
        validate_evidence_refs(&self.evidence_refs, evidence_required)?;
        match self.stage {
            CorrectionStage::Countered => {
                validate_evidence_refs(&self.counter_evidence_refs, true)?
            }
            CorrectionStage::RolledBack => {
                if self.rollback_to_seq == 0 {
                    return Err(GrowthRegistryError::InvalidEntry);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn slow_validation_sample_threshold(entry: &GrowthCapabilityEntry, at_ns: u64) -> u64 {
    match entry.window_state_at(at_ns) {
        PlasticityWindowState::OutsideHighEfficiency => MIN_SLOW_WINDOWED_SAMPLES,
        PlasticityWindowState::HighEfficiency | PlasticityWindowState::NoSchedule => {
            MIN_SLOW_VALIDATION_SAMPLES
        }
    }
}

fn versions_match(a: &ProvenanceVersionBundle, b: &ProvenanceVersionBundle) -> bool {
    a.schema_version == b.schema_version
        && a.protocol_version == b.protocol_version
        && a.prompt_version == b.prompt_version
        && a.model_version == b.model_version
        && a.eval_set_version == b.eval_set_version
        && a.snapshot_fingerprint == b.snapshot_fingerprint
}

fn apply_observation_metrics(entry: &mut GrowthCapabilityEntry, sample: &GrowthObservationSample) {
    let is_migration = sample.migration_ref != 0 || sample.task_code != entry.request.task_code;
    let versions_match = versions_match(&entry.request.versions, &sample.versions);

    entry.sample_count = entry.sample_count.saturating_add(1);
    if matches!(sample.result, ObservationResult::Rejected) {
        entry.counter_sample_count = entry.counter_sample_count.saturating_add(1);
    }
    if matches!(sample.result, ObservationResult::Failure) && sample.recurrence_ref != 0 {
        entry.recurrence_count = entry.recurrence_count.saturating_add(1);
    }
    if is_migration {
        entry.migration_sample_count = entry.migration_sample_count.saturating_add(1);
    }
    if versions_match {
        entry.version_match_count = entry.version_match_count.saturating_add(1);
    } else {
        entry.version_mismatch_count = entry.version_mismatch_count.saturating_add(1);
    }
}

fn registration_matches_event(
    request: &CapabilityRegistrationRequest,
    event: &GrowthCorrectionEvent,
) -> bool {
    request.domain == event.domain
        && request.capability_token == event.capability_token
        && request.trigger == event.trigger
        && request.audit_class == event.audit_class
        && request.channel == event.channel
        && request.impact == event.impact
        && request.evidence_refs == event.evidence_refs
        && request.parent_event_id == event.parent_event_id
        && request.confidence_bp == event.confidence_bp
        && request.scope_ref == event.scope_ref
        && request.task_code == event.task_code
        && request.condition_code == event.condition_code
        && request.versions == event.versions
        && request.failure_code == event.failure_code
        && request.resource_code == event.resource_code
        && request.created_at_ns == event.created_at_ns
        && request.expires_at_ns == event.expires_at_ns
}

fn status_for_stage(stage: CorrectionStage) -> CapabilityStatus {
    match stage {
        CorrectionStage::Triggered
        | CorrectionStage::EvidenceCollected
        | CorrectionStage::Proposed
        | CorrectionStage::Validating => CapabilityStatus::EvidenceAccumulating,
        CorrectionStage::Held => CapabilityStatus::CandidateHeld,
        CorrectionStage::Accepted => CapabilityStatus::Validated,
        CorrectionStage::Rejected => CapabilityStatus::Rejected,
        CorrectionStage::Countered => CapabilityStatus::Countered,
        CorrectionStage::RolledBack => CapabilityStatus::RolledBack,
        CorrectionStage::Expired => CapabilityStatus::Expired,
    }
}

fn validate_channel_impact(
    impact: CorrectionImpact,
    channel: CorrectionChannel,
) -> Result<(), GrowthRegistryError> {
    if impact.expected_channel()? != channel {
        return Err(GrowthRegistryError::InvalidTransition);
    }
    Ok(())
}

fn validate_evidence_refs(refs: &[u64], require_nonempty: bool) -> Result<(), GrowthRegistryError> {
    if refs.len() > MAX_GROWTH_EVIDENCE_REFS {
        return Err(GrowthRegistryError::Capacity);
    }
    if require_nonempty && refs.is_empty() {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    let mut seen = BTreeSet::new();
    for evidence_id in refs {
        if *evidence_id == 0 || !seen.insert(*evidence_id) {
            return Err(GrowthRegistryError::InvalidEntry);
        }
    }
    Ok(())
}

fn validate_plasticity(plasticity: &PlasticityProfile) -> Result<(), GrowthRegistryError> {
    if plasticity.high_efficiency_until_ns != 0
        && plasticity.high_efficiency_until_ns < plasticity.window_start_ns
    {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if plasticity.compensation_bp > MAX_GROWTH_CONFIDENCE_BP {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    Ok(())
}

fn validate_registration_request(
    request: &CapabilityRegistrationRequest,
) -> Result<(), GrowthRegistryError> {
    if request.capability_token == 0
        || request.scope_ref == 0
        || request.parent_event_id == 0
        || request.created_at_ns == 0
    {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.expires_at_ns != 0 && request.expires_at_ns < request.created_at_ns {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.confidence_bp > MAX_GROWTH_CONFIDENCE_BP {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.impact == CorrectionImpact::IdentitySlot {
        return Err(GrowthRegistryError::InvalidImpact);
    }
    if request.audit_class != ContextAuditClass::CapabilityGap {
        return Err(GrowthRegistryError::InvalidAudit);
    }
    validate_channel_impact(request.impact, request.channel)?;
    validate_evidence_refs(&request.evidence_refs, true)?;
    validate_plasticity(&request.plasticity)?;
    Ok(())
}

fn validate_proposal_request(
    request: &GrowthCorrectionProposalRequest,
) -> Result<(), GrowthRegistryError> {
    if request.scope_ref == 0 || request.parent_event_id == 0 || request.created_at_ns == 0 {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.expires_at_ns != 0 && request.expires_at_ns < request.created_at_ns {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.confidence_bp > MAX_GROWTH_CONFIDENCE_BP {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    if request.impact == CorrectionImpact::IdentitySlot {
        return Err(GrowthRegistryError::InvalidImpact);
    }
    if request.audit_class != ContextAuditClass::CapabilityGap {
        return Err(GrowthRegistryError::InvalidAudit);
    }
    validate_channel_impact(request.impact, request.channel)?;
    validate_evidence_refs(&request.evidence_refs, true)?;
    Ok(())
}

fn validate_observation_request(
    request: &GrowthObservationRequest,
) -> Result<(), GrowthRegistryError> {
    if request.observed_at_ns == 0 {
        return Err(GrowthRegistryError::InvalidEntry);
    }
    validate_evidence_refs(&request.evidence_refs, true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_registration() -> CapabilityRegistrationRequest {
        CapabilityRegistrationRequest {
            domain: CapabilityDomain::Skill,
            capability_token: 101,
            trigger: CorrectionTrigger::TaskFailure,
            audit_class: ContextAuditClass::CapabilityGap,
            channel: CorrectionChannel::SlowConsolidation,
            impact: CorrectionImpact::CapabilityDomain,
            scope_ref: 20_001,
            task_code: 12,
            condition_code: 3,
            evidence_refs: vec![11, 12],
            parent_event_id: 901,
            confidence_bp: 6_000,
            versions: ProvenanceVersionBundle {
                schema_version: GROWTH_REGISTRY_SCHEMA_VERSION,
                protocol_version: 1,
                prompt_version: 1,
                model_version: 7,
                eval_set_version: 2,
                snapshot_fingerprint: 42,
            },
            failure_code: 5,
            resource_code: 2,
            created_at_ns: 1_000,
            expires_at_ns: 0,
            plasticity: PlasticityProfile {
                window_start_ns: 0,
                high_efficiency_until_ns: 10_000,
                decay_curve_code: 1,
                compensation_bp: 1_500,
                recovery_path_code: 3,
            },
        }
    }

    fn observation() -> GrowthObservationRequest {
        GrowthObservationRequest {
            task_code: 12,
            condition_code: 3,
            versions: ProvenanceVersionBundle {
                schema_version: GROWTH_REGISTRY_SCHEMA_VERSION,
                protocol_version: 1,
                prompt_version: 1,
                model_version: 7,
                eval_set_version: 2,
                snapshot_fingerprint: 42,
            },
            evidence_refs: vec![21],
            result: ObservationResult::Failure,
            error_code: 5,
            recurrence_ref: 77,
            migration_ref: 0,
            observed_at_ns: 2_000,
        }
    }

    fn proposal_request() -> GrowthCorrectionProposalRequest {
        GrowthCorrectionProposalRequest {
            trigger: CorrectionTrigger::TaskFailure,
            audit_class: ContextAuditClass::CapabilityGap,
            channel: CorrectionChannel::SlowConsolidation,
            impact: CorrectionImpact::CapabilityDomain,
            scope_ref: 30_001,
            task_code: 12,
            condition_code: 3,
            evidence_refs: vec![401],
            parent_event_id: 901,
            confidence_bp: 5_000,
            versions: base_registration().versions,
            failure_code: 5,
            resource_code: 2,
            created_at_ns: 3_000,
            expires_at_ns: 0,
        }
    }

    fn advance_to_proposed(
        registry: &mut GrowthRegistry,
        domain: CapabilityDomain,
        token: u32,
    ) -> GrowthCorrectionEvent {
        let latest = registry.get(domain, token).unwrap().latest_seq;
        registry
            .collect_evidence(latest, vec![11, 12], 2_000)
            .unwrap();
        registry
            .propose_correction(domain, token, proposal_request())
            .unwrap()
    }

    fn advance_to_validating(
        registry: &mut GrowthRegistry,
        domain: CapabilityDomain,
        token: u32,
    ) -> GrowthCorrectionEvent {
        let latest = registry.get(domain, token).unwrap().latest_seq;
        registry.begin_validation(latest, 2_500).unwrap()
    }

    #[test]
    fn empty_registry_is_default_and_exposes_bounded_codes() {
        let registry = GrowthRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
        assert_eq!(registry.event_len(), 0);
        assert_eq!(registry.sample_len(), 0);

        for code in 0..GROWTH_DOMAIN_COUNT as u16 {
            assert!(CapabilityDomain::from_code(code).is_some());
        }
        for code in 0..GROWTH_TRIGGER_COUNT as u16 {
            assert!(CorrectionTrigger::from_code(code).is_some());
        }
        for code in 0..GROWTH_AUDIT_CLASS_COUNT as u16 {
            assert!(ContextAuditClass::from_code(code).is_some());
        }
    }

    #[test]
    fn valid_registration_records_candidate_and_event() {
        let mut registry = GrowthRegistry::new();
        let entry = registry.register_capability(base_registration()).unwrap();
        assert_eq!(entry.status, CapabilityStatus::CandidateHeld);
        assert_eq!(entry.registration_seq, 1);
        assert_eq!(entry.sample_count, 0);
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.event_len(), 1);

        let event = registry.event(1).unwrap();
        assert_eq!(event.stage, CorrectionStage::Triggered);
        assert_eq!(event.audit_class, ContextAuditClass::CapabilityGap);
    }

    #[test]
    fn observation_counts_samples_recurrences_and_rejections() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();

        let sample = registry
            .add_observation(CapabilityDomain::Skill, 101, observation())
            .unwrap();
        assert_eq!(sample.seq, 2);
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.sample_count, 1);
        assert_eq!(entry.recurrence_count, 1);
        assert_eq!(entry.counter_sample_count, 0);

        let mut rejected = observation();
        rejected.result = ObservationResult::Rejected;
        rejected.recurrence_ref = 0;
        registry
            .add_observation(CapabilityDomain::Skill, 101, rejected)
            .unwrap();
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.sample_count, 2);
        assert_eq!(entry.counter_sample_count, 1);
        assert_eq!(entry.recurrence_count, 1);
    }

    #[test]
    fn invalid_registration_inputs_are_closed() {
        let mut registry = GrowthRegistry::new();

        let mut missing_token = base_registration();
        missing_token.capability_token = 0;
        assert_eq!(
            registry.register_capability(missing_token).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );

        let mut non_capability_gap = base_registration();
        non_capability_gap.audit_class = ContextAuditClass::ResourceShortage;
        assert_eq!(
            registry.register_capability(non_capability_gap).err(),
            Some(GrowthRegistryError::InvalidAudit)
        );

        let mut identity_slot = base_registration();
        identity_slot.impact = CorrectionImpact::IdentitySlot;
        assert_eq!(
            registry.register_capability(identity_slot).err(),
            Some(GrowthRegistryError::InvalidImpact)
        );

        let mut bad_time = base_registration();
        bad_time.expires_at_ns = 500;
        assert_eq!(
            registry.register_capability(bad_time).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );

        let mut overconfidence = base_registration();
        overconfidence.confidence_bp = 10_001;
        assert_eq!(
            registry.register_capability(overconfidence).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );

        let mut duplicate_evidence = base_registration();
        duplicate_evidence.evidence_refs = vec![11, 11];
        assert_eq!(
            registry.register_capability(duplicate_evidence).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );

        registry.register_capability(base_registration()).unwrap();
        assert_eq!(
            registry.register_capability(base_registration()).err(),
            Some(GrowthRegistryError::DuplicateToken)
        );
    }

    #[test]
    fn channel_matches_impact_scope_and_current_task_accepts_without_slow_samples() {
        let mut registry = GrowthRegistry::new();
        let mut immediate = base_registration();
        immediate.capability_token = 104;
        immediate.impact = CorrectionImpact::CurrentTask;
        immediate.channel = CorrectionChannel::Immediate;
        immediate.scope_ref = 20_004;
        immediate.parent_event_id = 904;
        registry.register_capability(immediate).unwrap();
        let latest = registry
            .get(CapabilityDomain::Skill, 104)
            .unwrap()
            .latest_seq;
        registry
            .collect_evidence(latest, vec![11, 12], 2_000)
            .unwrap();
        let mut immediate_proposal = proposal_request();
        immediate_proposal.impact = CorrectionImpact::CurrentTask;
        immediate_proposal.channel = CorrectionChannel::Immediate;
        immediate_proposal.scope_ref = 20_004;
        immediate_proposal.parent_event_id = 904;
        registry
            .propose_correction(CapabilityDomain::Skill, 104, immediate_proposal)
            .unwrap();
        let validating = advance_to_validating(&mut registry, CapabilityDomain::Skill, 104);

        let accepted = registry.accept_correction(validating.seq, 3_000).unwrap();
        assert_eq!(accepted.stage, CorrectionStage::Accepted);
        assert_eq!(accepted.channel, CorrectionChannel::Immediate);
        assert_eq!(
            registry.get(CapabilityDomain::Skill, 104).unwrap().status,
            CapabilityStatus::Validated
        );

        let mut mismatched_task = base_registration();
        mismatched_task.impact = CorrectionImpact::CurrentTask;
        mismatched_task.channel = CorrectionChannel::SlowConsolidation;
        mismatched_task.capability_token = 105;
        mismatched_task.scope_ref = 20_005;
        mismatched_task.parent_event_id = 905;
        assert_eq!(
            registry.register_capability(mismatched_task).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        let mut mismatched_domain = base_registration();
        mismatched_domain.channel = CorrectionChannel::Immediate;
        mismatched_domain.capability_token = 106;
        mismatched_domain.scope_ref = 20_006;
        mismatched_domain.parent_event_id = 906;
        assert_eq!(
            registry.register_capability(mismatched_domain).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn slow_correction_requires_repeated_samples_before_acceptance() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 101);
        let validating = advance_to_validating(&mut registry, CapabilityDomain::Skill, 101);

        registry
            .add_observation(CapabilityDomain::Skill, 101, observation())
            .unwrap();
        assert_eq!(
            registry.accept_correction(validating.seq, 3_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        let mut second = observation();
        second.evidence_refs = vec![22];
        second.result = ObservationResult::Success;
        registry
            .add_observation(CapabilityDomain::Skill, 101, second)
            .unwrap();
        let accepted = registry.accept_correction(validating.seq, 4_000).unwrap();
        assert_eq!(accepted.stage, CorrectionStage::Accepted);
        assert_eq!(accepted.channel, CorrectionChannel::SlowConsolidation);
    }

    #[test]
    fn outside_high_efficiency_window_raises_sample_requirement_without_closing() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 101);
        let validating = advance_to_validating(&mut registry, CapabilityDomain::Skill, 101);

        let mut first = observation();
        first.result = ObservationResult::Success;
        registry
            .add_observation(CapabilityDomain::Skill, 101, first)
            .unwrap();
        let mut second = observation();
        second.evidence_refs = vec![22];
        second.result = ObservationResult::Success;
        second.observed_at_ns = 9_000;
        registry
            .add_observation(CapabilityDomain::Skill, 101, second)
            .unwrap();

        assert_eq!(
            registry.accept_correction(validating.seq, 15_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );
        assert_eq!(
            registry
                .get(CapabilityDomain::Skill, 101)
                .unwrap()
                .window_state_at(15_000),
            PlasticityWindowState::OutsideHighEfficiency
        );

        let mut third = observation();
        third.evidence_refs = vec![23];
        third.result = ObservationResult::Success;
        third.observed_at_ns = 14_000;
        registry
            .add_observation(CapabilityDomain::Skill, 101, third)
            .unwrap();
        let accepted = registry.accept_correction(validating.seq, 15_000).unwrap();
        assert_eq!(accepted.stage, CorrectionStage::Accepted);
    }

    #[test]
    fn version_change_requires_a_matching_recheck_sample_before_acceptance() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 101);
        let validating = advance_to_validating(&mut registry, CapabilityDomain::Skill, 101);

        let mut changed = observation();
        changed.versions.model_version = 8;
        changed.evidence_refs = vec![21];
        registry
            .add_observation(CapabilityDomain::Skill, 101, changed)
            .unwrap();
        assert_eq!(
            registry
                .get(CapabilityDomain::Skill, 101)
                .unwrap()
                .version_mismatch_count,
            1
        );
        assert_eq!(
            registry.accept_correction(validating.seq, 3_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        let mut matching = observation();
        matching.evidence_refs = vec![22];
        matching.result = ObservationResult::Success;
        registry
            .add_observation(CapabilityDomain::Skill, 101, matching)
            .unwrap();
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.version_match_count, 1);
        assert!(registry.accept_correction(validating.seq, 4_000).is_ok());
    }

    #[test]
    fn longitudinal_samples_track_migration_and_version_alignment() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();

        let mut migrated = observation();
        migrated.task_code = 77;
        migrated.migration_ref = 909;
        registry
            .add_observation(CapabilityDomain::Skill, 101, migrated)
            .unwrap();
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.migration_sample_count, 1);
        assert_eq!(entry.version_match_count, 1);

        let mut changed = observation();
        changed.versions.eval_set_version = 9;
        registry
            .add_observation(CapabilityDomain::Skill, 101, changed)
            .unwrap();
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.version_mismatch_count, 1);
        assert_eq!(entry.migration_sample_count, 1);
    }

    #[test]
    fn plasticity_profile_rejects_inverted_window_and_bounds_compensation() {
        let mut registry = GrowthRegistry::new();
        let mut inverted = base_registration();
        inverted.plasticity.window_start_ns = 20_000;
        inverted.plasticity.high_efficiency_until_ns = 1_000;
        assert_eq!(
            registry.register_capability(inverted).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );

        let mut over_compensated = base_registration();
        over_compensated.plasticity.compensation_bp = 10_001;
        assert_eq!(
            registry.register_capability(over_compensated).err(),
            Some(GrowthRegistryError::InvalidEntry)
        );
    }

    #[test]
    fn illegal_lifecycle_transitions_are_closed() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();

        assert_eq!(
            registry.begin_validation(1, 2_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );
        assert_eq!(
            registry.accept_correction(1, 2_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        registry.collect_evidence(1, vec![11, 12], 2_000).unwrap();
        assert_eq!(
            registry.accept_correction(2, 2_500).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        registry
            .propose_correction(CapabilityDomain::Skill, 101, proposal_request())
            .unwrap();
        assert_eq!(
            registry.accept_correction(3, 3_000).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );

        let validating = registry.begin_validation(3, 3_500).unwrap();
        let held = registry
            .hold_correction(CapabilityDomain::Skill, 101, 4_000)
            .unwrap();
        assert_eq!(validating.stage, CorrectionStage::Validating);
        assert_eq!(held.stage, CorrectionStage::Held);
        assert_eq!(
            registry.begin_validation(held.seq, 4_500).err(),
            Some(GrowthRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn observations_require_existing_capability_and_valid_evidence() {
        let mut registry = GrowthRegistry::new();
        assert_eq!(
            registry
                .add_observation(CapabilityDomain::Skill, 999, observation())
                .err(),
            Some(GrowthRegistryError::UnknownCapability)
        );

        registry.register_capability(base_registration()).unwrap();
        let mut missing_evidence = observation();
        missing_evidence.evidence_refs = Vec::new();
        assert_eq!(
            registry
                .add_observation(CapabilityDomain::Skill, 101, missing_evidence)
                .err(),
            Some(GrowthRegistryError::InvalidEntry)
        );
    }

    #[test]
    fn counter_and_rollback_keep_audit_history() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 101);
        let validating = advance_to_validating(&mut registry, CapabilityDomain::Skill, 101);

        let counter = registry
            .counter_correction(validating.seq, vec![31, 32], 3_000)
            .unwrap();
        assert_eq!(counter.stage, CorrectionStage::Countered);
        assert_eq!(counter.counter_seq, validating.seq);
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.status, CapabilityStatus::Countered);
        assert_eq!(entry.counter_seq, counter.seq);
        assert_eq!(entry.counter_sample_count, 1);

        let rollback = registry
            .rollback_correction(CapabilityDomain::Skill, 101, counter.seq, 4_000)
            .unwrap();
        assert_eq!(rollback.stage, CorrectionStage::RolledBack);
        assert_eq!(rollback.rollback_to_seq, counter.seq);
        let entry = registry.get(CapabilityDomain::Skill, 101).unwrap();
        assert_eq!(entry.status, CapabilityStatus::RolledBack);
        assert_eq!(entry.rollback_to_seq, counter.seq);

        assert_eq!(
            registry
                .rollback_correction(CapabilityDomain::Skill, 101, 999, 5_000)
                .err(),
            Some(GrowthRegistryError::UnknownSequence)
        );
    }

    #[test]
    fn duplicate_sequence_is_rejected_on_restore_style_replay() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        assert_eq!(registry.next_seq, 2);

        let mut duplicate = registry.event(1).unwrap().clone();
        duplicate.seq = 1;
        assert_eq!(
            registry.record_event(duplicate).err(),
            Some(GrowthRegistryError::DuplicateSequence)
        );
    }

    #[test]
    fn all_closed_enums_round_trip_through_codes() {
        for code in 0..GROWTH_DOMAIN_COUNT as u16 {
            let value = CapabilityDomain::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_TRIGGER_COUNT as u16 {
            let value = CorrectionTrigger::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_AUDIT_CLASS_COUNT as u16 {
            let value = ContextAuditClass::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_CHANNEL_COUNT as u16 {
            let value = CorrectionChannel::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_STAGE_COUNT as u16 {
            let value = CorrectionStage::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_IMPACT_COUNT as u16 {
            let value = CorrectionImpact::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_OBSERVATION_RESULT_COUNT as u16 {
            let value = ObservationResult::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
        for code in 0..GROWTH_STATUS_COUNT as u16 {
            let value = CapabilityStatus::from_code(code).unwrap();
            assert_eq!(value.code(), code);
        }
    }

    fn registration_for(index: u32) -> CapabilityRegistrationRequest {
        let mut request = base_registration();
        request.domain =
            CapabilityDomain::from_code((index % GROWTH_DOMAIN_COUNT as u32) as u16).unwrap();
        request.capability_token = 1_000 + index;
        request.scope_ref = 20_000 + u64::from(index);
        request.evidence_refs = vec![100 + u64::from(index)];
        request.parent_event_id = 900 + u64::from(index);
        request.created_at_ns = 1_000 + u64::from(index);
        request.trigger =
            CorrectionTrigger::from_code((index % GROWTH_TRIGGER_COUNT as u32) as u16).unwrap();
        request.task_code = index as u16;
        request.condition_code = index as u16;
        request.failure_code = index as u16;
        request.resource_code = index as u16;
        request
    }

    #[test]
    fn registry_and_event_and_sample_capacities_are_bounded() {
        let mut registry = GrowthRegistry::new();
        for index in 0..MAX_GROWTH_CAPABILITIES as u32 {
            registry
                .register_capability(registration_for(index))
                .unwrap();
        }
        assert_eq!(
            registry.register_capability(registration_for(32)).err(),
            Some(GrowthRegistryError::Capacity)
        );

        for entry in registry.entries() {
            let domain = entry.request.domain;
            let token = entry.request.capability_token;
            let latest = entry.latest_seq;
            registry.collect_evidence(latest, vec![401], 4_000).unwrap();
            registry
                .propose_correction(domain, token, proposal_request())
                .unwrap();
            let latest = registry.get(domain, token).unwrap().latest_seq;
            registry.begin_validation(latest, 4_500).unwrap();
        }
        let first = registry.entries()[0].clone();
        assert_eq!(
            registry
                .collect_evidence(first.latest_seq, vec![402], 5_000)
                .err(),
            Some(GrowthRegistryError::Capacity)
        );

        let mut sample_registry = GrowthRegistry::new();
        sample_registry
            .register_capability(registration_for(0))
            .unwrap();
        for _ in 0..MAX_GROWTH_OBSERVATION_SAMPLES {
            sample_registry
                .add_observation(CapabilityDomain::Goal, 1_000, observation())
                .unwrap();
        }
        assert_eq!(
            sample_registry
                .add_observation(CapabilityDomain::Goal, 1_000, observation())
                .err(),
            Some(GrowthRegistryError::Capacity)
        );
    }

    #[test]
    fn non_capability_gap_audits_cannot_register_capability() {
        let mut registry = GrowthRegistry::new();
        for code in 1..GROWTH_AUDIT_CLASS_COUNT as u16 {
            let mut request = base_registration();
            request.audit_class = ContextAuditClass::from_code(code).unwrap();
            assert_eq!(
                registry.register_capability(request).err(),
                Some(GrowthRegistryError::InvalidAudit)
            );
        }
    }

    #[test]
    fn terminal_hold_reject_expire_events_are_recorded() {
        let mut registry = GrowthRegistry::new();
        registry.register_capability(base_registration()).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 101);
        let hold = registry
            .hold_correction(CapabilityDomain::Skill, 101, 3_000)
            .unwrap();
        assert_eq!(hold.stage, CorrectionStage::Held);
        assert_eq!(
            registry.get(CapabilityDomain::Skill, 101).unwrap().status,
            CapabilityStatus::CandidateHeld
        );

        let mut reject_registration = base_registration();
        reject_registration.capability_token = 102;
        reject_registration.scope_ref = 20_002;
        reject_registration.parent_event_id = 902;
        registry.register_capability(reject_registration).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 102);
        let reject = registry
            .reject_correction(CapabilityDomain::Skill, 102, 4_000)
            .unwrap();
        assert_eq!(reject.stage, CorrectionStage::Rejected);
        assert_eq!(
            registry.get(CapabilityDomain::Skill, 102).unwrap().status,
            CapabilityStatus::Rejected
        );

        let mut expire_registration = base_registration();
        expire_registration.capability_token = 103;
        expire_registration.scope_ref = 20_003;
        expire_registration.parent_event_id = 903;
        registry.register_capability(expire_registration).unwrap();
        advance_to_proposed(&mut registry, CapabilityDomain::Skill, 103);
        let expire = registry
            .expire_entry(CapabilityDomain::Skill, 103, 5_000)
            .unwrap();
        assert_eq!(expire.stage, CorrectionStage::Expired);
        assert_eq!(
            registry.get(CapabilityDomain::Skill, 103).unwrap().status,
            CapabilityStatus::Expired
        );
    }

    #[test]
    fn restore_replays_entries_events_and_samples_deterministically() {
        let mut source = GrowthRegistry::new();
        source.register_capability(base_registration()).unwrap();
        source
            .add_observation(CapabilityDomain::Skill, 101, observation())
            .unwrap();
        let proposal = GrowthCorrectionProposalRequest {
            trigger: CorrectionTrigger::OtherDisagreement,
            audit_class: ContextAuditClass::CapabilityGap,
            channel: CorrectionChannel::SlowConsolidation,
            impact: CorrectionImpact::CapabilityDomain,
            scope_ref: 20_001,
            task_code: 12,
            condition_code: 3,
            evidence_refs: vec![51],
            parent_event_id: 901,
            confidence_bp: 5_000,
            versions: base_registration().versions,
            failure_code: 5,
            resource_code: 2,
            created_at_ns: 3_000,
            expires_at_ns: 0,
        };
        source.collect_evidence(1, vec![11, 12], 2_000).unwrap();
        source
            .propose_correction(CapabilityDomain::Skill, 101, proposal)
            .unwrap();
        let validating = source
            .begin_validation(
                source.get(CapabilityDomain::Skill, 101).unwrap().latest_seq,
                3_500,
            )
            .unwrap();
        let counter = source
            .counter_correction(validating.seq, vec![61], 4_000)
            .unwrap();
        source
            .rollback_correction(CapabilityDomain::Skill, 101, counter.seq, 5_000)
            .unwrap();

        let mut restored = GrowthRegistry::new();
        restored
            .restore(source.entries(), source.events(), source.samples())
            .unwrap();

        assert_eq!(restored.entries(), source.entries());
        assert_eq!(restored.events(), source.events());
        assert_eq!(restored.samples(), source.samples());
        assert_eq!(restored.next_seq, source.next_seq);
    }
}
