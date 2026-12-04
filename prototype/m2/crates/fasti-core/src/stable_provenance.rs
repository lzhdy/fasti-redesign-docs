//! Numeric, bounded stable provenance contracts for M42a.
//!
//! This module owns no files, publishers, runtime write handles, natural-language
//! text, network APIs, or psychological labels. It defines closed enums and an
//! in-memory ledger that storage adapters can serialize deterministically.

use std::collections::BTreeMap;

pub const STABLE_PROVENANCE_SCHEMA_VERSION: u16 = 1;
pub const MAX_STABLE_EVIDENCE_REFS: usize = 8;
pub const MAX_STABLE_PRIOR_REGISTRATIONS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StableProvenanceError {
    InvalidEvent,
    DuplicateSequence,
    UnknownSequence,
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
        let legacy_migration = self.channel == StableCorrectionChannel::LegacyMigration;
        if self.evidence_refs.is_empty()
            && !legacy_migration
            && self.prior_kind == StablePriorKind::None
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
}
