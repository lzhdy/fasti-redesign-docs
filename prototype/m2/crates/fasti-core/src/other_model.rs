use std::collections::{BTreeMap, VecDeque};

use crate::memory::MemoryRecord;
use crate::world_boundary::WorldObserverRole;

pub const MAX_OTHER_IDENTITIES: usize = 16;
pub const MAX_HYPOTHESES_PER_OTHER: usize = 8;
pub const MAX_EVIDENCE_REFS_PER_OTHER: usize = 16;
pub const MAX_RECENT_EVIDENCE_REFS: usize = 32;
pub const OTHER_STALE_AFTER_NS: u64 = 100_000;
pub const OTHER_DECAY_STEP_BP: u16 = 500;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherEvidenceLayer {
    Behavior = 0,
    Discourse = 1,
    History = 2,
    Context = 3,
}

impl OtherEvidenceLayer {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherHypothesisKind {
    Observation = 0,
    Belief = 1,
    Desire = 2,
    Intention = 3,
    Emotion = 4,
}

impl OtherHypothesisKind {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherHypothesisStatus {
    Active = 0,
    Countered = 1,
    Stale = 2,
    Superseded = 3,
}

impl OtherHypothesisStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherIdentityRef {
    pub relation_key: u64,
    pub observer_id: u16,
    pub role_code: u16,
    pub first_seen_ns: u64,
    pub last_seen_ns: u64,
    pub evidence_count: u32,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherEvidenceRef {
    pub relation_key: u64,
    pub evidence_id: u64,
    pub parent_event_id: u32,
    pub time_ns: u64,
    pub layer_code: u16,
    pub content_token: u64,
    pub threat_bp: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherHypothesisRef {
    pub relation_key: u64,
    pub hypothesis_code: u16,
    pub status_code: u16,
    pub support_count: u32,
    pub counter_count: u32,
    pub confidence_bp: u16,
    pub support_evidence_id: u64,
    pub counter_evidence_id: u64,
    pub version: u64,
    pub updated_at_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherRelationshipRef {
    pub relation_key: u64,
    pub relation_weight_bp: u16,
    pub confidence_bp: u16,
    pub evidence_count: u32,
    pub counter_count: u32,
    pub last_evidence_id: u64,
    pub last_parent_event_id: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherModelSnapshot {
    pub continuity_version: u64,
    pub revision_version: u64,
    pub identities: Vec<OtherIdentityRef>,
    pub hypotheses: Vec<OtherHypothesisRef>,
    pub recent_evidence: Vec<OtherEvidenceRef>,
}

#[derive(Debug, Default)]
pub(crate) struct OtherIdentityState {
    identity: OtherIdentityRef,
    evidence: Vec<OtherEvidenceRef>,
    hypotheses: BTreeMap<u16, OtherHypothesisRef>,
    relationship_weight_bp: u16,
}

#[derive(Debug, Default)]
pub(crate) struct OtherModel {
    continuity_version: u64,
    revision_version: u64,
    identities: BTreeMap<u64, OtherIdentityState>,
    recent_evidence: VecDeque<OtherEvidenceRef>,
}

pub(crate) fn other_relation_key(observer_id: u16, role_code: u16) -> u64 {
    (observer_id as u64) << 16 | role_code as u64
}

impl OtherModel {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> OtherModelSnapshot {
        let mut identities: Vec<_> = self
            .identities
            .values()
            .map(|state| state.identity)
            .collect();
        identities.sort_by_key(|reference| reference.relation_key);

        let mut hypotheses: Vec<_> = self
            .identities
            .values()
            .flat_map(|state| state.hypotheses.values().copied())
            .collect();
        hypotheses.sort_by_key(|reference| (reference.relation_key, reference.hypothesis_code));

        let mut recent_evidence: Vec<_> = self.recent_evidence.iter().copied().collect();
        recent_evidence.sort_by_key(|reference| (reference.time_ns, reference.evidence_id));

        OtherModelSnapshot {
            continuity_version: self.continuity_version,
            revision_version: self.revision_version,
            identities,
            hypotheses,
            recent_evidence,
        }
    }

    pub(crate) fn record_behavior(
        &mut self,
        observer_id: u16,
        role_code: u16,
        evidence_id: u64,
        parent_event_id: u32,
        time_ns: u64,
        content_token: u64,
        threat_bp: u16,
    ) -> bool {
        let Some(relation_key) =
            Self::valid_identity_input(observer_id, role_code, evidence_id, parent_event_id)
        else {
            return false;
        };

        let evidence = OtherEvidenceRef {
            relation_key,
            evidence_id,
            parent_event_id,
            time_ns,
            layer_code: OtherEvidenceLayer::Behavior.code(),
            content_token,
            threat_bp,
        };

        if !self.identities.contains_key(&relation_key) {
            if self.identities.len() >= MAX_OTHER_IDENTITIES {
                return false;
            }
            let identity = OtherIdentityRef {
                relation_key,
                observer_id,
                role_code,
                first_seen_ns: time_ns,
                last_seen_ns: time_ns,
                evidence_count: 1,
                last_evidence_id: evidence_id,
                last_parent_event_id: parent_event_id,
            };
            self.identities.insert(
                relation_key,
                OtherIdentityState {
                    identity,
                    evidence: Vec::new(),
                    hypotheses: BTreeMap::new(),
                    relationship_weight_bp: Self::weight_bp(1, 0),
                },
            );
        }

        let Some(state) = self.identities.get_mut(&relation_key) else {
            return false;
        };
        if state.evidence.len() >= MAX_EVIDENCE_REFS_PER_OTHER {
            state.evidence.remove(0);
        }
        state.evidence.push(evidence);
        state.identity.last_seen_ns = time_ns;
        state.identity.evidence_count = state.evidence.len() as u32;
        state.identity.last_evidence_id = evidence_id;
        state.identity.last_parent_event_id = parent_event_id;

        let hypothesis = state
            .hypotheses
            .entry(OtherHypothesisKind::Observation.code())
            .or_insert(OtherHypothesisRef {
                relation_key,
                hypothesis_code: OtherHypothesisKind::Observation.code(),
                status_code: OtherHypothesisStatus::Active.code(),
                support_count: 0,
                counter_count: 0,
                confidence_bp: 0,
                support_evidence_id: 0,
                counter_evidence_id: 0,
                version: 0,
                updated_at_ns: time_ns,
            });
        hypothesis.support_count = hypothesis.support_count.saturating_add(1);
        hypothesis.status_code =
            Self::status_for_counts(hypothesis.support_count, hypothesis.counter_count);
        hypothesis.support_evidence_id = evidence_id;
        hypothesis.confidence_bp =
            Self::confidence_bp(hypothesis.support_count, hypothesis.counter_count);
        hypothesis.version = self.revision_version.saturating_add(1);
        hypothesis.updated_at_ns = time_ns;
        state.relationship_weight_bp =
            Self::weight_bp(hypothesis.support_count, hypothesis.counter_count);

        self.revision_version = self.revision_version.saturating_add(1);
        self.continuity_version = self
            .continuity_version
            .max(evidence_id)
            .max(u64::from(parent_event_id))
            .max(self.revision_version);

        self.recent_evidence.push_back(evidence);
        if self.recent_evidence.len() > MAX_RECENT_EVIDENCE_REFS {
            self.recent_evidence.pop_front();
        }
        true
    }

    pub(crate) fn record_counter(
        &mut self,
        observer_id: u16,
        role_code: u16,
        evidence_id: u64,
        parent_event_id: u32,
        time_ns: u64,
        content_token: u64,
        threat_bp: u16,
    ) -> bool {
        let Some(relation_key) =
            Self::valid_identity_input(observer_id, role_code, evidence_id, parent_event_id)
        else {
            return false;
        };
        let Some(state) = self.identities.get_mut(&relation_key) else {
            return false;
        };

        let evidence = OtherEvidenceRef {
            relation_key,
            evidence_id,
            parent_event_id,
            time_ns,
            layer_code: OtherEvidenceLayer::Behavior.code(),
            content_token,
            threat_bp,
        };
        if state.evidence.len() >= MAX_EVIDENCE_REFS_PER_OTHER {
            state.evidence.remove(0);
        }
        state.evidence.push(evidence);
        state.identity.last_seen_ns = time_ns;
        state.identity.evidence_count = state.evidence.len() as u32;
        state.identity.last_evidence_id = evidence_id;
        state.identity.last_parent_event_id = parent_event_id;

        let Some(hypothesis) = state
            .hypotheses
            .get_mut(&OtherHypothesisKind::Observation.code())
        else {
            return false;
        };
        hypothesis.counter_count = hypothesis.counter_count.saturating_add(1);
        hypothesis.counter_evidence_id = evidence_id;
        hypothesis.status_code =
            Self::status_for_counts(hypothesis.support_count, hypothesis.counter_count);
        hypothesis.confidence_bp =
            Self::confidence_bp(hypothesis.support_count, hypothesis.counter_count);
        hypothesis.version = self.revision_version.saturating_add(1);
        hypothesis.updated_at_ns = time_ns;
        state.relationship_weight_bp =
            Self::weight_bp(hypothesis.support_count, hypothesis.counter_count);

        self.revision_version = self.revision_version.saturating_add(1);
        self.continuity_version = self
            .continuity_version
            .max(evidence_id)
            .max(u64::from(parent_event_id))
            .max(self.revision_version);

        self.recent_evidence.push_back(evidence);
        if self.recent_evidence.len() > MAX_RECENT_EVIDENCE_REFS {
            self.recent_evidence.pop_front();
        }
        true
    }

    pub(crate) fn rebuild(&mut self, memories: &[MemoryRecord]) -> usize {
        self.identities.clear();
        self.recent_evidence.clear();
        self.revision_version = 0;

        let mut continuity = 0u64;
        let mut invalid = 0usize;
        let mut grouped: BTreeMap<u64, Vec<OtherEvidenceRef>> = BTreeMap::new();
        for record in memories {
            continuity = continuity
                .max(u64::from(record.id))
                .max(record.evidence_id)
                .max(u64::from(record.parent_event_id));
            if record.kind != crate::memory::MemoryKind::Relational {
                continue;
            }
            let observer_id = (record.relation_key >> 16) as u16;
            let role_code = record.relation_key as u16;
            if record.relation_key == 0
                || record.evidence_id == 0
                || record.parent_event_id == 0
                || observer_id == 0
                || role_code != WorldObserverRole::Other.code()
            {
                invalid += 1;
                continue;
            }
            grouped
                .entry(record.relation_key)
                .or_default()
                .push(OtherEvidenceRef {
                    relation_key: record.relation_key,
                    evidence_id: record.evidence_id,
                    parent_event_id: record.parent_event_id,
                    time_ns: record.time_ns,
                    layer_code: OtherEvidenceLayer::Behavior.code(),
                    content_token: record.content,
                    threat_bp: 0,
                });
        }

        for (relation_key, mut evidence) in grouped {
            if self.identities.len() >= MAX_OTHER_IDENTITIES {
                break;
            }
            evidence.sort_by_key(|reference| (reference.time_ns, reference.evidence_id));
            let Some(last) = evidence.last().copied() else {
                continue;
            };
            let first = evidence[0];
            let support_count = evidence.len() as u32;
            let identity = OtherIdentityRef {
                relation_key,
                observer_id: (relation_key >> 16) as u16,
                role_code: relation_key as u16,
                first_seen_ns: first.time_ns,
                last_seen_ns: last.time_ns,
                evidence_count: support_count,
                last_evidence_id: last.evidence_id,
                last_parent_event_id: last.parent_event_id,
            };
            let hypothesis = OtherHypothesisRef {
                relation_key,
                hypothesis_code: OtherHypothesisKind::Observation.code(),
                status_code: OtherHypothesisStatus::Active.code(),
                support_count,
                counter_count: 0,
                confidence_bp: Self::confidence_bp(support_count, 0),
                support_evidence_id: last.evidence_id,
                counter_evidence_id: 0,
                version: continuity,
                updated_at_ns: last.time_ns,
            };
            let mut hypotheses = BTreeMap::new();
            hypotheses.insert(hypothesis.hypothesis_code, hypothesis);
            self.identities.insert(
                relation_key,
                OtherIdentityState {
                    identity,
                    evidence,
                    hypotheses,
                    relationship_weight_bp: Self::weight_bp(support_count, 0),
                },
            );
        }

        let mut recent: Vec<_> = self
            .identities
            .values()
            .flat_map(|state| state.evidence.iter().copied())
            .collect();
        recent.sort_by_key(|reference| (reference.time_ns, reference.evidence_id));
        let skip = recent.len().saturating_sub(MAX_RECENT_EVIDENCE_REFS);
        self.recent_evidence = recent.into_iter().skip(skip).collect();
        self.continuity_version = continuity;
        self.revision_version = continuity;
        invalid
    }

    pub(crate) fn advance(&mut self, now_ns: u64) {
        for state in self.identities.values_mut() {
            let age = now_ns.saturating_sub(state.identity.last_seen_ns);
            if age <= OTHER_STALE_AFTER_NS {
                continue;
            }
            for hypothesis in state.hypotheses.values_mut() {
                if hypothesis.status_code != OtherHypothesisStatus::Countered.code() {
                    hypothesis.status_code = OtherHypothesisStatus::Stale.code();
                }
                hypothesis.confidence_bp =
                    hypothesis.confidence_bp.saturating_sub(OTHER_DECAY_STEP_BP);
            }
            state.relationship_weight_bp = state
                .relationship_weight_bp
                .saturating_sub(OTHER_DECAY_STEP_BP);
        }
    }

    pub(crate) fn relationship_ref(&self, relation_key: u64) -> Option<OtherRelationshipRef> {
        let state = self.identities.get(&relation_key)?;
        let hypothesis = state
            .hypotheses
            .get(&OtherHypothesisKind::Observation.code())?;
        Some(Self::relationship_from_state(state, hypothesis))
    }

    pub(crate) fn latest_relationship(&self) -> Option<OtherRelationshipRef> {
        let state = self
            .identities
            .values()
            .max_by_key(|state| (state.identity.last_seen_ns, state.identity.relation_key))?;
        self.relationship_ref(state.identity.relation_key)
    }

    fn relationship_from_state(
        state: &OtherIdentityState,
        hypothesis: &OtherHypothesisRef,
    ) -> OtherRelationshipRef {
        OtherRelationshipRef {
            relation_key: state.identity.relation_key,
            relation_weight_bp: state.relationship_weight_bp,
            confidence_bp: hypothesis.confidence_bp,
            evidence_count: state.identity.evidence_count,
            counter_count: hypothesis.counter_count,
            last_evidence_id: state.identity.last_evidence_id,
            last_parent_event_id: state.identity.last_parent_event_id,
        }
    }

    fn valid_identity_input(
        observer_id: u16,
        role_code: u16,
        evidence_id: u64,
        parent_event_id: u32,
    ) -> Option<u64> {
        if observer_id == 0
            || evidence_id == 0
            || parent_event_id == 0
            || role_code != WorldObserverRole::Other.code()
        {
            return None;
        }
        let relation_key = other_relation_key(observer_id, role_code);
        (relation_key != 0).then_some(relation_key)
    }

    fn status_for_counts(support_count: u32, counter_count: u32) -> u16 {
        if counter_count >= support_count && counter_count > 0 {
            OtherHypothesisStatus::Countered.code()
        } else {
            OtherHypothesisStatus::Active.code()
        }
    }

    fn confidence_bp(support_count: u32, counter_count: u32) -> u16 {
        let support = support_count.saturating_mul(500);
        let counter = counter_count.saturating_mul(500);
        (1_000u32.saturating_add(support).saturating_sub(counter)).clamp(0, 10_000) as u16
    }

    fn weight_bp(support_count: u32, counter_count: u32) -> u16 {
        let support = support_count.saturating_mul(500);
        let counter = counter_count.saturating_mul(500);
        support.saturating_sub(counter).clamp(0, 10_000) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{MemoryKind, MemoryRecord};

    #[test]
    fn invalid_other_envelope_is_rejected() {
        let mut model = OtherModel::new();

        assert!(!model.record_behavior(0, WorldObserverRole::Other.code(), 10, 9, 1, 7, 0));
        assert!(!model.record_behavior(7, WorldObserverRole::Observer.code(), 10, 9, 1, 7, 0));
        assert!(!model.record_behavior(7, WorldObserverRole::Other.code(), 0, 9, 1, 7, 0));
        assert!(!model.record_behavior(7, WorldObserverRole::Other.code(), 10, 0, 1, 7, 0));

        let snapshot = model.snapshot();
        assert!(snapshot.identities.is_empty());
        assert!(snapshot.hypotheses.is_empty());
        assert!(snapshot.recent_evidence.is_empty());
    }

    #[test]
    fn repeated_behavior_evidence_updates_same_identity() {
        let mut model = OtherModel::new();

        assert!(model.record_behavior(7, WorldObserverRole::Other.code(), 10, 9, 1, 7, 0));
        assert!(model.record_behavior(7, WorldObserverRole::Other.code(), 11, 10, 2, 8, 120));

        let snapshot = model.snapshot();
        assert_eq!(snapshot.identities.len(), 1);
        assert_eq!(snapshot.identities[0].evidence_count, 2);
        assert_eq!(snapshot.hypotheses.len(), 1);
        assert_eq!(snapshot.hypotheses[0].support_count, 2);
        assert!(snapshot.hypotheses[0].confidence_bp > 1_000);
        assert_eq!(snapshot.recent_evidence.len(), 2);
    }

    #[test]
    fn rebuild_groups_relational_memory_without_fact_mutation() {
        let memories = [MemoryRecord {
            id: 4,
            time_ns: 10,
            kind: MemoryKind::Relational,
            content: 77,
            strength_bp: 5_000,
            evidence_id: 40,
            parent_event_id: 4,
            relation_key: other_relation_key(7, WorldObserverRole::Other.code()),
        }];
        let before = memories;

        let mut model = OtherModel::new();
        let invalid = model.rebuild(&memories);

        assert_eq!(invalid, 0);
        assert_eq!(memories, before);
        let snapshot = model.snapshot();
        assert_eq!(snapshot.identities.len(), 1);
        assert_eq!(snapshot.continuity_version, 40);
        assert_eq!(snapshot.recent_evidence[0].content_token, 77);
    }

    #[test]
    fn counter_evidence_records_counter_ref_without_deleting_support_evidence() {
        let mut model = OtherModel::new();
        let role = WorldObserverRole::Other.code();

        assert!(model.record_behavior(7, role, 10, 9, 1, 7, 0));
        assert!(model.record_counter(7, role, 12, 11, 2, 8, 0));

        let snapshot = model.snapshot();
        let hypothesis = &snapshot.hypotheses[0];
        assert_eq!(hypothesis.support_count, 1);
        assert_eq!(hypothesis.counter_count, 1);
        assert_eq!(hypothesis.support_evidence_id, 10);
        assert_eq!(hypothesis.counter_evidence_id, 12);
        assert_eq!(
            hypothesis.status_code,
            OtherHypothesisStatus::Countered.code()
        );
        assert_eq!(hypothesis.confidence_bp, 1_000);
        assert_eq!(snapshot.recent_evidence.len(), 2);
        assert!(snapshot
            .recent_evidence
            .iter()
            .any(|evidence| evidence.evidence_id == 10));
        assert!(snapshot
            .recent_evidence
            .iter()
            .any(|evidence| evidence.evidence_id == 12));

        let relationship = model
            .relationship_ref(other_relation_key(7, role))
            .expect("relationship reference");
        assert_eq!(relationship.counter_count, 1);
        assert_eq!(relationship.relation_weight_bp, 0);
    }

    #[test]
    fn stale_identity_decays_without_dropping_evidence_references() {
        let mut model = OtherModel::new();
        let role = WorldObserverRole::Other.code();

        assert!(model.record_behavior(7, role, 10, 9, 1, 7, 0));
        model.advance(2 + OTHER_STALE_AFTER_NS);

        let snapshot = model.snapshot();
        let hypothesis = &snapshot.hypotheses[0];
        assert_eq!(hypothesis.status_code, OtherHypothesisStatus::Stale.code());
        assert_eq!(hypothesis.confidence_bp, 1_000);
        assert_eq!(snapshot.recent_evidence.len(), 1);

        let relationship = model
            .relationship_ref(other_relation_key(7, role))
            .expect("relationship reference");
        assert_eq!(relationship.relation_weight_bp, 0);
    }

    #[test]
    fn rebuild_counts_invalid_relational_records_without_creating_identity() {
        let memories = [
            MemoryRecord {
                id: 4,
                time_ns: 10,
                kind: MemoryKind::Relational,
                content: 77,
                strength_bp: 5_000,
                evidence_id: 40,
                parent_event_id: 4,
                relation_key: other_relation_key(7, WorldObserverRole::Other.code()),
            },
            MemoryRecord {
                id: 5,
                time_ns: 11,
                kind: MemoryKind::Relational,
                content: 78,
                strength_bp: 5_000,
                evidence_id: 0,
                parent_event_id: 5,
                relation_key: other_relation_key(8, WorldObserverRole::Other.code()),
            },
        ];

        let mut model = OtherModel::new();
        let invalid = model.rebuild(&memories);

        assert_eq!(invalid, 1);
        let snapshot = model.snapshot();
        assert_eq!(snapshot.identities.len(), 1);
    }
}
