use std::collections::{BTreeMap, VecDeque};

use crate::other_model::{OtherEvidenceLayer, OtherModelSnapshot, OtherRelationshipRef};
use crate::world_boundary::WorldObserverRole;

pub const MIRROR_MIN_ACCEPT_WEIGHT_BP: u16 = 3_000;
pub const MIRROR_MIN_ACCEPT_CONFIDENCE_BP: u16 = 3_000;
pub const MIRROR_MAX_PROPOSITIONS: usize = 16;
pub const MIRROR_MAX_RECENT_REVISIONS: usize = 32;
pub const MIRROR_MAX_SOURCE_EVIDENCE_REFS: usize = 16;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorSourceGrade {
    DirectObserved = 0,
    RelationalHistory = 1,
    ContextOnly = 2,
    Unverified = 3,
}

impl MirrorSourceGrade {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorTargetArea {
    GoalReference = 0,
    CapabilityReference = 1,
    ExperienceReference = 2,
    GeneralReference = 3,
}

impl MirrorTargetArea {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub(crate) fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::GoalReference),
            1 => Some(Self::CapabilityReference),
            2 => Some(Self::ExperienceReference),
            3 => Some(Self::GeneralReference),
            _ => None,
        }
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorDisposition {
    Proposed = 0,
    Accepted = 1,
    PartialAccepted = 2,
    Held = 3,
    Rejected = 4,
    Countered = 5,
    Superseded = 6,
}

