//! Numeric, bounded stable provenance contracts for M42a.
//!
//! This module owns no files, publishers, runtime write handles, natural-language
//! text, network APIs, or psychological labels. It defines closed enums and an
//! in-memory ledger that storage adapters can serialize deterministically.

use std::collections::BTreeMap;

pub const STABLE_PROVENANCE_SCHEMA_VERSION: u16 = 1;
pub const MAX_STABLE_EVIDENCE_REFS: usize = 8;
pub const MAX_STABLE_PRIOR_REGISTRATIONS: usize = 32;
pub const MAX_STABLE_PRIOR_TERMINAL_EVENTS: usize = 8;
pub const MAX_STABLE_CONFIDENCE_BP: u16 = 10_000;
pub const STABLE_SOURCE_COUNT: usize = 14;
pub const STABLE_CHANNEL_COUNT: usize = 5;
pub const STABLE_DISPOSITION_COUNT: usize = 10;
pub const STABLE_DOMAIN_COUNT: usize = 4;
pub const STABLE_LEGACY_SOURCE_COUNT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableProvenanceError {
    InvalidEvent,
    DuplicateSequence,
    UnknownSequence,
    InvalidTransition,
    UnknownPrior,
    Capacity,
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableProvenanceSource {
    LegacyMemoryV1 = 0,
    LegacyMemoryV2 = 1,
    LegacyMemoryV3 = 2,
    RuntimeNative = 3,
    RuntimeMaintenance = 4,
    PriorRegistration = 5,
    ScriptedAdapter = 6,
    ReplayAdapter = 7,
    LanguageUserExpression = 8,
    LanguageToolResult = 9,
    LanguageDocument = 10,
    LanguageWebPage = 11,
    LanguageOtherMessage = 12,
    LanguageScriptedTest = 13,
    /// M48.1: provenance of a candidate admitted through the deferred
    /// out-of-process protocol. Additive code; the default lane never writes
    /// it, so no existing row decodes differently.
    OutOfProcessAdapter = 14,
}

impl StableProvenanceSource {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::LegacyMemoryV1,
            1 => Self::LegacyMemoryV2,
            2 => Self::LegacyMemoryV3,
            3 => Self::RuntimeNative,
            4 => Self::RuntimeMaintenance,
            5 => Self::PriorRegistration,
            6 => Self::ScriptedAdapter,
            7 => Self::ReplayAdapter,
            8 => Self::LanguageUserExpression,
            9 => Self::LanguageToolResult,
            10 => Self::LanguageDocument,
            11 => Self::LanguageWebPage,
            12 => Self::LanguageOtherMessage,
            13 => Self::LanguageScriptedTest,
            14 => Self::OutOfProcessAdapter,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableScopeKind {
    CurrentTick = 0,
    ActiveGoal = 1,
    Evidence = 2,
    MaintenanceWindow = 3,
    LegacyUnspecified = 4,
}

impl StableScopeKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::CurrentTick,
            1 => Self::ActiveGoal,
            2 => Self::Evidence,
            3 => Self::MaintenanceWindow,
            4 => Self::LegacyUnspecified,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableDomain {
    Goal = 0,
    Capability = 1,
    Experience = 2,
    General = 3,
}

impl StableDomain {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Goal,
            1 => Self::Capability,
            2 => Self::Experience,
            3 => Self::General,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StablePriorKind {
    None = 0,
    Fact = 1,
    Skill = 2,
    LanguageStyle = 3,
    SocialNorm = 4,
    DefenseStrategy = 5,
    SelfDescription = 6,
}

impl StablePriorKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Fact,
            2 => Self::Skill,
            3 => Self::LanguageStyle,
            4 => Self::SocialNorm,
            5 => Self::DefenseStrategy,
            6 => Self::SelfDescription,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StablePriorStatus {
    Registered = 0,
    Held = 1,
    Rejected = 2,
    Expired = 3,
    Countered = 4,
    RolledBack = 5,
}

impl StablePriorStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Registered,
            1 => Self::Held,
            2 => Self::Rejected,
            3 => Self::Expired,
            4 => Self::Countered,
            5 => Self::RolledBack,
            _ => return None,
        })
    }

    pub fn from_disposition(disposition: StableProvenanceDisposition) -> Option<Self> {
        Some(match disposition {
            StableProvenanceDisposition::RegisteredPrior => Self::Registered,
            StableProvenanceDisposition::Held => Self::Held,
            StableProvenanceDisposition::Rejected => Self::Rejected,
            StableProvenanceDisposition::Expired => Self::Expired,
            StableProvenanceDisposition::Countered => Self::Countered,
            StableProvenanceDisposition::RolledBack => Self::RolledBack,
            StableProvenanceDisposition::Accepted
            | StableProvenanceDisposition::Deduplicated
            | StableProvenanceDisposition::Consolidated
            | StableProvenanceDisposition::LegacyEffective => return None,
        })
    }

    pub const fn disposition(self) -> StableProvenanceDisposition {
        match self {
            Self::Registered => StableProvenanceDisposition::RegisteredPrior,
            Self::Held => StableProvenanceDisposition::Held,
            Self::Rejected => StableProvenanceDisposition::Rejected,
            Self::Expired => StableProvenanceDisposition::Expired,
            Self::Countered => StableProvenanceDisposition::Countered,
            Self::RolledBack => StableProvenanceDisposition::RolledBack,
        }
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableCorrectionChannel {
    LegacyMigration = 0,
    RuntimeNative = 1,
    ImmediateCorrection = 2,
    SlowConsolidation = 3,
    PriorInitialization = 4,
}

impl StableCorrectionChannel {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::LegacyMigration,
            1 => Self::RuntimeNative,
            2 => Self::ImmediateCorrection,
            3 => Self::SlowConsolidation,
            4 => Self::PriorInitialization,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableProvenanceDisposition {
    LegacyEffective = 0,
    RegisteredPrior = 1,
    Held = 2,
    Rejected = 3,
    Expired = 4,
    Countered = 5,
    Accepted = 6,
    RolledBack = 7,
    Consolidated = 8,
    Deduplicated = 9,
}

impl StableProvenanceDisposition {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::LegacyEffective,
            1 => Self::RegisteredPrior,
            2 => Self::Held,
            3 => Self::Rejected,
            4 => Self::Expired,
            5 => Self::Countered,
            6 => Self::Accepted,
            7 => Self::RolledBack,
            8 => Self::Consolidated,
            9 => Self::Deduplicated,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableTargetKind {
    None = 0,
    Memory = 1,
    Prior = 2,
}

impl StableTargetKind {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Memory,
            2 => Self::Prior,
            _ => return None,
        })
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableGateReason {
    None = 0,
    KindNotEnabled = 1,
    MissingEvidence = 2,
    SnapshotExpired = 3,
    TtlExpired = 4,
    DuplicateExperience = 5,
    InvalidRelation = 6,
    UnknownEnvelope = 7,
    AlreadyTerminal = 8,
    RollbackTargetMissing = 9,
    RollbackMismatch = 10,
    MissingCounterEvidence = 11,
    CorruptedJournal = 12,
}

impl StableGateReason {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::KindNotEnabled,
            2 => Self::MissingEvidence,
            3 => Self::SnapshotExpired,
            4 => Self::TtlExpired,
            5 => Self::DuplicateExperience,
            6 => Self::InvalidRelation,
            7 => Self::UnknownEnvelope,
            8 => Self::AlreadyTerminal,
            9 => Self::RollbackTargetMissing,
            10 => Self::RollbackMismatch,
            11 => Self::MissingCounterEvidence,
            12 => Self::CorruptedJournal,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StableProvenanceEvent {
    pub seq: u64,
    pub envelope_id: u64,
    pub rollback_id: u64,
    pub source: StableProvenanceSource,
    pub protocol_version: u16,
    pub schema_version: u16,
    pub prompt_version: u16,
    pub model_version: u64,
    pub input_snapshot_fingerprint: u64,
    pub parent_event_id: u32,
    pub primary_evidence_id: u64,
    pub evidence_refs: Vec<u64>,
    pub scope_kind: StableScopeKind,
    pub scope_ref: u64,
    pub domain: StableDomain,
    pub prior_kind: StablePriorKind,
    pub channel: StableCorrectionChannel,
    pub disposition: StableProvenanceDisposition,
    pub reason_code: StableGateReason,
    pub confidence_bp: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub counter_seq: u64,
    pub rollback_to_seq: u64,
    pub target_kind: StableTargetKind,
    pub target_id: u64,
}

impl StableProvenanceEvent {
    pub fn validate(&self) -> Result<(), StableProvenanceError> {
        if self.seq == 0
            || self.schema_version != STABLE_PROVENANCE_SCHEMA_VERSION
            || self.confidence_bp > 10_000
            || self.evidence_refs.len() > MAX_STABLE_EVIDENCE_REFS
        {
            return Err(StableProvenanceError::InvalidEvent);
        }
        let mut seen = Vec::with_capacity(self.evidence_refs.len());
        for evidence_id in &self.evidence_refs {
            if *evidence_id == 0 || seen.contains(evidence_id) {
                return Err(StableProvenanceError::InvalidEvent);
            }
            seen.push(*evidence_id);
        }
        if let Some(first) = self.evidence_refs.first() {
            if self.primary_evidence_id != *first {
                return Err(StableProvenanceError::InvalidEvent);
            }
        }
        let evidence_exempt_channel = matches!(
            self.channel,
            StableCorrectionChannel::LegacyMigration | StableCorrectionChannel::SlowConsolidation
        );
        if self.evidence_refs.is_empty()
            && !evidence_exempt_channel
            && self.prior_kind == StablePriorKind::None
            && self.disposition != StableProvenanceDisposition::RolledBack
        {
            return Err(StableProvenanceError::InvalidEvent);
        }
        if self.scope_kind != StableScopeKind::LegacyUnspecified && self.scope_ref == 0 {
            return Err(StableProvenanceError::InvalidEvent);
        }
        if self.target_kind == StableTargetKind::Memory && self.target_id == 0 {
            return Err(StableProvenanceError::InvalidEvent);
        }
        Ok(())
    }

    pub fn to_csv_line(&self) -> String {
        let mut line = String::from("P,");
        let mut values = vec![
            self.seq.to_string(),
            self.envelope_id.to_string(),
            self.rollback_id.to_string(),
            self.source.code().to_string(),
            self.protocol_version.to_string(),
            self.schema_version.to_string(),
            self.prompt_version.to_string(),
            self.model_version.to_string(),
            self.input_snapshot_fingerprint.to_string(),
            self.parent_event_id.to_string(),
            self.primary_evidence_id.to_string(),
            self.evidence_refs.len().to_string(),
        ];
        for index in 0..MAX_STABLE_EVIDENCE_REFS {
            values.push(
                self.evidence_refs
                    .get(index)
                    .map(u64::to_string)
                    .unwrap_or_else(|| "0".to_string()),
            );
        }
        values.extend([
            self.scope_kind.code().to_string(),
            self.scope_ref.to_string(),
            self.domain.code().to_string(),
            self.prior_kind.code().to_string(),
            self.channel.code().to_string(),
            self.disposition.code().to_string(),
            self.reason_code.code().to_string(),
            self.confidence_bp.to_string(),
            self.created_at_ns.to_string(),
            self.expires_at_ns.to_string(),
            self.counter_seq.to_string(),
            self.rollback_to_seq.to_string(),
            self.target_kind.code().to_string(),
            self.target_id.to_string(),
        ]);
        line.push_str(&values.join(","));
        line
    }

    pub fn parse_csv_line(line: &str) -> Result<Self, StableProvenanceError> {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 35 || fields[0] != "P" {
            return Err(StableProvenanceError::InvalidEvent);
        }
        let parse_u16 = |index: usize| {
            fields[index]
                .parse::<u16>()
                .map_err(|_| StableProvenanceError::InvalidEvent)
        };
        let parse_u32 = |index: usize| {
            fields[index]
                .parse::<u32>()
                .map_err(|_| StableProvenanceError::InvalidEvent)
        };
        let parse_u64 = |index: usize| {
            fields[index]
                .parse::<u64>()
                .map_err(|_| StableProvenanceError::InvalidEvent)
        };
        let evidence_count = parse_u64(12)? as usize;
        if evidence_count > MAX_STABLE_EVIDENCE_REFS {
            return Err(StableProvenanceError::InvalidEvent);
        }
        let mut evidence_refs = Vec::with_capacity(evidence_count);
        for index in 13..13 + MAX_STABLE_EVIDENCE_REFS {
            let evidence_id = parse_u64(index)?;
            if evidence_id != 0 {
                evidence_refs.push(evidence_id);
            }
        }
        if evidence_refs.len() != evidence_count {
            return Err(StableProvenanceError::InvalidEvent);
        }
        let event = Self {
            seq: parse_u64(1)?,
            envelope_id: parse_u64(2)?,
            rollback_id: parse_u64(3)?,
            source: StableProvenanceSource::from_code(parse_u16(4)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            protocol_version: parse_u16(5)?,
            schema_version: parse_u16(6)?,
            prompt_version: parse_u16(7)?,
            model_version: parse_u64(8)?,
            input_snapshot_fingerprint: parse_u64(9)?,
            parent_event_id: parse_u32(10)?,
            primary_evidence_id: parse_u64(11)?,
            evidence_refs,
            scope_kind: StableScopeKind::from_code(parse_u16(21)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            scope_ref: parse_u64(22)?,
            domain: StableDomain::from_code(parse_u16(23)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            prior_kind: StablePriorKind::from_code(parse_u16(24)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            channel: StableCorrectionChannel::from_code(parse_u16(25)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            disposition: StableProvenanceDisposition::from_code(parse_u16(26)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            reason_code: StableGateReason::from_code(parse_u16(27)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            confidence_bp: parse_u16(28)?,
            created_at_ns: parse_u64(29)?,
            expires_at_ns: parse_u64(30)?,
            counter_seq: parse_u64(31)?,
            rollback_to_seq: parse_u64(32)?,
            target_kind: StableTargetKind::from_code(parse_u16(33)?)
                .ok_or(StableProvenanceError::InvalidEvent)?,
            target_id: parse_u64(34)?,
        };
        event.validate()?;
        Ok(event)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StableProvenanceDimensionReport {
    pub total: u64,
    pub source_counts: [u64; STABLE_SOURCE_COUNT],
    pub channel_counts: [u64; STABLE_CHANNEL_COUNT],
    pub disposition_counts: [u64; STABLE_DISPOSITION_COUNT],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StableProvenanceQueueHygiene {
    pub capacity: u64,
    pub terminal_audit_capacity: u64,
    pub current_len: u64,
    pub active_len: u64,
    pub terminal_len: u64,
    pub pending: u64,
    pub held: u64,
    pub rejected: u64,
    pub expired: u64,
    pub countered: u64,
    pub rolled_back: u64,
    pub accepted: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StableProvenanceLearningHygiene {
    pub entries: u64,
    pub attempts: u64,
    pub updates: u64,
    pub duplicates: u64,
    pub fast_error_sum_bp: u64,
    pub fast_error_sample_count: u64,
    pub slow_error_sum_bp: u64,
    pub slow_error_sample_count: u64,
}

/// Integer-only hygiene observations. It intentionally has no weighted score,
/// maturity label, personality label, consciousness claim, or floating-point ratio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StableProvenanceHygieneReport {
    pub schema_version: u16,
    pub total_events: u64,
    pub next_seq: u64,
    pub source_counts: [u64; STABLE_SOURCE_COUNT],
    pub channel_counts: [u64; STABLE_CHANNEL_COUNT],
    pub disposition_counts: [u64; STABLE_DISPOSITION_COUNT],
    pub domain_reports: [StableProvenanceDimensionReport; STABLE_DOMAIN_COUNT],
    pub legacy_memory_counts: [u64; STABLE_LEGACY_SOURCE_COUNT],
    pub legacy_total: u64,
    pub legacy_zero_evidence: u64,
    pub zero_evidence_events: u64,
    pub migration_failures: u64,
    pub orphan_journal_events: u64,
    pub duplicate_experiences: u64,
    pub counter_adoptions: u64,
    pub counter_inconsistencies: u64,
    pub rollback_events: u64,
    pub rollback_success: u64,
    pub rollback_inconsistencies: u64,
    pub rollback_tombstones: u64,
    pub queue: StableProvenanceQueueHygiene,
    pub learning: StableProvenanceLearningHygiene,
}

impl StableProvenanceHygieneReport {
    pub fn from_events(events: &[StableProvenanceEvent]) -> Self {
        let mut ordered: Vec<&StableProvenanceEvent> = events.iter().collect();
        ordered.sort_by_key(|event| event.seq);
        let next_seq = ordered
            .last()
            .map_or(1, |event| event.seq.saturating_add(1));
        let mut report = Self {
            schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
            next_seq,
            ..Self::default()
        };
        let mut by_seq = BTreeMap::new();
        let mut accepted_memory_targets = std::collections::BTreeSet::new();
        let mut registered_prior_targets = std::collections::BTreeSet::new();

        for event in &ordered {
            report.total_events = report.total_events.saturating_add(1);
            report.source_counts[event.source.code() as usize] =
                report.source_counts[event.source.code() as usize].saturating_add(1);
            report.channel_counts[event.channel.code() as usize] =
                report.channel_counts[event.channel.code() as usize].saturating_add(1);
            report.disposition_counts[event.disposition.code() as usize] =
                report.disposition_counts[event.disposition.code() as usize].saturating_add(1);

            let domain = &mut report.domain_reports[event.domain.code() as usize];
            domain.total = domain.total.saturating_add(1);
            domain.source_counts[event.source.code() as usize] =
                domain.source_counts[event.source.code() as usize].saturating_add(1);
            domain.channel_counts[event.channel.code() as usize] =
                domain.channel_counts[event.channel.code() as usize].saturating_add(1);
            domain.disposition_counts[event.disposition.code() as usize] =
                domain.disposition_counts[event.disposition.code() as usize].saturating_add(1);

            if event.evidence_refs.is_empty() {
                report.zero_evidence_events = report.zero_evidence_events.saturating_add(1);
            }
            if matches!(
                event.source,
                StableProvenanceSource::LegacyMemoryV1
                    | StableProvenanceSource::LegacyMemoryV2
                    | StableProvenanceSource::LegacyMemoryV3
            ) {
                let legacy_index =
                    (event.source.code() - StableProvenanceSource::LegacyMemoryV1.code()) as usize;
                report.legacy_memory_counts[legacy_index] =
                    report.legacy_memory_counts[legacy_index].saturating_add(1);
                report.legacy_total = report.legacy_total.saturating_add(1);
                if event.evidence_refs.is_empty() {
                    report.legacy_zero_evidence = report.legacy_zero_evidence.saturating_add(1);
                }
            }
            if event.reason_code == StableGateReason::DuplicateExperience {
                report.duplicate_experiences = report.duplicate_experiences.saturating_add(1);
            }
            if event.disposition == StableProvenanceDisposition::Countered {
                report.counter_adoptions = report.counter_adoptions.saturating_add(1);
                if event.evidence_refs.is_empty() {
                    report.counter_inconsistencies =
                        report.counter_inconsistencies.saturating_add(1);
                }
            }
            if event.disposition == StableProvenanceDisposition::RolledBack {
                report.rollback_events = report.rollback_events.saturating_add(1);
            }
            if matches!(
                event.reason_code,
                StableGateReason::RollbackTargetMissing | StableGateReason::RollbackMismatch
            ) {
                report.rollback_inconsistencies = report.rollback_inconsistencies.saturating_add(1);
            }
            if matches!(
                event.disposition,
                StableProvenanceDisposition::Accepted
                    | StableProvenanceDisposition::LegacyEffective
            ) && event.target_kind == StableTargetKind::Memory
            {
                accepted_memory_targets.insert(event.target_id);
            }
            if event.disposition == StableProvenanceDisposition::RegisteredPrior
                && event.target_kind == StableTargetKind::Prior
            {
                registered_prior_targets.insert(event.target_id);
            }
            by_seq.insert(event.seq, *event);
        }

        for event in &ordered {
            let orphaned = match event.target_kind {
                StableTargetKind::None => false,
                StableTargetKind::Memory => !accepted_memory_targets.contains(&event.target_id),
                StableTargetKind::Prior => !registered_prior_targets.contains(&event.target_id),
            };
            if orphaned {
                report.orphan_journal_events = report.orphan_journal_events.saturating_add(1);
            }
            if event.disposition != StableProvenanceDisposition::RolledBack {
                continue;
            }
            let mut valid = event.target_kind != StableTargetKind::None
                && event.rollback_to_seq != 0
                && by_seq.get(&event.rollback_to_seq).is_some_and(|base| {
                    base.target_kind == event.target_kind
                        && base.target_id == event.target_id
                        && base.rollback_id == event.rollback_id
                        && matches!(
                            base.disposition,
                            StableProvenanceDisposition::Accepted
                                | StableProvenanceDisposition::LegacyEffective
                                | StableProvenanceDisposition::RegisteredPrior
                        )
                });
            if event.counter_seq != 0 {
                valid = valid
                    && by_seq.get(&event.counter_seq).is_some_and(|counter| {
                        counter.target_kind == event.target_kind
                            && counter.target_id == event.target_id
                            && counter.rollback_id == event.rollback_id
                            && matches!(
                                counter.disposition,
                                StableProvenanceDisposition::Countered
                                    | StableProvenanceDisposition::Accepted
                                    | StableProvenanceDisposition::LegacyEffective
                                    | StableProvenanceDisposition::RegisteredPrior
                            )
                    });
            }
            if valid {
                report.rollback_success = report.rollback_success.saturating_add(1);
            } else {
                report.rollback_inconsistencies = report.rollback_inconsistencies.saturating_add(1);
            }
        }
        report
    }

    pub fn apply_runtime_observations(
        &mut self,
        queue: StableProvenanceQueueHygiene,
        learning: StableProvenanceLearningHygiene,
        migration_failures: u64,
        rollback_tombstones: u64,
    ) {
        self.queue = queue;
        self.learning = learning;
        self.migration_failures = migration_failures;
        self.rollback_tombstones = rollback_tombstones;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StableProvenanceLedger {
    next_seq: u64,
    events: BTreeMap<u64, StableProvenanceEvent>,
    target_index: BTreeMap<(u16, u64), u64>,
    rollback_index: BTreeMap<u64, u64>,
}

impl StableProvenanceLedger {
    pub fn new() -> Self {
        Self {
            next_seq: 1,
            events: BTreeMap::new(),
            target_index: BTreeMap::new(),
            rollback_index: BTreeMap::new(),
        }
    }

    pub const fn next_seq(&self) -> u64 {
        self.next_seq
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn get(&self, seq: u64) -> Option<&StableProvenanceEvent> {
        self.events.get(&seq)
    }

    pub fn iter(&self) -> impl Iterator<Item = &StableProvenanceEvent> {
        self.events.values()
    }

    pub fn by_target(
        &self,
        target_kind: StableTargetKind,
        target_id: u64,
    ) -> Option<&StableProvenanceEvent> {
        self.events
            .get(self.target_index.get(&(target_kind.code(), target_id))?)
    }

    pub fn by_rollback_id(&self, rollback_id: u64) -> Option<&StableProvenanceEvent> {
        self.events.get(self.rollback_index.get(&rollback_id)?)
    }

    pub fn record(&mut self, event: StableProvenanceEvent) -> Result<u64, StableProvenanceError> {
        event.validate()?;
        if event.seq != self.next_seq || self.events.contains_key(&event.seq) {
            return Err(StableProvenanceError::DuplicateSequence);
        }
        let seq = event.seq;
        if event.rollback_id != 0 {
            self.rollback_index.insert(event.rollback_id, seq);
        }
        if event.target_kind != StableTargetKind::None {
            self.target_index
                .insert((event.target_kind.code(), event.target_id), seq);
        }
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or(StableProvenanceError::Capacity)?;
        self.events.insert(seq, event);
        Ok(seq)
    }

    pub fn restore(
        &mut self,
        events: Vec<StableProvenanceEvent>,
    ) -> Result<usize, StableProvenanceError> {
        let mut restored = Self::new();
        let count = events.len();
        for event in events {
            restored.record(event)?;
        }
        *self = restored;
        Ok(count)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StablePriorRegistrationRequest {
    pub kind: StablePriorKind,
    pub prior_token: u32,
    pub scope_kind: StableScopeKind,
    pub scope_ref: u64,
    pub domain: StableDomain,
    pub evidence_refs: Vec<u64>,
    pub risk_reason: StableGateReason,
    pub confidence_bp: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StablePriorTerminalRequest {
    pub kind: StablePriorKind,
    pub prior_token: u32,
    pub status: StablePriorStatus,
    pub evidence_refs: Vec<u64>,
    pub reason: StableGateReason,
    pub confidence_bp: u16,
    pub at_ns: u64,
    pub expected_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StablePriorRegistration {
    pub kind: StablePriorKind,
    pub prior_token: u32,
    pub status: StablePriorStatus,
    pub scope_kind: StableScopeKind,
    pub scope_ref: u64,
    pub domain: StableDomain,
    pub evidence_refs: Vec<u64>,
    pub counter_evidence_refs: Vec<u64>,
    pub risk_reason: StableGateReason,
    pub confidence_bp: u16,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub registration_seq: u64,
    pub latest_seq: u64,
    pub counter_seq: u64,
    pub rollback_to_seq: u64,
    pub terminal_seqs: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StablePriorRegistry {
    registrations: BTreeMap<(u16, u32), StablePriorRegistration>,
}

impl Default for StablePriorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl StablePriorRegistry {
    pub fn new() -> Self {
        Self {
            registrations: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.registrations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.registrations.is_empty()
    }

    pub fn get(&self, kind: StablePriorKind, prior_token: u32) -> Option<&StablePriorRegistration> {
        self.registrations.get(&(kind.code(), prior_token))
    }

    pub fn iter(&self) -> impl Iterator<Item = &StablePriorRegistration> {
        self.registrations.values()
    }

    pub fn registrations(&self) -> Vec<StablePriorRegistration> {
        self.registrations.values().cloned().collect()
    }

    pub fn submit(
        &mut self,
        ledger: &mut StableProvenanceLedger,
        request: StablePriorRegistrationRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, StableProvenanceError> {
        validate_prior_source(source)?;
        validate_prior_kind(request.kind)?;
        if request.prior_token == 0 || request.scope_ref == 0 || request.created_at_ns == 0 {
            return Err(StableProvenanceError::InvalidEvent);
        }
        if request.expires_at_ns != 0 && request.expires_at_ns < request.created_at_ns {
            return Err(StableProvenanceError::InvalidEvent);
        }
        if request.confidence_bp > MAX_STABLE_CONFIDENCE_BP {
            return Err(StableProvenanceError::InvalidEvent);
        }
        validate_evidence_refs(&request.evidence_refs, true)?;
        if self.registrations.len() >= MAX_STABLE_PRIOR_REGISTRATIONS {
            return Err(StableProvenanceError::Capacity);
        }
        let key = (request.kind.code(), request.prior_token);
        if self.registrations.contains_key(&key) {
            return Err(StableProvenanceError::InvalidTransition);
        }

        let target_id = pack_prior_target(request.kind, request.prior_token);
        let seq = ledger.next_seq();
        let event = StableProvenanceEvent {
            seq,
            envelope_id: 0,
            rollback_id: 0,
            source,
            protocol_version: 0,
            schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
            prompt_version: 0,
            model_version: 0,
            input_snapshot_fingerprint: 0,
            parent_event_id: 0,
            primary_evidence_id: request.evidence_refs[0],
            evidence_refs: request.evidence_refs.clone(),
            scope_kind: request.scope_kind,
            scope_ref: request.scope_ref,
            domain: request.domain,
            prior_kind: request.kind,
            channel: StableCorrectionChannel::PriorInitialization,
            disposition: StableProvenanceDisposition::RegisteredPrior,
            reason_code: request.risk_reason,
            confidence_bp: request.confidence_bp,
            created_at_ns: request.created_at_ns,
            expires_at_ns: request.expires_at_ns,
            counter_seq: 0,
            rollback_to_seq: 0,
            target_kind: StableTargetKind::Prior,
            target_id,
        };
        ledger.record(event)?;
        let stored = ledger
            .get(seq)
            .ok_or(StableProvenanceError::UnknownSequence)?;
        self.apply_event(stored)?;
        Ok(stored.clone())
    }

    pub fn terminate(
        &mut self,
        ledger: &mut StableProvenanceLedger,
        request: StablePriorTerminalRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, StableProvenanceError> {
        validate_prior_source(source)?;
        validate_prior_kind(request.kind)?;
        if request.prior_token == 0
            || request.at_ns == 0
            || request.confidence_bp > MAX_STABLE_CONFIDENCE_BP
        {
            return Err(StableProvenanceError::InvalidEvent);
        }
        if matches!(request.status, StablePriorStatus::Registered) {
            return Err(StableProvenanceError::InvalidTransition);
        }
        if request.reason == StableGateReason::None {
            return Err(StableProvenanceError::InvalidEvent);
        }
        validate_evidence_refs(
            &request.evidence_refs,
            request.status == StablePriorStatus::Countered,
        )?;
        let key = (request.kind.code(), request.prior_token);
        let current = self
            .registrations
            .get(&key)
            .ok_or(StableProvenanceError::UnknownPrior)?;
        if current.status == StablePriorStatus::RolledBack
            || request.expected_seq != current.latest_seq
        {
            return Err(StableProvenanceError::InvalidTransition);
        }
        if current.terminal_seqs.len() >= MAX_STABLE_PRIOR_TERMINAL_EVENTS {
            return Err(StableProvenanceError::Capacity);
        }
        if request.at_ns < current.created_at_ns {
            return Err(StableProvenanceError::InvalidEvent);
        }

        let target_id = pack_prior_target(request.kind, request.prior_token);
        let seq = ledger.next_seq();
        let event = StableProvenanceEvent {
            seq,
            envelope_id: 0,
            rollback_id: 0,
            source,
            protocol_version: 0,
            schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
            prompt_version: 0,
            model_version: 0,
            input_snapshot_fingerprint: 0,
            parent_event_id: current.latest_seq as u32,
            primary_evidence_id: request.evidence_refs.first().copied().unwrap_or(0),
            evidence_refs: request.evidence_refs.clone(),
            scope_kind: current.scope_kind,
            scope_ref: current.scope_ref,
            domain: current.domain,
            prior_kind: request.kind,
            channel: StableCorrectionChannel::ImmediateCorrection,
            disposition: request.status.disposition(),
            reason_code: request.reason,
            confidence_bp: request.confidence_bp,
            created_at_ns: request.at_ns,
            expires_at_ns: current.expires_at_ns,
            counter_seq: if request.status == StablePriorStatus::Countered {
                current.latest_seq
            } else {
                0
            },
            rollback_to_seq: if request.status == StablePriorStatus::RolledBack {
                current.registration_seq
            } else {
                0
            },
            target_kind: StableTargetKind::Prior,
            target_id,
        };
        ledger.record(event)?;
        let stored = ledger
            .get(seq)
            .ok_or(StableProvenanceError::UnknownSequence)?;
        self.apply_event(stored)?;
        Ok(stored.clone())
    }

    pub fn restore(
        &mut self,
        events: &[StableProvenanceEvent],
    ) -> Result<(), StableProvenanceError> {
        let mut restored = Self::new();
        for event in events {
            if event.target_kind == StableTargetKind::Prior {
                restored.apply_event(event)?;
            }
        }
        *self = restored;
        Ok(())
    }

    fn apply_event(&mut self, event: &StableProvenanceEvent) -> Result<(), StableProvenanceError> {
        if event.target_kind != StableTargetKind::Prior {
            return Err(StableProvenanceError::InvalidEvent);
        }
        let kind = event.prior_kind;
        validate_prior_kind(kind)?;
        let prior_token = unpack_prior_target(event.target_id)?;
        let key = (kind.code(), prior_token);
        match event.disposition {
            StableProvenanceDisposition::RegisteredPrior => {
                if self.registrations.contains_key(&key) {
                    return Err(StableProvenanceError::InvalidTransition);
                }
                self.registrations.insert(
                    key,
                    StablePriorRegistration {
                        kind,
                        prior_token,
                        status: StablePriorStatus::Registered,
                        scope_kind: event.scope_kind,
                        scope_ref: event.scope_ref,
                        domain: event.domain,
                        evidence_refs: active_evidence_refs(event),
                        counter_evidence_refs: Vec::new(),
                        risk_reason: event.reason_code,
                        confidence_bp: event.confidence_bp,
                        created_at_ns: event.created_at_ns,
                        expires_at_ns: event.expires_at_ns,
                        registration_seq: event.seq,
                        latest_seq: event.seq,
                        counter_seq: 0,
                        rollback_to_seq: 0,
                        terminal_seqs: Vec::new(),
                    },
                );
            }
            terminal_disposition => {
                let status = StablePriorStatus::from_disposition(terminal_disposition)
                    .ok_or(StableProvenanceError::InvalidEvent)?;
                let registration = self
                    .registrations
                    .get_mut(&key)
                    .ok_or(StableProvenanceError::UnknownPrior)?;
                if registration.status == StablePriorStatus::RolledBack
                    || u64::from(event.parent_event_id) != registration.latest_seq
                {
                    return Err(StableProvenanceError::InvalidTransition);
                }
                if registration.terminal_seqs.len() >= MAX_STABLE_PRIOR_TERMINAL_EVENTS {
                    return Err(StableProvenanceError::Capacity);
                }
                for evidence_id in active_evidence_refs(event) {
                    if !registration.counter_evidence_refs.contains(&evidence_id)
                        && registration.counter_evidence_refs.len() < MAX_STABLE_EVIDENCE_REFS
                    {
                        registration.counter_evidence_refs.push(evidence_id);
                    }
                }
                registration.status = status;
                registration.latest_seq = event.seq;
                registration.risk_reason = event.reason_code;
                registration.confidence_bp = event.confidence_bp;
                registration.counter_seq = event.counter_seq;
                registration.rollback_to_seq = event.rollback_to_seq;
                registration.terminal_seqs.push(event.seq);
            }
        }
        Ok(())
    }
}

fn validate_prior_kind(kind: StablePriorKind) -> Result<(), StableProvenanceError> {
    if kind == StablePriorKind::None {
        Err(StableProvenanceError::InvalidEvent)
    } else {
        Ok(())
    }
}

fn validate_prior_source(source: StableProvenanceSource) -> Result<(), StableProvenanceError> {
    match source {
        StableProvenanceSource::PriorRegistration
        | StableProvenanceSource::ScriptedAdapter
        | StableProvenanceSource::ReplayAdapter
        | StableProvenanceSource::LanguageScriptedTest => Ok(()),
        _ => Err(StableProvenanceError::InvalidEvent),
    }
}

fn validate_evidence_refs(
    refs: &[u64],
    require_nonempty: bool,
) -> Result<(), StableProvenanceError> {
    if refs.len() > MAX_STABLE_EVIDENCE_REFS || (require_nonempty && refs.is_empty()) {
        return Err(StableProvenanceError::InvalidEvent);
    }
    let mut seen = Vec::with_capacity(refs.len());
    for evidence_id in refs {
        if *evidence_id == 0 || seen.contains(evidence_id) {
            return Err(StableProvenanceError::InvalidEvent);
        }
        seen.push(*evidence_id);
    }
    Ok(())
}

fn active_evidence_refs(event: &StableProvenanceEvent) -> Vec<u64> {
    event.evidence_refs.clone()
}

pub const fn pack_prior_target(kind: StablePriorKind, prior_token: u32) -> u64 {
    ((kind.code() as u64) << 32) | prior_token as u64
}

fn unpack_prior_target(target_id: u64) -> Result<u32, StableProvenanceError> {
    let kind_code = (target_id >> 32) as u16;
    let prior_token = target_id as u32;
    if StablePriorKind::from_code(kind_code).is_none()
        || kind_code == StablePriorKind::None.code()
        || prior_token == 0
    {
        return Err(StableProvenanceError::InvalidEvent);
    }
    Ok(prior_token)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(seq: u64) -> StableProvenanceEvent {
        StableProvenanceEvent {
            seq,
            envelope_id: seq,
            rollback_id: seq,
            source: StableProvenanceSource::ScriptedAdapter,
            protocol_version: 1,
            schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
            prompt_version: 1,
            model_version: 2,
            input_snapshot_fingerprint: 42,
            parent_event_id: 7,
            primary_evidence_id: 9,
            evidence_refs: vec![9],
            scope_kind: StableScopeKind::Evidence,
            scope_ref: 9,
            domain: StableDomain::Experience,
            prior_kind: StablePriorKind::None,
            channel: StableCorrectionChannel::ImmediateCorrection,
            disposition: StableProvenanceDisposition::Accepted,
            reason_code: StableGateReason::None,
            confidence_bp: 5_000,
            created_at_ns: 100,
            expires_at_ns: 200,
            counter_seq: 0,
            rollback_to_seq: 0,
            target_kind: StableTargetKind::Memory,
            target_id: 3,
        }
    }

    #[test]
    fn provenance_csv_round_trips_with_fixed_evidence_slots() {
        let parsed = StableProvenanceEvent::parse_csv_line(&event(1).to_csv_line()).unwrap();
        assert_eq!(parsed, event(1));
    }

    #[test]
    fn hygiene_report_is_deterministic_zero_without_events() {
        let report = StableProvenanceHygieneReport::from_events(&[]);
        assert_eq!(report.schema_version, STABLE_PROVENANCE_SCHEMA_VERSION);
        assert_eq!(report.next_seq, 1);
        assert!(report.source_counts.iter().all(|count| *count == 0));
        assert!(report.domain_reports.iter().all(|domain| domain.total == 0));
    }

    #[test]
    fn hygiene_report_counts_legacy_duplicate_and_valid_rollback_by_domain() {
        let mut accepted = event(1);
        accepted.rollback_id = 90;
        accepted.source = StableProvenanceSource::LegacyMemoryV1;
        accepted.channel = StableCorrectionChannel::LegacyMigration;
        accepted.disposition = StableProvenanceDisposition::LegacyEffective;
        accepted.evidence_refs.clear();
        accepted.primary_evidence_id = 0;

        let mut rolled_back = event(2);
        rolled_back.rollback_id = 90;
        rolled_back.source = StableProvenanceSource::RuntimeNative;
        rolled_back.disposition = StableProvenanceDisposition::RolledBack;
        rolled_back.reason_code = StableGateReason::None;
        rolled_back.rollback_to_seq = 1;
        rolled_back.evidence_refs.clear();
        rolled_back.primary_evidence_id = 0;

        let mut duplicate = event(3);
        duplicate.rollback_id = 91;
        duplicate.source = StableProvenanceSource::RuntimeNative;
        duplicate.domain = StableDomain::General;
        duplicate.disposition = StableProvenanceDisposition::Rejected;
        duplicate.reason_code = StableGateReason::DuplicateExperience;
        duplicate.target_kind = StableTargetKind::None;
        duplicate.target_id = 0;

        let report =
            StableProvenanceHygieneReport::from_events(&[accepted, rolled_back, duplicate]);
        assert_eq!(report.total_events, 3);
        assert_eq!(report.legacy_memory_counts, [1, 0, 0]);
        assert_eq!(report.legacy_total, 1);
        assert_eq!(report.legacy_zero_evidence, 1);
        assert_eq!(report.zero_evidence_events, 2);
        assert_eq!(report.duplicate_experiences, 1);
        assert_eq!(report.rollback_events, 1);
        assert_eq!(report.rollback_success, 1);
        assert_eq!(report.rollback_inconsistencies, 0);
        assert_eq!(report.orphan_journal_events, 0);
        assert_eq!(
            report.domain_reports[StableDomain::Experience.code() as usize].total,
            2
        );
        assert_eq!(
            report.domain_reports[StableDomain::General.code() as usize].total,
            1
        );
        assert_eq!(
            report.source_counts[StableProvenanceSource::LegacyMemoryV1.code() as usize],
            1
        );
        assert_eq!(
            report.source_counts[StableProvenanceSource::RuntimeNative.code() as usize],
            2
        );
    }

    #[test]
    fn hygiene_report_flags_broken_rollback_and_counter_chain() {
        let mut accepted = event(1);
        accepted.rollback_id = 90;
        let mut bad_rollback = event(2);
        bad_rollback.rollback_id = 90;
        bad_rollback.disposition = StableProvenanceDisposition::RolledBack;
        bad_rollback.rollback_to_seq = 99;
        bad_rollback.evidence_refs.clear();
        bad_rollback.primary_evidence_id = 0;
        let mut bad_counter = event(3);
        bad_counter.rollback_id = 91;
        bad_counter.disposition = StableProvenanceDisposition::Countered;
        bad_counter.evidence_refs.clear();
        bad_counter.primary_evidence_id = 0;
        bad_counter.target_kind = StableTargetKind::None;
        bad_counter.target_id = 0;

        let report =
            StableProvenanceHygieneReport::from_events(&[accepted, bad_rollback, bad_counter]);
        assert_eq!(report.rollback_events, 1);
        assert_eq!(report.rollback_success, 0);
        assert_eq!(report.rollback_inconsistencies, 1);
        assert_eq!(report.counter_adoptions, 1);
        assert_eq!(report.counter_inconsistencies, 1);
    }

    #[test]
    fn ledger_requires_contiguous_sequences() {
        let mut ledger = StableProvenanceLedger::new();
        assert_eq!(ledger.record(event(1)).unwrap(), 1);
        assert_eq!(
            ledger.record(event(3)),
            Err(StableProvenanceError::DuplicateSequence)
        );
        let mut second = event(2);
        second.target_id = 4;
        assert_eq!(ledger.record(second).unwrap(), 2);
        assert_eq!(
            ledger.by_target(StableTargetKind::Memory, 3).unwrap().seq,
            1
        );
        assert_eq!(
            ledger.by_target(StableTargetKind::Memory, 4).unwrap().seq,
            2
        );
    }

    #[test]
    fn unknown_enum_and_bad_evidence_are_rejected() {
        let valid_line = event(1).to_csv_line();
        let mut fields: Vec<&str> = valid_line.split(',').collect();
        fields[4] = "99";
        let line = fields.join(",");
        assert_eq!(
            StableProvenanceEvent::parse_csv_line(&line),
            Err(StableProvenanceError::InvalidEvent)
        );
        let mut bad = event(1);
        bad.evidence_refs = vec![0];
        bad.primary_evidence_id = 0;
        assert_eq!(bad.validate(), Err(StableProvenanceError::InvalidEvent));
    }

    fn prior_request(kind: StablePriorKind, token: u32) -> StablePriorRegistrationRequest {
        StablePriorRegistrationRequest {
            kind,
            prior_token: token,
            scope_kind: StableScopeKind::Evidence,
            scope_ref: u64::from(token) + 100,
            domain: StableDomain::General,
            evidence_refs: vec![u64::from(token) + 1_000],
            risk_reason: StableGateReason::None,
            confidence_bp: 1_000,
            created_at_ns: 100,
            expires_at_ns: 0,
        }
    }

    #[test]
    fn default_prior_registry_is_empty_and_six_kinds_register_numeric_slots() {
        let mut ledger = StableProvenanceLedger::new();
        let mut registry = StablePriorRegistry::new();
        assert!(registry.is_empty());
        let kinds = [
            StablePriorKind::Fact,
            StablePriorKind::Skill,
            StablePriorKind::LanguageStyle,
            StablePriorKind::SocialNorm,
            StablePriorKind::DefenseStrategy,
            StablePriorKind::SelfDescription,
        ];

        for (index, kind) in kinds.into_iter().enumerate() {
            let token = (index + 1) as u32;
            let stored = registry
                .submit(
                    &mut ledger,
                    prior_request(kind, token),
                    StableProvenanceSource::PriorRegistration,
                )
                .unwrap();
            assert_eq!(
                StableProvenanceEvent::parse_csv_line(&stored.to_csv_line()).unwrap(),
                stored
            );
            assert_eq!(
                registry.get(kind, token).unwrap().registration_seq,
                stored.seq
            );
        }
        assert_eq!(registry.len(), 6);
        assert_eq!(ledger.next_seq(), 7);
    }

    #[test]
    fn prior_counter_and_rollback_preserve_bounded_terminal_chain() {
        let mut ledger = StableProvenanceLedger::new();
        let mut registry = StablePriorRegistry::new();
        let registered = registry
            .submit(
                &mut ledger,
                prior_request(StablePriorKind::Fact, 7),
                StableProvenanceSource::ScriptedAdapter,
            )
            .unwrap();

        let countered = registry
            .terminate(
                &mut ledger,
                StablePriorTerminalRequest {
                    kind: StablePriorKind::Fact,
                    prior_token: 7,
                    status: StablePriorStatus::Countered,
                    evidence_refs: vec![2_001],
                    reason: StableGateReason::InvalidRelation,
                    confidence_bp: 800,
                    at_ns: 200,
                    expected_seq: registered.seq,
                },
                StableProvenanceSource::ScriptedAdapter,
            )
            .unwrap();
        let state = registry.get(StablePriorKind::Fact, 7).unwrap();
        assert_eq!(state.status, StablePriorStatus::Countered);
        assert_eq!(state.counter_seq, registered.seq);
        assert_eq!(state.counter_evidence_refs, vec![2_001]);

        let rolled_back = registry
            .terminate(
                &mut ledger,
                StablePriorTerminalRequest {
                    kind: StablePriorKind::Fact,
                    prior_token: 7,
                    status: StablePriorStatus::RolledBack,
                    evidence_refs: vec![],
                    reason: StableGateReason::RollbackMismatch,
                    confidence_bp: 0,
                    at_ns: 300,
                    expected_seq: countered.seq,
                },
                StableProvenanceSource::ReplayAdapter,
            )
            .unwrap();
        let state = registry.get(StablePriorKind::Fact, 7).unwrap();
        assert_eq!(state.status, StablePriorStatus::RolledBack);
        assert_eq!(state.rollback_to_seq, registered.seq);
        assert_eq!(state.terminal_seqs, vec![countered.seq, rolled_back.seq]);

        let stale = StablePriorTerminalRequest {
            kind: StablePriorKind::Fact,
            prior_token: 7,
            status: StablePriorStatus::Held,
            evidence_refs: vec![],
            reason: StableGateReason::AlreadyTerminal,
            confidence_bp: 0,
            at_ns: 400,
            expected_seq: countered.seq,
        };
        assert_eq!(
            registry.terminate(&mut ledger, stale, StableProvenanceSource::ScriptedAdapter),
            Err(StableProvenanceError::InvalidTransition)
        );
    }

    #[test]
    fn prior_registry_rejects_unsafe_source_duplicates_and_enforces_capacity() {
        let mut ledger = StableProvenanceLedger::new();
        let mut registry = StablePriorRegistry::new();
        let request = prior_request(StablePriorKind::Skill, 1);
        registry
            .submit(
                &mut ledger,
                request.clone(),
                StableProvenanceSource::PriorRegistration,
            )
            .unwrap();
        assert_eq!(
            registry.submit(
                &mut ledger,
                request.clone(),
                StableProvenanceSource::PriorRegistration
            ),
            Err(StableProvenanceError::InvalidTransition)
        );
        assert_eq!(
            registry.submit(
                &mut ledger,
                prior_request(StablePriorKind::Fact, 2),
                StableProvenanceSource::RuntimeNative
            ),
            Err(StableProvenanceError::InvalidEvent)
        );

        let mut bounded = StablePriorRegistry::new();
        let mut bounded_ledger = StableProvenanceLedger::new();
        for token in 1..=MAX_STABLE_PRIOR_REGISTRATIONS as u32 {
            bounded
                .submit(
                    &mut bounded_ledger,
                    prior_request(StablePriorKind::Fact, token),
                    StableProvenanceSource::PriorRegistration,
                )
                .unwrap();
        }
        assert_eq!(
            bounded.submit(
                &mut bounded_ledger,
                prior_request(StablePriorKind::Fact, 33),
                StableProvenanceSource::PriorRegistration
            ),
            Err(StableProvenanceError::Capacity)
        );
    }

    #[test]
    fn prior_registry_restores_from_persistent_events_and_enforces_terminal_capacity() {
        let mut ledger = StableProvenanceLedger::new();
        let mut registry = StablePriorRegistry::new();
        let registered = registry
            .submit(
                &mut ledger,
                prior_request(StablePriorKind::DefenseStrategy, 9),
                StableProvenanceSource::PriorRegistration,
            )
            .unwrap();
        let mut expected_seq = registered.seq;
        for index in 1..=MAX_STABLE_PRIOR_TERMINAL_EVENTS as u64 {
            let status = if index % 4 == 0 {
                StablePriorStatus::Countered
            } else if index % 3 == 0 {
                StablePriorStatus::Expired
            } else if index % 2 == 0 {
                StablePriorStatus::Rejected
            } else {
                StablePriorStatus::Held
            };
            let event = registry
                .terminate(
                    &mut ledger,
                    StablePriorTerminalRequest {
                        kind: StablePriorKind::DefenseStrategy,
                        prior_token: 9,
                        status,
                        evidence_refs: if status == StablePriorStatus::Countered {
                            vec![3_000 + index]
                        } else {
                            vec![]
                        },
                        reason: StableGateReason::SnapshotExpired,
                        confidence_bp: 10,
                        at_ns: 100 + index * 10,
                        expected_seq,
                    },
                    StableProvenanceSource::ReplayAdapter,
                )
                .unwrap();
            expected_seq = event.seq;
        }
        let next_seq_before_rejected_terminal = ledger.next_seq();
        assert_eq!(
            registry.terminate(
                &mut ledger,
                StablePriorTerminalRequest {
                    kind: StablePriorKind::DefenseStrategy,
                    prior_token: 9,
                    status: StablePriorStatus::Held,
                    evidence_refs: vec![],
                    reason: StableGateReason::AlreadyTerminal,
                    confidence_bp: 10,
                    at_ns: 200,
                    expected_seq,
                },
                StableProvenanceSource::ReplayAdapter
            ),
            Err(StableProvenanceError::Capacity)
        );
        assert_eq!(ledger.next_seq(), next_seq_before_rejected_terminal);
        let state = registry.get(StablePriorKind::DefenseStrategy, 9).unwrap();
        assert_eq!(state.terminal_seqs.len(), MAX_STABLE_PRIOR_TERMINAL_EVENTS);
        assert_eq!(*state.terminal_seqs.last().unwrap(), expected_seq);

        let mut restored = StablePriorRegistry::new();
        restored
            .restore(&ledger.iter().cloned().collect::<Vec<_>>())
            .unwrap();
        assert_eq!(
            restored.get(StablePriorKind::DefenseStrategy, 9).unwrap(),
            state
        );
    }
}