impl MirrorDisposition {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorConflict {
    None = 0,
    Active = 1,
    Resolved = 2,
}

impl MirrorConflict {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorBiasFlag {
    Projection = 0,
    Stereotype = 1,
    OverMentalization = 2,
    SingleCue = 3,
    MissingAlternative = 4,
}

impl MirrorBiasFlag {
    pub const fn mask(self) -> u16 {
        1u16 << self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorReasonCode {
    DirectCandidate = 0,
    ContextOnlySource = 1,
    GeneralReference = 2,
    LowWeight = 3,
    LowConfidence = 4,
    BiasAudit = 5,
    ActiveConflict = 6,
    CounteredSource = 7,
    Rollback = 8,
}

impl MirrorReasonCode {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorFaultReason {
    InvalidInput = 0,
    MissingRelationship = 1,
    MissingEvidence = 2,
    CapacityRejected = 3,
    UnknownProposition = 4,
    RecentEvicted = 5,
    VersionMismatch = 6,
    /// Reserved for a future policy that drops an active conflict at the write
    /// boundary. M37.5 currently holds/counters conflicts instead of dropping them.
    ConflictRejected = 7,
}

impl MirrorFaultReason {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::InvalidInput,
        Self::MissingRelationship,
        Self::MissingEvidence,
        Self::CapacityRejected,
        Self::UnknownProposition,
        Self::RecentEvicted,
        Self::VersionMismatch,
        Self::ConflictRejected,
    ];

    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::InvalidInput),
            1 => Some(Self::MissingRelationship),
            2 => Some(Self::MissingEvidence),
            3 => Some(Self::CapacityRejected),
            4 => Some(Self::UnknownProposition),
            5 => Some(Self::RecentEvicted),
            6 => Some(Self::VersionMismatch),
            7 => Some(Self::ConflictRejected),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorSourceRef {
    pub relation_key: u64,
    pub observer_id: u16,
    pub source_grade_code: u16,
    pub evidence_layer_code: u16,
    pub support_count: u32,
    pub counter_count: u32,
    pub source_weight_bp: u16,
    pub confidence_bp: u16,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
    pub source_evidence_ids: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorPropositionRef {
    pub proposition_id: u64,
    pub area_code: u16,
    pub target_ref_key: u64,
    pub content_token: u64,
    pub direction_bp: i16,
    pub proposed_delta_bp: u16,
    pub disposition_code: u16,
    pub base_disposition_code: u16,
    pub reason_code: u16,
    pub conflict_code: u16,
    pub bias_flag_mask: u16,
    pub version: u64,
    pub prior_version: u64,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub updated_at_ns: u64,
    pub source: MirrorSourceRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfMirrorRef {
    pub revision_version: u64,
    pub proposition_id: u64,
    pub area_code: u16,
    pub target_ref_key: u64,
    pub disposition_code: u16,
    pub conflict_code: u16,
    pub bias_flag_mask: u16,
    pub source_grade_code: u16,
    pub source_weight_bp: u16,
    pub confidence_bp: u16,
    pub evidence_id: u64,
    pub parent_event_id: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocialMirrorSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub active_count: u32,
    pub held_count: u32,
    pub rejected_count: u32,
    pub conflict_count: u32,
    pub fault_reason_counts: [u64; MirrorFaultReason::COUNT],
    pub propositions: Vec<MirrorPropositionRef>,
    pub recent_revisions: Vec<MirrorPropositionRef>,
}

#[derive(Debug, Default)]
pub(crate) struct SocialMirrorModel {
    continuity_version: u64,
    revision_version: u64,
    next_proposition_id: u64,
    propositions: BTreeMap<(u16, u64), MirrorPropositionRef>,
    recent_revisions: VecDeque<MirrorPropositionRef>,
    evicted_revision_ids: VecDeque<u64>,
    fault_counts: [u64; MirrorFaultReason::COUNT],
}

impl SocialMirrorModel {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn rebuild(&mut self, continuity_version: u64) {
        self.continuity_version = continuity_version;
        self.revision_version = 0;
        self.next_proposition_id = 0;
        self.propositions.clear();
        self.recent_revisions.clear();
        self.evicted_revision_ids.clear();
        self.fault_counts.fill(0);
    }

    pub(crate) fn sync_continuity(&mut self, continuity_version: u64) {
        self.continuity_version = self.continuity_version.max(continuity_version);
    }

    pub(crate) fn note_fault(&mut self, reason: MirrorFaultReason) {
        self.fault_counts[reason.code() as usize] =
            self.fault_counts[reason.code() as usize].saturating_add(1);
    }

    fn reject(&mut self, reason: MirrorFaultReason) -> Result<(), MirrorFaultReason> {
        self.note_fault(reason);
        Err(reason)
    }

    pub(crate) fn snapshot(&self) -> SocialMirrorSnapshot {
        let mut propositions: Vec<_> = self.propositions.values().cloned().collect();
        propositions.sort_by_key(|proposition| (proposition.area_code, proposition.target_ref_key));
        let mut recent_revisions: Vec<_> = self.recent_revisions.iter().cloned().collect();
        recent_revisions
            .sort_by_key(|proposition| (proposition.updated_at_ns, proposition.version));

        let active_count = propositions
            .iter()
            .filter(|proposition| {
                proposition.disposition_code == MirrorDisposition::Accepted.code()
                    || proposition.disposition_code == MirrorDisposition::PartialAccepted.code()
            })
            .count() as u32;
        let held_count = propositions
            .iter()
            .filter(|proposition| proposition.disposition_code == MirrorDisposition::Held.code())
            .count() as u32;
        let rejected_count = propositions
            .iter()
            .filter(|proposition| {
                proposition.disposition_code == MirrorDisposition::Rejected.code()
                    || proposition.disposition_code == MirrorDisposition::Countered.code()
            })
            .count() as u32;
        let conflict_count = propositions
            .iter()
            .filter(|proposition| proposition.conflict_code == MirrorConflict::Active.code())
            .count() as u32;

        SocialMirrorSnapshot {
            continuity_version: self.continuity_version,
            revision_version: self.revision_version,
            active_count,
            held_count,
            rejected_count,
            conflict_count,
            fault_reason_counts: self.fault_counts,
            propositions,
            recent_revisions,
        }
    }

    pub(crate) fn latest_context_ref(&self) -> Option<SelfMirrorRef> {
        self.propositions
            .values()
            .filter(|proposition| {
                proposition.disposition_code == MirrorDisposition::Accepted.code()
                    || proposition.disposition_code == MirrorDisposition::PartialAccepted.code()
            })
            .max_by_key(|proposition| (proposition.updated_at_ns, proposition.version))
            .map(|proposition| SelfMirrorRef {
                revision_version: self.revision_version,
                proposition_id: proposition.proposition_id,
                area_code: proposition.area_code,
                target_ref_key: proposition.target_ref_key,
                disposition_code: proposition.disposition_code,
                conflict_code: proposition.conflict_code,
                bias_flag_mask: proposition.bias_flag_mask,
                source_grade_code: proposition.source.source_grade_code,
                source_weight_bp: proposition.source.source_weight_bp,
                confidence_bp: proposition.source.confidence_bp,
                evidence_id: proposition.evidence_id,
                parent_event_id: proposition.parent_event_id,
            })
    }

    pub(crate) fn record_proposition(
        &mut self,
        observer_id: u16,
        area_code: u16,
        target_ref_key: u64,
        content_token: u64,
        direction_bp: i16,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
        fact_continuity_version: u64,
        other_snapshot: &OtherModelSnapshot,
        relationship: OtherRelationshipRef,
    ) -> Result<(), MirrorFaultReason> {
        let Some(area) = MirrorTargetArea::from_code(area_code) else {
            return self.reject(MirrorFaultReason::InvalidInput);
        };
        if observer_id == 0
            || target_ref_key == 0
            || content_token == 0
            || direction_bp == 0
            || evidence_id == 0
            || parent_event_id == 0
        {
            return self.reject(MirrorFaultReason::InvalidInput);
        }

        let key = (area_code, target_ref_key);
        if self.propositions.len() >= MIRROR_MAX_PROPOSITIONS
            && !self.propositions.contains_key(&key)
        {
            return self.reject(MirrorFaultReason::CapacityRejected);
        }

        let relation_key =
            (u64::from(observer_id) << 16) | u64::from(WorldObserverRole::Other.code());
        if relationship.relation_key != relation_key
            || relationship.last_evidence_id == 0
            || relationship.last_parent_event_id == 0
        {
            return self.reject(MirrorFaultReason::MissingRelationship);
        }
        if !other_snapshot
            .identities
            .iter()
            .any(|identity| identity.relation_key == relation_key)
        {
            return self.reject(MirrorFaultReason::MissingRelationship);
        }

        let matching_evidence = other_snapshot.recent_evidence.iter().find(|evidence| {
            evidence.relation_key == relation_key
                && evidence.evidence_id == evidence_id
                && evidence.parent_event_id == parent_event_id
        });
        let mut source_grade = match matching_evidence.map(|evidence| evidence.layer_code) {
            Some(layer) if layer == OtherEvidenceLayer::Behavior.code() => {
                MirrorSourceGrade::DirectObserved
            }
            Some(layer) if layer == OtherEvidenceLayer::History.code() => {
                MirrorSourceGrade::RelationalHistory
            }
            Some(_) => MirrorSourceGrade::ContextOnly,
            None if evidence_id == relationship.last_evidence_id
                && parent_event_id == relationship.last_parent_event_id =>
            {
                MirrorSourceGrade::RelationalHistory
            }
            None => return self.reject(MirrorFaultReason::MissingEvidence),
        };
        let countered = relationship.counter_count > 0
            && relationship.counter_count
                >= relationship
                    .evidence_count
                    .saturating_sub(relationship.counter_count);
        if countered {
            source_grade = MirrorSourceGrade::Unverified;
        }

        let evidence_layer_code = matching_evidence
            .map(|evidence| evidence.layer_code)
            .unwrap_or(OtherEvidenceLayer::History.code());
        let mut bias_flag_mask = 0u16;
        if relationship.evidence_count <= 1 {
            bias_flag_mask |= MirrorBiasFlag::SingleCue.mask();
        }
        if relationship.counter_count == 0 {
            bias_flag_mask |= MirrorBiasFlag::MissingAlternative.mask();
        }
        if area == MirrorTargetArea::GeneralReference
            || source_grade != MirrorSourceGrade::DirectObserved
        {
            bias_flag_mask |= MirrorBiasFlag::OverMentalization.mask();
        }

        let mut reason = if countered {
            MirrorReasonCode::CounteredSource
        } else if source_grade == MirrorSourceGrade::ContextOnly {
            MirrorReasonCode::ContextOnlySource
        } else if area == MirrorTargetArea::GeneralReference {
            MirrorReasonCode::GeneralReference
        } else if relationship.relation_weight_bp < MIRROR_MIN_ACCEPT_WEIGHT_BP {
            MirrorReasonCode::LowWeight
        } else if relationship.confidence_bp < MIRROR_MIN_ACCEPT_CONFIDENCE_BP {
            MirrorReasonCode::LowConfidence
        } else if bias_flag_mask != 0 {
            MirrorReasonCode::BiasAudit
        } else {
            MirrorReasonCode::DirectCandidate
        };
        let mut disposition = if countered {
            MirrorDisposition::Rejected
        } else if matches!(
            reason,
            MirrorReasonCode::ContextOnlySource
                | MirrorReasonCode::GeneralReference
                | MirrorReasonCode::LowWeight
                | MirrorReasonCode::LowConfidence
        ) {
            MirrorDisposition::Held
        } else if bias_flag_mask != 0 {
            MirrorDisposition::PartialAccepted
        } else {
            MirrorDisposition::Accepted
        };

        let mut source_evidence_ids: Vec<u64> = other_snapshot
            .recent_evidence
            .iter()
            .filter(|evidence| evidence.relation_key == relation_key)
            .map(|evidence| evidence.evidence_id)
            .take(MIRROR_MAX_SOURCE_EVIDENCE_REFS.saturating_sub(1))
            .collect();
        if !source_evidence_ids.contains(&relationship.last_evidence_id) {
            source_evidence_ids.push(relationship.last_evidence_id);
        }
        source_evidence_ids.truncate(MIRROR_MAX_SOURCE_EVIDENCE_REFS);

        let prior = self.propositions.get(&key).cloned();
        let mut conflict_code = MirrorConflict::None.code();
        if let Some(prior) = prior.as_ref() {
            if prior.direction_bp.is_negative() != direction_bp.is_negative() {
                conflict_code = MirrorConflict::Active.code();
                reason = MirrorReasonCode::ActiveConflict;
                if !countered {
                    disposition = MirrorDisposition::Held;
                }
            }
        }

        self.sync_continuity(fact_continuity_version);
        self.next_proposition_id = self.next_proposition_id.saturating_add(1);
        self.revision_version = self.revision_version.saturating_add(1);
        let proposition = MirrorPropositionRef {
            proposition_id: self.next_proposition_id,
            area_code,
            target_ref_key,
            content_token,
            direction_bp,
            proposed_delta_bp: (direction_bp.unsigned_abs()).min(10_000),
            disposition_code: disposition.code(),
            base_disposition_code: disposition.code(),
            reason_code: reason.code(),
            conflict_code,
            bias_flag_mask,
            version: self.revision_version,
            prior_version: prior.as_ref().map_or(0, |proposition| proposition.version),
            evidence_id,
            parent_event_id,
            updated_at_ns: now_ns,
            source: MirrorSourceRef {
                relation_key,
                observer_id,
                source_grade_code: source_grade.code(),
                evidence_layer_code,
                support_count: relationship
                    .evidence_count
                    .saturating_sub(relationship.counter_count),
                counter_count: relationship.counter_count,
                source_weight_bp: relationship.relation_weight_bp,
                confidence_bp: relationship.confidence_bp,
                last_evidence_id: relationship.last_evidence_id,
                last_parent_event_id: relationship.last_parent_event_id,
                source_evidence_ids,
            },
        };

        if let Some(prior) = prior {
            let mut prior_revision = prior;
            prior_revision.conflict_code = conflict_code;
            prior_revision.disposition_code = if conflict_code == MirrorConflict::Active.code() {
                MirrorDisposition::Countered.code()
            } else {
                MirrorDisposition::Superseded.code()
            };
            self.push_recent(prior_revision);
        }
        self.propositions.insert(key, proposition.clone());
        self.push_recent(proposition);
        Ok(())
    }

    pub(crate) fn rollback_proposition(
        &mut self,
        target_proposition_id: u64,
        evidence_id: u64,
        parent_event_id: u32,
        now_ns: u64,
        fact_continuity_version: u64,
    ) -> Result<(), MirrorFaultReason> {
        if target_proposition_id == 0 || evidence_id == 0 || parent_event_id == 0 {
            return self.reject(MirrorFaultReason::InvalidInput);
        }
        let Some(target) = self
            .recent_revisions
            .iter()
            .rev()
            .find(|proposition| proposition.proposition_id == target_proposition_id)
            .cloned()
        else {
            let reason = if self.evicted_revision_ids.contains(&target_proposition_id) {
                MirrorFaultReason::RecentEvicted
            } else {
                MirrorFaultReason::UnknownProposition
            };
            return self.reject(reason);
        };
        let key = (target.area_code, target.target_ref_key);
        let Some(current) = self.propositions.get(&key).cloned() else {
            return self.reject(MirrorFaultReason::UnknownProposition);
        };
        if current.proposition_id == target_proposition_id {
            return self.reject(MirrorFaultReason::VersionMismatch);
        }

        self.sync_continuity(fact_continuity_version);
        self.next_proposition_id = self.next_proposition_id.saturating_add(1);
        self.revision_version = self.revision_version.saturating_add(1);

        let mut current_revision = current;
        let current_version = current_revision.version;
        current_revision.conflict_code = MirrorConflict::Resolved.code();
        current_revision.disposition_code = MirrorDisposition::Superseded.code();
        self.push_recent(current_revision);

        let mut restored = target;
        restored.proposition_id = self.next_proposition_id;
        restored.version = self.revision_version;
        restored.prior_version = current_version;
        restored.disposition_code = restored.base_disposition_code;
        restored.reason_code = MirrorReasonCode::Rollback.code();
        restored.conflict_code = MirrorConflict::Resolved.code();
        restored.evidence_id = evidence_id;
        restored.parent_event_id = parent_event_id;
        restored.updated_at_ns = now_ns;
        self.propositions.insert(key, restored.clone());
        self.push_recent(restored);
        Ok(())
    }

    fn push_recent(&mut self, proposition: MirrorPropositionRef) {
        self.recent_revisions.push_back(proposition);
        while self.recent_revisions.len() > MIRROR_MAX_RECENT_REVISIONS {
            if let Some(evicted) = self.recent_revisions.pop_front() {
                if !self.evicted_revision_ids.contains(&evicted.proposition_id) {
                    self.evicted_revision_ids.push_back(evicted.proposition_id);
                }
                while self.evicted_revision_ids.len() > MIRROR_MAX_RECENT_REVISIONS {
                    self.evicted_revision_ids.pop_front();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::other_model::{
        OtherEvidenceRef, OtherHypothesisKind, OtherHypothesisRef, OtherHypothesisStatus,
        OtherIdentityRef,
    };

    fn relationship(weight: u16, confidence: u16, evidence_count: u32) -> OtherRelationshipRef {
        relationship_with_counters(weight, confidence, evidence_count, 0)
    }

    fn relationship_with_counters(
        weight: u16,
        confidence: u16,
        evidence_count: u32,
        counter_count: u32,
    ) -> OtherRelationshipRef {
        OtherRelationshipRef {
            relation_key: (7u64 << 16) | u64::from(WorldObserverRole::Other.code()),
            relation_weight_bp: weight,
            confidence_bp: confidence,
            evidence_count,
            counter_count,
            last_evidence_id: 9,
            last_parent_event_id: 8,
        }
    }

    fn other_snapshot(layer: Option<OtherEvidenceLayer>) -> OtherModelSnapshot {
        let relation_key = (7u64 << 16) | u64::from(WorldObserverRole::Other.code());
        let recent_evidence = layer.map_or(Vec::new(), |layer| {
            vec![OtherEvidenceRef {
                relation_key,
                evidence_id: 9,
                parent_event_id: 8,
                time_ns: 10,
                layer_code: layer.code(),
                content_token: 11,
                threat_bp: 0,
            }]
        });
        OtherModelSnapshot {
            continuity_version: 4,
            revision_version: 4,
            identities: vec![OtherIdentityRef {
                relation_key,
                observer_id: 7,
                role_code: WorldObserverRole::Other.code(),
                first_seen_ns: 1,
                last_seen_ns: 10,
                evidence_count: 1,
                last_evidence_id: 9,
                last_parent_event_id: 8,
            }],
            hypotheses: vec![OtherHypothesisRef {
                relation_key,
                hypothesis_code: OtherHypothesisKind::Observation.code(),
                status_code: OtherHypothesisStatus::Active.code(),
                support_count: 1,
                counter_count: 0,
                confidence_bp: 5_000,
                support_evidence_id: 9,
                counter_evidence_id: 0,
                version: 1,
                updated_at_ns: 10,
            }],
            recent_evidence,
        }
    }

    #[test]
    fn direct_behavior_candidate_is_partial_when_single_source_audit_flag_is_set() {
        let mut model = SocialMirrorModel::new();
        let accepted = model.record_proposition(
            7,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            11,
            250,
            9,
            8,
            10,
            4,
            &other_snapshot(Some(OtherEvidenceLayer::Behavior)),
            relationship(5_000, 5_000, 1),
        );
        assert!(accepted.is_ok());
        let snapshot = model.snapshot();
        assert_eq!(snapshot.continuity_version, 4);
        assert_eq!(snapshot.revision_version, 1);
        assert_eq!(snapshot.propositions.len(), 1);
        assert_eq!(
            snapshot.propositions[0].disposition_code,
            MirrorDisposition::PartialAccepted.code()
        );
        assert_ne!(snapshot.propositions[0].bias_flag_mask, 0);
        assert_eq!(
            snapshot.propositions[0].source.source_grade_code,
            MirrorSourceGrade::DirectObserved.code()
        );
        assert_eq!(snapshot.propositions[0].source.source_evidence_ids, vec![9]);
        assert!(model.latest_context_ref().is_some());
    }

    #[test]
    fn low_weight_candidate_is_held_without_fact_mutation() {
        let mut model = SocialMirrorModel::new();
        let accepted = model.record_proposition(
            7,
            MirrorTargetArea::GoalReference.code(),
            21,
            11,
            250,
            9,
            8,
            10,
            4,
            &other_snapshot(Some(OtherEvidenceLayer::Behavior)),
            relationship(2_000, 5_000, 1),
        );
        assert!(accepted.is_ok());
        let snapshot = model.snapshot();
        assert_eq!(snapshot.active_count, 0);
        assert_eq!(snapshot.held_count, 1);
        assert_eq!(
            snapshot.propositions[0].disposition_code,
            MirrorDisposition::Held.code()
        );
        assert!(model.latest_context_ref().is_none());
    }

    #[test]
    fn proposition_and_revision_caps_are_enforced() {
        let mut model = SocialMirrorModel::new();
        let snapshot_data = other_snapshot(Some(OtherEvidenceLayer::Behavior));
        let source = relationship(5_000, 5_000, 6);
        for target in 1..=16u64 {
            assert!(model
                .record_proposition(
                    7,
                    MirrorTargetArea::CapabilityReference.code(),
                    target,
                    10 + target,
                    250,
                    9,
                    8,
                    10,
                    4,
                    &snapshot_data,
                    source,
                )
                .is_ok());
        }
        assert_eq!(
            model.record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                17,
                27,
                250,
                9,
                8,
                10,
                4,
                &snapshot_data,
                source,
            ),
            Err(MirrorFaultReason::CapacityRejected)
        );
        assert_eq!(model.snapshot().propositions.len(), MIRROR_MAX_PROPOSITIONS);
        assert_eq!(
            model.snapshot().fault_reason_counts
                [MirrorFaultReason::CapacityRejected.code() as usize],
            1
        );

        assert!(model
            .record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                1,
                28,
                250,
                9,
                8,
                11,
                4,
                &snapshot_data,
                source,
            )
            .is_ok());
        let snapshot = model.snapshot();
        assert_eq!(snapshot.propositions.len(), MIRROR_MAX_PROPOSITIONS);
        assert_eq!(snapshot.propositions[0].target_ref_key, 1);
        assert_eq!(snapshot.propositions[0].content_token, 28);

        let mut bounded = SocialMirrorModel::new();
        for revision in 1..=33u64 {
            assert!(bounded
                .record_proposition(
                    7,
                    MirrorTargetArea::GoalReference.code(),
                    21,
                    10 + revision,
                    250,
                    9,
                    8,
                    10 + revision,
                    4,
                    &snapshot_data,
                    source,
                )
                .is_ok());
        }
        let snapshot = bounded.snapshot();
        assert_eq!(snapshot.revision_version, 33);
        assert_eq!(snapshot.recent_revisions.len(), MIRROR_MAX_RECENT_REVISIONS);
    }

    #[test]
    fn opposite_candidates_keep_countered_prior_and_rollback_restores_it() {
        let mut model = SocialMirrorModel::new();
        let snapshot_data = other_snapshot(Some(OtherEvidenceLayer::Behavior));
        let source = relationship(5_000, 5_000, 6);
        assert!(model
            .record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                21,
                11,
                250,
                9,
                8,
                10,
                4,
                &snapshot_data,
                source,
            )
            .is_ok());
        let first_id = model.snapshot().propositions[0].proposition_id;
        assert!(model
            .record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                21,
                12,
                -250,
                9,
                8,
                11,
                4,
                &snapshot_data,
                source,
            )
            .is_ok());

        let conflicted = model.snapshot();
        assert_eq!(conflicted.conflict_count, 1);
        assert_eq!(
            conflicted.propositions[0].disposition_code,
            MirrorDisposition::Held.code()
        );
        assert_eq!(
            conflicted.propositions[0].reason_code,
            MirrorReasonCode::ActiveConflict.code()
        );
        let prior = conflicted
            .recent_revisions
            .iter()
            .rev()
            .find(|proposition| proposition.proposition_id == first_id)
            .expect("countered prior revision");
        assert_eq!(prior.disposition_code, MirrorDisposition::Countered.code());
        assert_eq!(prior.conflict_code, MirrorConflict::Active.code());
        assert_eq!(
            prior.base_disposition_code,
            MirrorDisposition::PartialAccepted.code()
        );

        assert!(model.rollback_proposition(first_id, 10, 8, 12, 4).is_ok());
        let rolled_back = model.snapshot();
        assert_eq!(rolled_back.propositions.len(), 1);
        assert_eq!(
            rolled_back.propositions[0].disposition_code,
            MirrorDisposition::PartialAccepted.code()
        );
        assert_eq!(
            rolled_back.propositions[0].reason_code,
            MirrorReasonCode::Rollback.code()
        );
        assert_eq!(
            rolled_back.propositions[0].conflict_code,
            MirrorConflict::Resolved.code()
        );
        assert_eq!(rolled_back.propositions[0].evidence_id, 10);
        assert_eq!(rolled_back.revision_version, 3);
    }

    #[test]
    fn rebuild_clears_revision_layer_and_retains_fact_continuity() {
        let mut model = SocialMirrorModel::new();
        assert!(model
            .record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                21,
                11,
                250,
                9,
                8,
                10,
                4,
                &other_snapshot(Some(OtherEvidenceLayer::Behavior)),
                relationship(5_000, 5_000, 1),
            )
            .is_ok());
        model.rebuild(7);
        let snapshot = model.snapshot();
        assert_eq!(snapshot.continuity_version, 7);
        assert_eq!(snapshot.revision_version, 0);
        assert!(snapshot.propositions.is_empty());
        assert!(snapshot.recent_revisions.is_empty());
    }

    #[test]
    fn accepted_disposition_is_reachable_without_lowering_thresholds() {
        let mut model = SocialMirrorModel::new();
        let result = model.record_proposition(
            7,
            MirrorTargetArea::CapabilityReference.code(),
            21,
            11,
            250,
            9,
            8,
            10,
            4,
            &other_snapshot(Some(OtherEvidenceLayer::Behavior)),
            relationship_with_counters(5_000, 5_000, 3, 1),
        );
        assert!(result.is_ok());
        let snapshot = model.snapshot();
        assert_eq!(
            snapshot.propositions[0].disposition_code,
            MirrorDisposition::Accepted.code()
        );
        assert_eq!(snapshot.propositions[0].bias_flag_mask, 0);
        assert_eq!(
            snapshot.propositions[0].reason_code,
            MirrorReasonCode::DirectCandidate.code()
        );
        assert_eq!(snapshot.active_count, 1);
    }

    #[test]
    fn invalid_input_and_rollback_faults_are_distinguishable() {
        let mut model = SocialMirrorModel::new();
        let snapshot_data = other_snapshot(Some(OtherEvidenceLayer::Behavior));
        let source = relationship(5_000, 5_000, 6);

        assert_eq!(
            model.record_proposition(7, 99, 21, 11, 250, 9, 8, 10, 4, &snapshot_data, source,),
            Err(MirrorFaultReason::InvalidInput)
        );
        assert!(model
            .record_proposition(
                7,
                MirrorTargetArea::CapabilityReference.code(),
                21,
                11,
                250,
                9,
                8,
                10,
                4,
                &snapshot_data,
                source,
            )
            .is_ok());
        let current_id = model.snapshot().propositions[0].proposition_id;
        assert_eq!(
            model.rollback_proposition(999, 10, 8, 11, 4),
            Err(MirrorFaultReason::UnknownProposition)
        );
        assert_eq!(
            model.rollback_proposition(current_id, 10, 8, 11, 4),
            Err(MirrorFaultReason::VersionMismatch)
        );
        let snapshot = model.snapshot();
        assert_eq!(
            snapshot.fault_reason_counts[MirrorFaultReason::InvalidInput.code() as usize],
            1
        );
        assert_eq!(
            snapshot.fault_reason_counts[MirrorFaultReason::UnknownProposition.code() as usize],
            1
        );
        assert_eq!(
            snapshot.fault_reason_counts[MirrorFaultReason::VersionMismatch.code() as usize],
            1
        );
    }

    #[test]
    fn evicted_recent_revision_reports_distinct_rollback_fault() {
        let mut model = SocialMirrorModel::new();
        let snapshot_data = other_snapshot(Some(OtherEvidenceLayer::Behavior));
        let source = relationship(5_000, 5_000, 6);
        for revision in 1..=18u64 {
            assert!(model
                .record_proposition(
                    7,
                    MirrorTargetArea::GoalReference.code(),
                    21,
                    10 + revision,
                    250,
                    9,
                    8,
                    10 + revision,
                    4,
                    &snapshot_data,
                    source,
                )
                .is_ok());
        }
        assert_eq!(
            model.snapshot().recent_revisions.len(),
            MIRROR_MAX_RECENT_REVISIONS
        );
        assert!(model.evicted_revision_ids.contains(&1));
        assert_eq!(
            model.rollback_proposition(1, 10, 8, 30, 4),
            Err(MirrorFaultReason::RecentEvicted)
        );
        assert_eq!(
            model.snapshot().fault_reason_counts[MirrorFaultReason::RecentEvicted.code() as usize],
            1
        );
    }

    #[test]
    fn fault_reason_code_mapping_is_closed() {
        assert_eq!(MirrorFaultReason::ALL.len(), MirrorFaultReason::COUNT);
        for reason in MirrorFaultReason::ALL {
            let code = reason.code();
            assert_eq!(MirrorFaultReason::from_code(code), Some(reason));
        }
        assert_eq!(
            MirrorFaultReason::from_code(MirrorFaultReason::COUNT as u16),
            None
        );
    }
}
