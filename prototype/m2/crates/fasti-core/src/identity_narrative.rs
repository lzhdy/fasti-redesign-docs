//! Numeric, bounded identity narrative versions and model migration reviews for M43.
//!
//! This module is an engineering ledger only. A narrative version is a numeric
//! version package: parent version, stably claimed value references, existing
//! fact references, content token, fingerprint, status, reason code, rollback
//! point, version bundle and logical time. It stores no prose, makes no
//! personality claim, does not infer subjective experience, grants no decision
//! authority and never rewrites memory, prior or growth facts: it can only cite
//! them by numeric identifier.
//!
//! A model migration review records the old and the new version bundle, forces
//! every affected claim into recheck through the ownership ledger, and keeps the
//! outcome with its rollback anchor. History is append only: old narrative
//! versions stay queryable, a rollback appends a new version, and a review row
//! is never rewritten.

use std::collections::BTreeMap;

use crate::identity_ownership::{
    IdentityEventType, IdentityOwnershipRegistry, IdentityRegistryError, IdentityReviewReason,
    IdentityTransitionRequest, IdentityValueStatus, IdentityVersionBundle,
    IDENTITY_LEDGER_SCHEMA_VERSION, MAX_IDENTITY_EVIDENCE_REFS,
    MAX_IDENTITY_FACT_REFS_PER_NARRATIVE, MAX_IDENTITY_MIGRATION_REVIEWS,
    MAX_IDENTITY_NARRATIVE_VERSIONS, MAX_IDENTITY_VALUES, MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE,
};

pub const IDENTITY_NARRATIVE_STATUS_COUNT: usize = 5;
pub const IDENTITY_MIGRATION_REVIEW_STATUS_COUNT: usize = 5;
pub const IDENTITY_MIGRATION_REVIEW_STEP_COUNT: usize = 2;
pub const MAX_IDENTITY_MIGRATION_ROWS: usize = 2 * MAX_IDENTITY_MIGRATION_REVIEWS;
pub const MAX_IDENTITY_MIGRATION_RESULT_CODE: u16 = 1_024;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityNarrativeStatus {
    Candidate = 0,
    Accepted = 1,
    Superseded = 2,
    RolledBack = 3,
    Rejected = 4,
}

impl IdentityNarrativeStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Candidate,
            1 => Self::Accepted,
            2 => Self::Superseded,
            3 => Self::RolledBack,
            4 => Self::Rejected,
            _ => return None,
        })
    }

    /// Statuses that carry a content token, a fingerprint and references.
    pub const fn carries_content(self) -> bool {
        matches!(self, Self::Candidate | Self::Accepted | Self::RolledBack)
    }

    /// Statuses that can act as the current narrative version.
    pub const fn is_current(self) -> bool {
        matches!(self, Self::Accepted | Self::RolledBack)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationReviewStatus {
    Pending = 0,
    Rechecked = 1,
    Held = 2,
    RolledBack = 3,
    FailedClosed = 4,
}

impl MigrationReviewStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Pending,
            1 => Self::Rechecked,
            2 => Self::Held,
            3 => Self::RolledBack,
            4 => Self::FailedClosed,
            _ => return None,
        })
    }

    pub const fn is_terminal(self) -> bool {
        !matches!(self, Self::Pending)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationReviewStep {
    Opened = 0,
    Resolved = 1,
}

impl MigrationReviewStep {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn from_code(code: u16) -> Option<Self> {
        Some(match code {
            0 => Self::Opened,
            1 => Self::Resolved,
            _ => return None,
        })
    }
}

/// One stably claimed value reference. `claim_event_seq` anchors the reference
/// to the ownership event that carried the claim, so a replay can verify the
/// anchor without depending on the final ledger state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentityNarrativeValueRef {
    pub value_token: u32,
    pub claim_event_seq: u64,
}

/// One immutable narrative version row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityNarrativeVersion {
    pub seq: u64,
    pub parent_seq: u64,
    pub status: IdentityNarrativeStatus,
    pub reason: IdentityReviewReason,
    pub content_token: u64,
    pub content_fingerprint: u64,
    pub value_refs: Vec<IdentityNarrativeValueRef>,
    pub fact_refs: Vec<u64>,
    pub rollback_to_seq: u64,
    pub versions: IdentityVersionBundle,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityNarrativeRequest {
    pub parent_seq: u64,
    pub status: IdentityNarrativeStatus,
    pub reason: IdentityReviewReason,
    pub content_token: u64,
    pub content_fingerprint: u64,
    pub value_refs: Vec<IdentityNarrativeValueRef>,
    pub fact_refs: Vec<u64>,
    pub rollback_to_seq: u64,
    pub versions: IdentityVersionBundle,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct IdentityNarrativeSnapshot {
    pub next_seq: u64,
    pub version_count: usize,
    pub versions: Vec<IdentityNarrativeVersion>,
}

/// Append-only narrative version chain. Every row is immutable; superseding and
/// rollback are expressed by appending new rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityNarrativeChain {
    next_seq: u64,
    versions: BTreeMap<u64, IdentityNarrativeVersion>,
}

impl Default for IdentityNarrativeChain {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityNarrativeChain {
    pub const fn new() -> Self {
        Self {
            next_seq: 1,
            versions: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.versions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.versions.is_empty()
    }

    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    pub fn head_seq(&self) -> u64 {
        self.versions.keys().next_back().copied().unwrap_or(0)
    }

    pub fn version(&self, seq: u64) -> Option<&IdentityNarrativeVersion> {
        self.versions.get(&seq)
    }

    pub fn versions(&self) -> impl Iterator<Item = &IdentityNarrativeVersion> {
        self.versions.values()
    }

    /// The current narrative version: the head row only when it was accepted or
    /// restored by a rollback. A candidate head or a marker head means there is
    /// no current version.
    pub fn current_version(&self) -> Option<&IdentityNarrativeVersion> {
        let head = self.versions.get(&self.head_seq())?;
        if head.status.is_current() {
            Some(head)
        } else {
            None
        }
    }

    pub fn child_of(&self, seq: u64) -> Option<&IdentityNarrativeVersion> {
        if seq == 0 {
            return None;
        }
        self.versions
            .values()
            .find(|version| version.parent_seq == seq)
    }

    pub fn is_superseded(&self, seq: u64) -> bool {
        self.child_of(seq).is_some()
    }

    pub fn snapshot(&self) -> IdentityNarrativeSnapshot {
        IdentityNarrativeSnapshot {
            next_seq: self.next_seq,
            version_count: self.versions.len(),
            versions: self.versions.values().cloned().collect(),
        }
    }

    /// Appends one narrative version. The ownership ledger is borrowed read
    /// only: a narrative can cite claims and facts but can never rewrite them.
    pub fn append(
        &mut self,
        registry: &IdentityOwnershipRegistry,
        request: IdentityNarrativeRequest,
    ) -> Result<IdentityNarrativeVersion, IdentityRegistryError> {
        if self.versions.len() >= MAX_IDENTITY_NARRATIVE_VERSIONS {
            return Err(IdentityRegistryError::Capacity);
        }
        let version = IdentityNarrativeVersion {
            seq: self.next_seq,
            parent_seq: request.parent_seq,
            status: request.status,
            reason: request.reason,
            content_token: request.content_token,
            content_fingerprint: request.content_fingerprint,
            value_refs: request.value_refs,
            fact_refs: request.fact_refs,
            rollback_to_seq: request.rollback_to_seq,
            versions: request.versions,
            at_ns: request.at_ns,
        };
        self.validate_row(&version, registry, true)?;
        self.versions.insert(version.seq, version.clone());
        self.next_seq += 1;
        Ok(version)
    }

    /// Rebuilds the chain from ordered rows. Replay checks structure, the
    /// parent chain and the claim anchors; it cannot re-check whether a claim
    /// was still current when the row was written, because later events may
    /// legitimately have moved the claim.
    pub fn restore(
        versions: Vec<IdentityNarrativeVersion>,
        registry: &IdentityOwnershipRegistry,
    ) -> Result<Self, IdentityRegistryError> {
        if versions.len() > MAX_IDENTITY_NARRATIVE_VERSIONS {
            return Err(IdentityRegistryError::Capacity);
        }
        let mut restored = Self::new();
        for (index, version) in versions.into_iter().enumerate() {
            let expected_seq = index as u64 + 1;
            if version.seq != expected_seq {
                return Err(IdentityRegistryError::UnknownSequence);
            }
            restored.validate_row(&version, registry, false)?;
            restored.versions.insert(version.seq, version);
            restored.next_seq = expected_seq + 1;
        }
        Ok(restored)
    }

    fn validate_row(
        &self,
        version: &IdentityNarrativeVersion,
        registry: &IdentityOwnershipRegistry,
        live: bool,
    ) -> Result<(), IdentityRegistryError> {
        if version.at_ns == 0 || version.versions.schema_version != IDENTITY_LEDGER_SCHEMA_VERSION {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        if version.parent_seq != self.head_seq() {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
        if let Some(head) = self.versions.get(&self.head_seq()) {
            if version.at_ns < head.at_ns {
                return Err(IdentityRegistryError::InvalidEntry);
            }
        }
        if !narrative_reason_allowed(version.status, version.reason) {
            return Err(IdentityRegistryError::InvalidEntry);
        }

        if !version.status.carries_content() {
            if version.content_token != 0
                || version.content_fingerprint != 0
                || version.rollback_to_seq != 0
                || !version.value_refs.is_empty()
                || !version.fact_refs.is_empty()
            {
                return Err(IdentityRegistryError::InvalidEntry);
            }
            return Ok(());
        }

        if version.content_token == 0 || version.content_fingerprint == 0 {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        validate_value_ref_shape(&version.value_refs)?;
        validate_fact_refs(&version.fact_refs)?;

        if version.status == IdentityNarrativeStatus::RolledBack {
            if version.rollback_to_seq == 0 || version.rollback_to_seq >= version.parent_seq {
                return Err(IdentityRegistryError::InvalidNarrativeReference);
            }
            let target = self
                .versions
                .get(&version.rollback_to_seq)
                .ok_or(IdentityRegistryError::InvalidNarrativeReference)?;
            if !target.status.is_current()
                || target.content_token != version.content_token
                || target.content_fingerprint != version.content_fingerprint
                || target.fact_refs != version.fact_refs
                || !same_value_token_set(&target.value_refs, &version.value_refs)
            {
                return Err(IdentityRegistryError::InvalidNarrativeReference);
            }
        } else if version.rollback_to_seq != 0 {
            return Err(IdentityRegistryError::InvalidEntry);
        }

        if live {
            validate_value_refs_live(registry, &version.value_refs, version.at_ns)
        } else {
            validate_value_ref_anchors(registry, &version.value_refs)
        }
    }
}

/// One affected claim of a migration review. `recheck_event_seq` anchors the
/// review to the recheck event it caused, and `resolved_status` records the
/// claim status observed when the review was closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentityMigrationValueRef {
    pub value_token: u32,
    pub recheck_event_seq: u64,
    pub resolved_status: IdentityValueStatus,
}

/// One immutable migration review row. A review is opened once and resolved at
/// most once; both steps are appended rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMigrationReviewRow {
    pub seq: u64,
    pub review_seq: u64,
    pub step: MigrationReviewStep,
    pub from_versions: IdentityVersionBundle,
    pub to_versions: IdentityVersionBundle,
    pub input_snapshot_fingerprint: u64,
    pub affected_refs: Vec<IdentityMigrationValueRef>,
    pub evidence_refs: Vec<u64>,
    pub status: MigrationReviewStatus,
    pub reason: IdentityReviewReason,
    pub result_code: u16,
    pub rollback_narrative_seq: u64,
    pub at_ns: u64,
}

/// Derived current view of one migration review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMigrationReview {
    pub seq: u64,
    pub from_versions: IdentityVersionBundle,
    pub to_versions: IdentityVersionBundle,
    pub input_snapshot_fingerprint: u64,
    pub affected_refs: Vec<IdentityMigrationValueRef>,
    pub evidence_refs: Vec<u64>,
    pub status: MigrationReviewStatus,
    pub reason: IdentityReviewReason,
    pub result_code: u16,
    pub rollback_narrative_seq: u64,
    pub opened_at_ns: u64,
    pub resolved_at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMigrationReviewRequest {
    pub from_versions: IdentityVersionBundle,
    pub to_versions: IdentityVersionBundle,
    pub input_snapshot_fingerprint: u64,
    pub affected_value_tokens: Vec<u32>,
    pub evidence_refs: Vec<u64>,
    pub reason: IdentityReviewReason,
    pub rollback_narrative_seq: u64,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMigrationResolveRequest {
    pub review_seq: u64,
    pub status: MigrationReviewStatus,
    pub reason: IdentityReviewReason,
    pub result_code: u16,
    pub evidence_refs: Vec<u64>,
    pub at_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct IdentityMigrationSnapshot {
    pub next_review_seq: u64,
    pub next_row_seq: u64,
    pub row_count: usize,
    pub rows: Vec<ModelMigrationReviewRow>,
}

/// Append-only ledger of model migration reviews.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityMigrationLedger {
    next_review_seq: u64,
    next_row_seq: u64,
    rows: BTreeMap<u64, ModelMigrationReviewRow>,
}

impl Default for IdentityMigrationLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityMigrationLedger {
    pub const fn new() -> Self {
        Self {
            next_review_seq: 1,
            next_row_seq: 1,
            rows: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.review_count()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn next_review_seq(&self) -> u64 {
        self.next_review_seq
    }

    pub fn next_row_seq(&self) -> u64 {
        self.next_row_seq
    }

    pub fn row(&self, seq: u64) -> Option<&ModelMigrationReviewRow> {
        self.rows.get(&seq)
    }

    pub fn rows(&self) -> impl Iterator<Item = &ModelMigrationReviewRow> {
        self.rows.values()
    }

    pub fn review(&self, review_seq: u64) -> Option<ModelMigrationReview> {
        let open = self.open_row(review_seq)?;
        let resolved = self.resolved_row(review_seq);
        Some(ModelMigrationReview {
            seq: review_seq,
            from_versions: open.from_versions,
            to_versions: open.to_versions,
            input_snapshot_fingerprint: open.input_snapshot_fingerprint,
            affected_refs: resolved.map_or_else(
                || open.affected_refs.clone(),
                |row| row.affected_refs.clone(),
            ),
            evidence_refs: resolved.map_or_else(
                || open.evidence_refs.clone(),
                |row| row.evidence_refs.clone(),
            ),
            status: resolved.map_or(MigrationReviewStatus::Pending, |row| row.status),
            reason: resolved.map_or(open.reason, |row| row.reason),
            result_code: resolved.map_or(0, |row| row.result_code),
            rollback_narrative_seq: open.rollback_narrative_seq,
            opened_at_ns: open.at_ns,
            resolved_at_ns: resolved.map_or(0, |row| row.at_ns),
        })
    }

    pub fn reviews(&self) -> Vec<ModelMigrationReview> {
        self.rows
            .values()
            .filter(|row| row.step == MigrationReviewStep::Opened)
            .map(|row| {
                self.review(row.review_seq)
                    .expect("open row derives a review")
            })
            .collect()
    }

    pub fn snapshot(&self) -> IdentityMigrationSnapshot {
        IdentityMigrationSnapshot {
            next_review_seq: self.next_review_seq,
            next_row_seq: self.next_row_seq,
            row_count: self.rows.len(),
            rows: self.rows.values().cloned().collect(),
        }
    }

    /// Opens one migration review and forces every affected claim into
    /// `RecheckRequired`. The ownership ledger is mutated on a working clone and
    /// replaced only when every recheck transition succeeded, so a rejected
    /// review leaves the ledger exactly as it was.
    pub fn open_review(
        &mut self,
        registry: &mut IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
        request: ModelMigrationReviewRequest,
    ) -> Result<ModelMigrationReview, IdentityRegistryError> {
        if self.review_count() >= MAX_IDENTITY_MIGRATION_REVIEWS
            || self.rows.len() >= MAX_IDENTITY_MIGRATION_ROWS
        {
            return Err(IdentityRegistryError::Capacity);
        }
        validate_review_shape(
            &request.from_versions,
            &request.to_versions,
            request.input_snapshot_fingerprint,
            request.reason,
            request.rollback_narrative_seq,
            request.at_ns,
            narratives,
        )?;
        validate_affected_tokens(&request.affected_value_tokens)?;
        validate_migration_evidence(&request.evidence_refs)?;

        let mut working = registry.clone();
        let mut affected_refs = Vec::with_capacity(request.affected_value_tokens.len());
        for token in &request.affected_value_tokens {
            let (parent_event_seq, scope) = {
                let record = working
                    .value(*token)
                    .ok_or(IdentityRegistryError::UnknownValue)?;
                (record.latest_event_seq, record.current_scope)
            };
            let event = working.apply_transition(IdentityTransitionRequest {
                value_token: *token,
                event_type: IdentityEventType::RecheckRequired,
                to_status: IdentityValueStatus::RecheckRequired,
                reason: IdentityReviewReason::ModelMigration,
                support_refs: request.evidence_refs.clone(),
                counter_refs: Vec::new(),
                alternative_code: 0,
                review_due_at_ns: 0,
                confidence_bp: 0,
                parent_event_seq,
                rollback_to_seq: 0,
                scope,
                understanding: None,
                versions: request.to_versions,
                at_ns: request.at_ns,
            })?;
            affected_refs.push(IdentityMigrationValueRef {
                value_token: *token,
                recheck_event_seq: event.seq,
                resolved_status: IdentityValueStatus::RecheckRequired,
            });
        }

        let row = ModelMigrationReviewRow {
            seq: self.next_row_seq,
            review_seq: self.next_review_seq,
            step: MigrationReviewStep::Opened,
            from_versions: request.from_versions,
            to_versions: request.to_versions,
            input_snapshot_fingerprint: request.input_snapshot_fingerprint,
            affected_refs,
            evidence_refs: request.evidence_refs,
            status: MigrationReviewStatus::Pending,
            reason: request.reason,
            result_code: 0,
            rollback_narrative_seq: request.rollback_narrative_seq,
            at_ns: request.at_ns,
        };
        *registry = working;
        self.rows.insert(row.seq, row);
        self.next_row_seq += 1;
        self.next_review_seq += 1;
        Ok(self
            .review(self.next_review_seq - 1)
            .expect("opened review"))
    }

    /// Closes one review. The declared outcome must equal the outcome derived
    /// from the affected claims, so a review can never claim continuity while a
    /// claim is still pending recheck, exited or rolled back.
    pub fn resolve_review(
        &mut self,
        registry: &IdentityOwnershipRegistry,
        request: ModelMigrationResolveRequest,
    ) -> Result<ModelMigrationReview, IdentityRegistryError> {
        if self.rows.len() >= MAX_IDENTITY_MIGRATION_ROWS {
            return Err(IdentityRegistryError::Capacity);
        }
        let open = self
            .open_row(request.review_seq)
            .ok_or(IdentityRegistryError::UnknownSequence)?
            .clone();
        if self.resolved_row(request.review_seq).is_some() {
            return Err(IdentityRegistryError::InvalidTransition);
        }
        if !request.status.is_terminal()
            || request.reason != IdentityReviewReason::ModelMigration
            || request.at_ns == 0
            || request.at_ns < open.at_ns
            || request.result_code > MAX_IDENTITY_MIGRATION_RESULT_CODE
        {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        validate_migration_evidence(&request.evidence_refs)?;

        let mut affected_refs = open.affected_refs.clone();
        for reference in affected_refs.iter_mut() {
            let record = registry
                .value(reference.value_token)
                .ok_or(IdentityRegistryError::UnknownValue)?;
            reference.resolved_status = record.current_status;
        }
        if derive_migration_outcome(&affected_refs) != request.status {
            return Err(IdentityRegistryError::MigrationMismatch);
        }

        let row = ModelMigrationReviewRow {
            seq: self.next_row_seq,
            review_seq: request.review_seq,
            step: MigrationReviewStep::Resolved,
            from_versions: open.from_versions,
            to_versions: open.to_versions,
            input_snapshot_fingerprint: open.input_snapshot_fingerprint,
            affected_refs,
            evidence_refs: request.evidence_refs,
            status: request.status,
            reason: request.reason,
            result_code: request.result_code,
            rollback_narrative_seq: open.rollback_narrative_seq,
            at_ns: request.at_ns,
        };
        self.rows.insert(row.seq, row);
        self.next_row_seq += 1;
        Ok(self.review(request.review_seq).expect("resolved review"))
    }

    /// Rebuilds the ledger from ordered rows. Replay re-derives every outcome
    /// from the recorded claim statuses, so a tampered row cannot survive.
    pub fn restore(
        rows: Vec<ModelMigrationReviewRow>,
        registry: &IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
    ) -> Result<Self, IdentityRegistryError> {
        if rows.len() > MAX_IDENTITY_MIGRATION_ROWS {
            return Err(IdentityRegistryError::Capacity);
        }
        let mut restored = Self::new();
        for (index, row) in rows.into_iter().enumerate() {
            let expected_seq = index as u64 + 1;
            if row.seq != expected_seq {
                return Err(IdentityRegistryError::UnknownSequence);
            }
            restored.validate_row(&row, registry, narratives)?;
            if row.step == MigrationReviewStep::Opened {
                restored.next_review_seq = row.review_seq + 1;
            }
            restored.rows.insert(row.seq, row);
            restored.next_row_seq = expected_seq + 1;
        }
        Ok(restored)
    }

    fn validate_row(
        &self,
        row: &ModelMigrationReviewRow,
        registry: &IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
    ) -> Result<(), IdentityRegistryError> {
        validate_review_shape(
            &row.from_versions,
            &row.to_versions,
            row.input_snapshot_fingerprint,
            row.reason,
            row.rollback_narrative_seq,
            row.at_ns,
            narratives,
        )?;
        validate_affected_refs(&row.affected_refs)?;
        validate_migration_evidence(&row.evidence_refs)?;
        if row.result_code > MAX_IDENTITY_MIGRATION_RESULT_CODE {
            return Err(IdentityRegistryError::InvalidEntry);
        }

        match row.step {
            MigrationReviewStep::Opened => {
                if row.review_seq != self.next_review_seq {
                    return Err(IdentityRegistryError::UnknownSequence);
                }
                if row.status != MigrationReviewStatus::Pending || row.result_code != 0 {
                    return Err(IdentityRegistryError::InvalidEntry);
                }
                for reference in &row.affected_refs {
                    if reference.resolved_status != IdentityValueStatus::RecheckRequired {
                        return Err(IdentityRegistryError::InvalidEntry);
                    }
                    let event = registry
                        .event(reference.recheck_event_seq)
                        .ok_or(IdentityRegistryError::InvalidNarrativeReference)?;
                    if event.value_token != reference.value_token
                        || event.event_type != IdentityEventType::RecheckRequired
                    {
                        return Err(IdentityRegistryError::InvalidNarrativeReference);
                    }
                }
            }
            MigrationReviewStep::Resolved => {
                let open = self
                    .open_row(row.review_seq)
                    .ok_or(IdentityRegistryError::UnknownSequence)?;
                if self.resolved_row(row.review_seq).is_some() {
                    return Err(IdentityRegistryError::InvalidTransition);
                }
                if !row.status.is_terminal() || row.at_ns < open.at_ns {
                    return Err(IdentityRegistryError::InvalidEntry);
                }
                if row.from_versions != open.from_versions
                    || row.to_versions != open.to_versions
                    || row.input_snapshot_fingerprint != open.input_snapshot_fingerprint
                    || row.rollback_narrative_seq != open.rollback_narrative_seq
                    || row.affected_refs.len() != open.affected_refs.len()
                {
                    return Err(IdentityRegistryError::MigrationMismatch);
                }
                for reference in &row.affected_refs {
                    let matched = open.affected_refs.iter().any(|candidate| {
                        candidate.value_token == reference.value_token
                            && candidate.recheck_event_seq == reference.recheck_event_seq
                    });
                    if !matched {
                        return Err(IdentityRegistryError::MigrationMismatch);
                    }
                }
                if derive_migration_outcome(&row.affected_refs) != row.status {
                    return Err(IdentityRegistryError::MigrationMismatch);
                }
            }
        }
        Ok(())
    }

    fn open_row(&self, review_seq: u64) -> Option<&ModelMigrationReviewRow> {
        self.rows
            .values()
            .find(|row| row.review_seq == review_seq && row.step == MigrationReviewStep::Opened)
    }

    fn resolved_row(&self, review_seq: u64) -> Option<&ModelMigrationReviewRow> {
        self.rows
            .values()
            .find(|row| row.review_seq == review_seq && row.step == MigrationReviewStep::Resolved)
    }

    fn review_count(&self) -> usize {
        self.rows
            .values()
            .filter(|row| row.step == MigrationReviewStep::Opened)
            .count()
    }
}

fn narrative_reason_allowed(status: IdentityNarrativeStatus, reason: IdentityReviewReason) -> bool {
    use IdentityNarrativeStatus as Status;
    use IdentityReviewReason as Reason;

    match status {
        Status::Candidate => matches!(
            reason,
            Reason::NewEvidence
                | Reason::ContextSwitch
                | Reason::ReviewDue
                | Reason::ModelMigration
        ),
        Status::Accepted => matches!(
            reason,
            Reason::NewEvidence | Reason::ReviewDue | Reason::ContextSwitch
        ),
        Status::Superseded => matches!(
            reason,
            Reason::NewEvidence | Reason::ContextSwitch | Reason::VersionRollback
        ),
        Status::RolledBack => matches!(
            reason,
            Reason::VersionRollback
                | Reason::CounterEvidence
                | Reason::ModelMigration
                | Reason::SafetyHold
        ),
        Status::Rejected => matches!(
            reason,
            Reason::CounterEvidence
                | Reason::NewEvidence
                | Reason::ReviewDue
                | Reason::SafetyHold
                | Reason::ModelMigration
        ),
    }
}

fn validate_value_ref_shape(
    refs: &[IdentityNarrativeValueRef],
) -> Result<(), IdentityRegistryError> {
    if refs.is_empty() || refs.len() > MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    let mut seen: Vec<u32> = Vec::with_capacity(refs.len());
    for reference in refs {
        if reference.value_token == 0
            || reference.claim_event_seq == 0
            || seen.contains(&reference.value_token)
        {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
        seen.push(reference.value_token);
    }
    Ok(())
}

fn validate_fact_refs(refs: &[u64]) -> Result<(), IdentityRegistryError> {
    if refs.is_empty() || refs.len() > MAX_IDENTITY_FACT_REFS_PER_NARRATIVE {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    let mut seen: Vec<u64> = Vec::with_capacity(refs.len());
    for fact_id in refs {
        if *fact_id == 0 || seen.contains(fact_id) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(*fact_id);
    }
    Ok(())
}

fn validate_value_refs_live(
    registry: &IdentityOwnershipRegistry,
    refs: &[IdentityNarrativeValueRef],
    at_ns: u64,
) -> Result<(), IdentityRegistryError> {
    for reference in refs {
        let record = registry
            .value(reference.value_token)
            .ok_or(IdentityRegistryError::InvalidNarrativeReference)?;
        if record.current_status != IdentityValueStatus::StablyClaimed {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
        if reference.claim_event_seq != record.latest_event_seq {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
        let event = registry
            .event(reference.claim_event_seq)
            .ok_or(IdentityRegistryError::InvalidNarrativeReference)?;
        if event.value_token != reference.value_token
            || event.to_status != IdentityValueStatus::StablyClaimed
        {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
        if registry
            .value_conflicts(reference.value_token)
            .any(|conflict| conflict.resolution.is_none() || conflict.dissent_alive)
        {
            return Err(IdentityRegistryError::ActiveConflict);
        }
        if record.review_due_at_ns != 0 && at_ns >= record.review_due_at_ns {
            return Err(IdentityRegistryError::ReviewDue);
        }
    }
    Ok(())
}

fn validate_value_ref_anchors(
    registry: &IdentityOwnershipRegistry,
    refs: &[IdentityNarrativeValueRef],
) -> Result<(), IdentityRegistryError> {
    for reference in refs {
        let event = registry
            .event(reference.claim_event_seq)
            .ok_or(IdentityRegistryError::InvalidNarrativeReference)?;
        if event.value_token != reference.value_token
            || event.to_status != IdentityValueStatus::StablyClaimed
        {
            return Err(IdentityRegistryError::InvalidNarrativeReference);
        }
    }
    Ok(())
}

fn same_value_token_set(
    left: &[IdentityNarrativeValueRef],
    right: &[IdentityNarrativeValueRef],
) -> bool {
    left.len() == right.len()
        && left.iter().all(|entry| {
            right
                .iter()
                .any(|other| other.value_token == entry.value_token)
        })
}

fn versions_differ(from: &IdentityVersionBundle, to: &IdentityVersionBundle) -> bool {
    from.schema_version != to.schema_version
        || from.protocol_version != to.protocol_version
        || from.prompt_version != to.prompt_version
        || from.model_version != to.model_version
}

fn validate_review_shape(
    from_versions: &IdentityVersionBundle,
    to_versions: &IdentityVersionBundle,
    input_snapshot_fingerprint: u64,
    reason: IdentityReviewReason,
    rollback_narrative_seq: u64,
    at_ns: u64,
    narratives: &IdentityNarrativeChain,
) -> Result<(), IdentityRegistryError> {
    if at_ns == 0
        || input_snapshot_fingerprint == 0
        || from_versions.schema_version == 0
        || from_versions.model_version == 0
        || to_versions.model_version == 0
    {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    if to_versions.schema_version != IDENTITY_LEDGER_SCHEMA_VERSION {
        return Err(IdentityRegistryError::MigrationMismatch);
    }
    if !versions_differ(from_versions, to_versions) {
        return Err(IdentityRegistryError::MigrationMismatch);
    }
    if reason != IdentityReviewReason::ModelMigration {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    if rollback_narrative_seq != 0 && narratives.version(rollback_narrative_seq).is_none() {
        return Err(IdentityRegistryError::InvalidNarrativeReference);
    }
    Ok(())
}

fn validate_affected_tokens(tokens: &[u32]) -> Result<(), IdentityRegistryError> {
    if tokens.is_empty() || tokens.len() > MAX_IDENTITY_VALUES {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    let mut seen: Vec<u32> = Vec::with_capacity(tokens.len());
    for token in tokens {
        if *token == 0 || seen.contains(token) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(*token);
    }
    Ok(())
}

fn validate_affected_refs(refs: &[IdentityMigrationValueRef]) -> Result<(), IdentityRegistryError> {
    if refs.is_empty() || refs.len() > MAX_IDENTITY_VALUES {
        return Err(IdentityRegistryError::InvalidEntry);
    }
    let mut seen: Vec<u32> = Vec::with_capacity(refs.len());
    for reference in refs {
        if reference.value_token == 0
            || reference.recheck_event_seq == 0
            || seen.contains(&reference.value_token)
        {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(reference.value_token);
    }
    Ok(())
}

fn validate_migration_evidence(refs: &[u64]) -> Result<(), IdentityRegistryError> {
    if refs.is_empty() || refs.len() > MAX_IDENTITY_EVIDENCE_REFS {
        return Err(IdentityRegistryError::MissingEvidence);
    }
    let mut seen: Vec<u64> = Vec::with_capacity(refs.len());
    for evidence_id in refs {
        if *evidence_id == 0 || seen.contains(evidence_id) {
            return Err(IdentityRegistryError::InvalidEntry);
        }
        seen.push(*evidence_id);
    }
    Ok(())
}

/// Derives the review outcome from the affected claim statuses. The weakest
/// claim decides: anything unresolved, exited or outside the recheck result
/// set fails the review closed.
fn derive_migration_outcome(refs: &[IdentityMigrationValueRef]) -> MigrationReviewStatus {
    let mut failed_closed = false;
    let mut rolled_back = false;
    let mut held = false;
    for reference in refs {
        match reference.resolved_status {
            IdentityValueStatus::StablyClaimed => {}
            IdentityValueStatus::Held | IdentityValueStatus::Countered => held = true,
            IdentityValueStatus::RolledBack => rolled_back = true,
            _ => failed_closed = true,
        }
    }
    if failed_closed {
        MigrationReviewStatus::FailedClosed
    } else if rolled_back {
        MigrationReviewStatus::RolledBack
    } else if held {
        MigrationReviewStatus::Held
    } else {
        MigrationReviewStatus::Rechecked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity_ownership::{
        IdentityConflictKind, IdentityConflictOpenRequest, IdentityConflictResolution,
        IdentityConflictResolveRequest, IdentityOwnershipEvent, IdentityScopeCode,
        IdentityUnderstandingReceipt, IdentityValueKind, IdentityValueRegistrationRequest,
    };
    use crate::stable_provenance::StableProvenanceSource;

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

    fn base_time(index: u64) -> u64 {
        1_000 + index * 100_000
    }

    fn registration(token: u32, index: u64) -> IdentityValueRegistrationRequest {
        IdentityValueRegistrationRequest {
            value_token: token,
            content_token: 100 + u64::from(token),
            content_fingerprint: 1_000 + u64::from(token),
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
            versions: versions(7),
            created_at_ns: base_time(index),
            expires_at_ns: 0,
        }
    }

    fn transition(
        token: u32,
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
        reason: IdentityReviewReason,
        parent_event_seq: u64,
        at_ns: u64,
        review_due_at_ns: u64,
    ) -> IdentityTransitionRequest {
        IdentityTransitionRequest {
            value_token: token,
            event_type,
            to_status,
            reason,
            support_refs: vec![901, 902],
            counter_refs: vec![903],
            alternative_code: 5,
            review_due_at_ns,
            confidence_bp: 6_000,
            parent_event_seq,
            rollback_to_seq: 0,
            scope: IdentityScopeCode::SocialContext,
            understanding: Some(receipt()),
            versions: versions(7),
            at_ns,
        }
    }

    fn claim_to_stable(registry: &mut IdentityOwnershipRegistry, token: u32, index: u64) {
        let created = base_time(index);
        registry
            .register_value(registration(token, index))
            .expect("registered");
        let mut head = 0;
        for (event_type, to_status, offset, due_offset) in [
            (
                IdentityEventType::InterpretationUpdated,
                IdentityValueStatus::CandidateValue,
                100,
                0,
            ),
            (
                IdentityEventType::TentativelyAccepted,
                IdentityValueStatus::TentativelyAccepted,
                200,
                50_000,
            ),
            (
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                300,
                60_000,
            ),
        ] {
            let due = if due_offset == 0 {
                0
            } else {
                created + due_offset
            };
            let event = registry
                .apply_transition(transition(
                    token,
                    event_type,
                    to_status,
                    IdentityReviewReason::NewEvidence,
                    head,
                    created + offset,
                    due,
                ))
                .expect("transition");
            head = event.seq;
        }
    }

    fn stable_registry(tokens: &[u32]) -> IdentityOwnershipRegistry {
        let mut registry = IdentityOwnershipRegistry::new();
        for (index, token) in tokens.iter().enumerate() {
            claim_to_stable(&mut registry, *token, index as u64);
        }
        registry
    }

    fn head_event_seq(registry: &IdentityOwnershipRegistry, token: u32) -> u64 {
        registry.value(token).expect("value").latest_event_seq
    }

    fn narrative_request(
        status: IdentityNarrativeStatus,
        parent_seq: u64,
        token: u32,
        claim_event_seq: u64,
        at_ns: u64,
    ) -> IdentityNarrativeRequest {
        IdentityNarrativeRequest {
            parent_seq,
            status,
            reason: IdentityReviewReason::NewEvidence,
            content_token: 700,
            content_fingerprint: 7_000,
            value_refs: vec![IdentityNarrativeValueRef {
                value_token: token,
                claim_event_seq,
            }],
            fact_refs: vec![800, 801],
            rollback_to_seq: 0,
            versions: versions(7),
            at_ns,
        }
    }

    fn marker_request(
        status: IdentityNarrativeStatus,
        parent_seq: u64,
        at_ns: u64,
    ) -> IdentityNarrativeRequest {
        IdentityNarrativeRequest {
            parent_seq,
            status,
            reason: IdentityReviewReason::ContextSwitch,
            content_token: 0,
            content_fingerprint: 0,
            value_refs: Vec::new(),
            fact_refs: Vec::new(),
            rollback_to_seq: 0,
            versions: versions(7),
            at_ns,
        }
    }

    fn review_request(at_ns: u64) -> ModelMigrationReviewRequest {
        ModelMigrationReviewRequest {
            from_versions: versions(7),
            to_versions: versions(8),
            input_snapshot_fingerprint: 5_000,
            affected_value_tokens: vec![10],
            evidence_refs: vec![601, 602],
            reason: IdentityReviewReason::ModelMigration,
            rollback_narrative_seq: 0,
            at_ns,
        }
    }

    fn resolve_request(status: MigrationReviewStatus, at_ns: u64) -> ModelMigrationResolveRequest {
        ModelMigrationResolveRequest {
            review_seq: 1,
            status,
            reason: IdentityReviewReason::ModelMigration,
            result_code: 2,
            evidence_refs: vec![611],
            at_ns,
        }
    }

    fn recheck(
        registry: &mut IdentityOwnershipRegistry,
        to_status: IdentityValueStatus,
        at_ns: u64,
    ) -> IdentityOwnershipEvent {
        let head = head_event_seq(registry, 10);
        let mut request = transition(
            10,
            IdentityEventType::MigrationRechecked,
            to_status,
            IdentityReviewReason::ModelMigration,
            head,
            at_ns,
            80_000,
        );
        request.versions = versions(8);
        registry.apply_transition(request).expect("rechecked")
    }

    #[test]
    fn empty_chain_has_no_versions_and_genesis_requires_zero_parent() {
        let registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        assert!(chain.is_empty());
        assert_eq!(chain.len(), 0);
        assert_eq!(chain.head_seq(), 0);
        assert_eq!(chain.next_seq(), 1);
        assert!(chain.current_version().is_none());

        let orphan = narrative_request(
            IdentityNarrativeStatus::Accepted,
            7,
            10,
            head_event_seq(&registry, 10),
            2_000,
        );
        assert_eq!(
            chain.append(&registry, orphan).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let genesis = chain
            .append(
                &registry,
                narrative_request(
                    IdentityNarrativeStatus::Accepted,
                    0,
                    10,
                    head_event_seq(&registry, 10),
                    2_000,
                ),
            )
            .expect("genesis");
        assert_eq!(genesis.seq, 1);
        assert_eq!(genesis.parent_seq, 0);
        assert_eq!(chain.head_seq(), 1);
        assert_eq!(chain.current_version().map(|version| version.seq), Some(1));
        assert!(!chain.is_superseded(1));
    }

    #[test]
    fn narrative_can_only_reference_stably_claimed_values() {
        let mut registry = IdentityOwnershipRegistry::new();
        registry
            .register_value(registration(10, 0))
            .expect("registered");
        let mut chain = IdentityNarrativeChain::new();

        let candidate = registry
            .apply_transition(transition(
                10,
                IdentityEventType::InterpretationUpdated,
                IdentityValueStatus::CandidateValue,
                IdentityReviewReason::NewEvidence,
                0,
                1_100,
                0,
            ))
            .expect("candidate");
        assert_eq!(
            chain
                .append(
                    &registry,
                    narrative_request(
                        IdentityNarrativeStatus::Accepted,
                        0,
                        10,
                        candidate.seq,
                        1_200
                    )
                )
                .err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );
        assert_eq!(
            chain
                .append(
                    &registry,
                    narrative_request(IdentityNarrativeStatus::Accepted, 0, 99, 1, 1_200)
                )
                .err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let tentative = registry
            .apply_transition(transition(
                10,
                IdentityEventType::TentativelyAccepted,
                IdentityValueStatus::TentativelyAccepted,
                IdentityReviewReason::NewEvidence,
                candidate.seq,
                1_200,
                50_000,
            ))
            .expect("tentative");
        assert_eq!(
            chain
                .append(
                    &registry,
                    narrative_request(
                        IdentityNarrativeStatus::Accepted,
                        0,
                        10,
                        tentative.seq,
                        1_300
                    )
                )
                .err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let stable = registry
            .apply_transition(transition(
                10,
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                IdentityReviewReason::NewEvidence,
                tentative.seq,
                1_300,
                60_000,
            ))
            .expect("stable");
        let version = chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, stable.seq, 1_400),
            )
            .expect("narrative");
        assert_eq!(version.value_refs[0].claim_event_seq, stable.seq);

        let stale = narrative_request(
            IdentityNarrativeStatus::Candidate,
            version.seq,
            10,
            tentative.seq,
            1_500,
        );
        assert_eq!(
            chain.append(&registry, stale).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );
    }

    #[test]
    fn missing_parent_and_non_head_parent_are_rejected() {
        let registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, anchor, 2_000),
            )
            .expect("genesis");
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 1, 10, anchor, 2_100),
            )
            .expect("second");

        for parent_seq in [9, 1, 0] {
            let request = narrative_request(
                IdentityNarrativeStatus::Accepted,
                parent_seq,
                10,
                anchor,
                2_200,
            );
            assert_eq!(
                chain.append(&registry, request).err(),
                Some(IdentityRegistryError::InvalidNarrativeReference)
            );
        }
        assert_eq!(chain.len(), 2);
    }

    #[test]
    fn old_versions_stay_traceable_and_markers_clear_the_current_version() {
        let registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, anchor, 2_000),
            )
            .expect("genesis");
        let second = chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 1, 10, anchor, 2_100),
            )
            .expect("second");
        assert_eq!(second.parent_seq, 1);
        assert!(chain.is_superseded(1));
        assert_eq!(chain.child_of(1).map(|version| version.seq), Some(2));
        assert_eq!(chain.current_version().map(|version| version.seq), Some(2));

        chain
            .append(
                &registry,
                marker_request(IdentityNarrativeStatus::Superseded, 2, 2_200),
            )
            .expect("superseded marker");
        assert!(chain.current_version().is_none());
        assert_eq!(chain.versions().count(), 3);
        assert_eq!(
            chain.version(1).map(|version| version.status),
            Some(IdentityNarrativeStatus::Accepted)
        );

        let mut marker_with_content =
            narrative_request(IdentityNarrativeStatus::Superseded, 3, 10, anchor, 2_300);
        marker_with_content.reason = IdentityReviewReason::ContextSwitch;
        assert_eq!(
            chain.append(&registry, marker_with_content).err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut rollback_to_marker =
            narrative_request(IdentityNarrativeStatus::RolledBack, 3, 10, anchor, 2_300);
        rollback_to_marker.rollback_to_seq = 3;
        rollback_to_marker.reason = IdentityReviewReason::VersionRollback;
        assert_eq!(
            chain.append(&registry, rollback_to_marker).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );
    }

    #[test]
    fn rollback_appends_a_new_version_and_reanchors_the_claim() {
        let mut registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let first_anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(
                    IdentityNarrativeStatus::Accepted,
                    0,
                    10,
                    first_anchor,
                    2_000,
                ),
            )
            .expect("genesis");
        let mut second = narrative_request(
            IdentityNarrativeStatus::Accepted,
            1,
            10,
            first_anchor,
            2_050,
        );
        second.content_token = 701;
        second.content_fingerprint = 7_001;
        chain.append(&registry, second).expect("second version");

        let mut review = transition(
            10,
            IdentityEventType::Reviewed,
            IdentityValueStatus::StablyClaimed,
            IdentityReviewReason::ReviewDue,
            first_anchor,
            2_100,
            70_000,
        );
        review.support_refs = vec![911];
        review.counter_refs = Vec::new();
        let reviewed = registry.apply_transition(review).expect("review");

        let stale = narrative_request(
            IdentityNarrativeStatus::Accepted,
            2,
            10,
            first_anchor,
            2_200,
        );
        assert_eq!(
            chain.append(&registry, stale).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut rollback = narrative_request(
            IdentityNarrativeStatus::RolledBack,
            2,
            10,
            reviewed.seq,
            2_300,
        );
        rollback.rollback_to_seq = 1;
        rollback.reason = IdentityReviewReason::VersionRollback;
        let restored = chain.append(&registry, rollback).expect("rollback");
        assert_eq!(restored.seq, 3);
        assert_eq!(restored.status, IdentityNarrativeStatus::RolledBack);
        assert_eq!(restored.content_fingerprint, 7_000);
        assert_eq!(restored.value_refs[0].claim_event_seq, reviewed.seq);
        assert_eq!(chain.current_version().map(|version| version.seq), Some(3));
        assert!(chain.is_superseded(1));
        assert!(chain.is_superseded(2));
        assert_eq!(
            chain.version(1).map(|version| version.status),
            Some(IdentityNarrativeStatus::Accepted)
        );
        assert_eq!(
            chain.version(2).map(|version| version.content_fingerprint),
            Some(7_001)
        );

        let mut mismatch = narrative_request(
            IdentityNarrativeStatus::RolledBack,
            3,
            10,
            reviewed.seq,
            2_400,
        );
        mismatch.rollback_to_seq = 1;
        mismatch.reason = IdentityReviewReason::VersionRollback;
        mismatch.content_fingerprint = 7_002;
        assert_eq!(
            chain.append(&registry, mismatch).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut unknown_target = narrative_request(
            IdentityNarrativeStatus::RolledBack,
            3,
            10,
            reviewed.seq,
            2_400,
        );
        unknown_target.rollback_to_seq = 9;
        unknown_target.reason = IdentityReviewReason::VersionRollback;
        assert_eq!(
            chain.append(&registry, unknown_target).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut same_as_head = narrative_request(
            IdentityNarrativeStatus::RolledBack,
            3,
            10,
            reviewed.seq,
            2_400,
        );
        same_as_head.rollback_to_seq = 3;
        same_as_head.reason = IdentityReviewReason::VersionRollback;
        assert_eq!(
            chain.append(&registry, same_as_head).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );
    }

    #[test]
    fn exited_values_cannot_enter_new_versions_but_old_versions_remain() {
        let mut registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, anchor, 2_000),
            )
            .expect("genesis");

        let exit = transition(
            10,
            IdentityEventType::Withdrawn,
            IdentityValueStatus::Withdrawn,
            IdentityReviewReason::CounterEvidence,
            anchor,
            2_100,
            0,
        );
        registry.apply_transition(exit).expect("exit");

        let blocked = narrative_request(IdentityNarrativeStatus::Accepted, 1, 10, anchor, 2_200);
        assert_eq!(
            chain.append(&registry, blocked).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let restored = IdentityNarrativeChain::restore(chain.snapshot().versions, &registry)
            .expect("replay keeps the old version");
        assert_eq!(restored.snapshot(), chain.snapshot());
        assert_eq!(
            restored
                .version(1)
                .map(|version| version.value_refs[0].claim_event_seq),
            Some(anchor)
        );
    }

    #[test]
    fn narrative_append_never_touches_the_ownership_ledger() {
        let registry = stable_registry(&[10]);
        let before = registry.snapshot();
        let mut chain = IdentityNarrativeChain::new();
        chain
            .append(
                &registry,
                narrative_request(
                    IdentityNarrativeStatus::Accepted,
                    0,
                    10,
                    head_event_seq(&registry, 10),
                    2_000,
                ),
            )
            .expect("genesis");
        assert_eq!(registry.snapshot(), before);
        assert_eq!(registry.event_count(), before.event_count);
        assert_eq!(registry.conflicts().count(), 0);
    }

    #[test]
    fn active_conflict_and_overdue_review_block_new_versions() {
        let mut registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);

        let conflict = registry
            .open_conflict(IdentityConflictOpenRequest {
                value_token: 10,
                kind: IdentityConflictKind::AlternativeInterpretation,
                reason: IdentityReviewReason::CounterEvidence,
                support_refs: vec![701],
                counter_refs: vec![702],
                versions: versions(7),
                at_ns: 2_000,
            })
            .expect("conflict opened");
        let conflict_anchor = head_event_seq(&registry, 10);
        assert_eq!(
            chain
                .append(
                    &registry,
                    narrative_request(
                        IdentityNarrativeStatus::Accepted,
                        0,
                        10,
                        conflict_anchor,
                        2_100
                    )
                )
                .err(),
            Some(IdentityRegistryError::ActiveConflict)
        );

        registry
            .resolve_conflict(IdentityConflictResolveRequest {
                conflict_seq: conflict.seq,
                resolution: IdentityConflictResolution::AcceptNewInterpretation,
                reason: IdentityReviewReason::CounterEvidence,
                support_refs: vec![801],
                counter_refs: Vec::new(),
                versions: versions(7),
                at_ns: 2_200,
            })
            .expect("conflict resolved");
        let resolved_anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(
                    IdentityNarrativeStatus::Accepted,
                    0,
                    10,
                    resolved_anchor,
                    2_300,
                ),
            )
            .expect("narrative after disposition");

        let overdue = narrative_request(
            IdentityNarrativeStatus::Accepted,
            1,
            10,
            resolved_anchor,
            70_000,
        );
        assert_eq!(
            chain.append(&registry, overdue).err(),
            Some(IdentityRegistryError::ReviewDue)
        );
        assert_eq!(anchor, 3);
    }

    #[test]
    fn restore_rebuilds_the_chain_and_rejects_broken_journals() {
        let registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, anchor, 2_000),
            )
            .expect("genesis");
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 1, 10, anchor, 2_100),
            )
            .expect("second");
        let snapshot = chain.snapshot();
        let restored =
            IdentityNarrativeChain::restore(snapshot.versions.clone(), &registry).expect("replay");
        assert_eq!(restored.snapshot(), snapshot);

        let mut gap = snapshot.versions.clone();
        gap[1].seq = 5;
        assert_eq!(
            IdentityNarrativeChain::restore(gap, &registry).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut wrong_parent = snapshot.versions.clone();
        wrong_parent[1].parent_seq = 0;
        assert_eq!(
            IdentityNarrativeChain::restore(wrong_parent, &registry).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut not_a_claim = snapshot.versions.clone();
        not_a_claim[1].value_refs[0].claim_event_seq = 1;
        assert_eq!(
            IdentityNarrativeChain::restore(not_a_claim, &registry).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut unknown_anchor = snapshot.versions.clone();
        unknown_anchor[0].value_refs[0].claim_event_seq = 99;
        assert_eq!(
            IdentityNarrativeChain::restore(unknown_anchor, &registry).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut overflow = snapshot.versions.clone();
        while overflow.len() <= MAX_IDENTITY_NARRATIVE_VERSIONS {
            overflow.push(snapshot.versions[0].clone());
        }
        assert_eq!(
            IdentityNarrativeChain::restore(overflow, &registry).err(),
            Some(IdentityRegistryError::Capacity)
        );
    }

    #[test]
    fn migration_review_forces_recheck_and_records_the_outcome() {
        let mut registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        let anchor = head_event_seq(&registry, 10);
        chain
            .append(
                &registry,
                narrative_request(IdentityNarrativeStatus::Accepted, 0, 10, anchor, 2_000),
            )
            .expect("genesis");

        let mut ledger = IdentityMigrationLedger::new();
        let mut request = review_request(2_500);
        request.rollback_narrative_seq = 1;
        let review = ledger
            .open_review(&mut registry, &chain, request)
            .expect("review opened");
        assert_eq!(review.seq, 1);
        assert_eq!(review.status, MigrationReviewStatus::Pending);
        assert_eq!(review.rollback_narrative_seq, 1);
        assert_eq!(review.opened_at_ns, 2_500);
        assert_eq!(review.resolved_at_ns, 0);
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::RecheckRequired
        );
        let recheck_event_seq = review.affected_refs[0].recheck_event_seq;
        assert_eq!(
            registry
                .event(recheck_event_seq)
                .map(|event| event.event_type),
            Some(IdentityEventType::RecheckRequired)
        );

        let blocked = narrative_request(IdentityNarrativeStatus::Accepted, 1, 10, anchor, 2_600);
        assert_eq!(
            chain.append(&registry, blocked).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        recheck(&mut registry, IdentityValueStatus::StablyClaimed, 2_700);
        let resolved = ledger
            .resolve_review(
                &registry,
                resolve_request(MigrationReviewStatus::Rechecked, 2_800),
            )
            .expect("resolved");
        assert_eq!(resolved.status, MigrationReviewStatus::Rechecked);
        assert_eq!(resolved.resolved_at_ns, 2_800);
        assert_eq!(
            resolved.affected_refs[0].resolved_status,
            IdentityValueStatus::StablyClaimed
        );

        let again = resolve_request(MigrationReviewStatus::Rechecked, 2_900);
        assert_eq!(
            ledger.resolve_review(&registry, again).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
    }

    #[test]
    fn migration_outcome_paths_stay_fail_closed() {
        let chain = IdentityNarrativeChain::new();

        let mut pending_registry = stable_registry(&[10]);
        let mut pending_ledger = IdentityMigrationLedger::new();
        pending_ledger
            .open_review(&mut pending_registry, &chain, review_request(2_500))
            .expect("opened");
        assert_eq!(
            pending_ledger
                .resolve_review(
                    &pending_registry,
                    resolve_request(MigrationReviewStatus::Rechecked, 2_600)
                )
                .err(),
            Some(IdentityRegistryError::MigrationMismatch)
        );
        let failed = pending_ledger
            .resolve_review(
                &pending_registry,
                resolve_request(MigrationReviewStatus::FailedClosed, 2_600),
            )
            .expect("failed closed");
        assert_eq!(failed.status, MigrationReviewStatus::FailedClosed);

        let mut held_registry = stable_registry(&[10]);
        let mut held_ledger = IdentityMigrationLedger::new();
        held_ledger
            .open_review(&mut held_registry, &chain, review_request(2_500))
            .expect("opened");
        recheck(&mut held_registry, IdentityValueStatus::Held, 2_600);
        let held = held_ledger
            .resolve_review(
                &held_registry,
                resolve_request(MigrationReviewStatus::Held, 2_700),
            )
            .expect("held");
        assert_eq!(held.status, MigrationReviewStatus::Held);

        let mut rolled_registry = stable_registry(&[10]);
        let mut rolled_ledger = IdentityMigrationLedger::new();
        rolled_ledger
            .open_review(&mut rolled_registry, &chain, review_request(2_500))
            .expect("opened");
        recheck(&mut rolled_registry, IdentityValueStatus::RolledBack, 2_600);
        let rolled = rolled_ledger
            .resolve_review(
                &rolled_registry,
                resolve_request(MigrationReviewStatus::RolledBack, 2_700),
            )
            .expect("rolled back");
        assert_eq!(rolled.status, MigrationReviewStatus::RolledBack);

        let mut exited_registry = stable_registry(&[10]);
        let mut exited_ledger = IdentityMigrationLedger::new();
        exited_ledger
            .open_review(&mut exited_registry, &chain, review_request(2_500))
            .expect("opened");
        recheck(&mut exited_registry, IdentityValueStatus::Withdrawn, 2_600);
        assert_eq!(
            exited_ledger
                .resolve_review(
                    &exited_registry,
                    resolve_request(MigrationReviewStatus::Rechecked, 2_700)
                )
                .err(),
            Some(IdentityRegistryError::MigrationMismatch)
        );
        let exited = exited_ledger
            .resolve_review(
                &exited_registry,
                resolve_request(MigrationReviewStatus::FailedClosed, 2_700),
            )
            .expect("failed closed after exit");
        assert_eq!(exited.status, MigrationReviewStatus::FailedClosed);
    }

    #[test]
    fn migration_review_rejects_unchanged_versions_and_bad_anchors() {
        let mut registry = stable_registry(&[10]);
        let chain = IdentityNarrativeChain::new();
        let mut ledger = IdentityMigrationLedger::new();

        let mut same = review_request(2_500);
        same.to_versions = versions(7);
        assert_eq!(
            ledger.open_review(&mut registry, &chain, same).err(),
            Some(IdentityRegistryError::MigrationMismatch)
        );

        let mut wrong_reason = review_request(2_500);
        wrong_reason.reason = IdentityReviewReason::NewEvidence;
        assert_eq!(
            ledger
                .open_review(&mut registry, &chain, wrong_reason)
                .err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        let mut unknown_anchor = review_request(2_500);
        unknown_anchor.rollback_narrative_seq = 4;
        assert_eq!(
            ledger
                .open_review(&mut registry, &chain, unknown_anchor)
                .err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut empty = review_request(2_500);
        empty.affected_value_tokens.clear();
        assert_eq!(
            ledger.open_review(&mut registry, &chain, empty).err(),
            Some(IdentityRegistryError::InvalidEntry)
        );

        assert!(ledger.is_empty());
        assert_eq!(
            registry.value(10).expect("value").current_status,
            IdentityValueStatus::StablyClaimed
        );
    }

    #[test]
    fn migration_review_is_atomic_when_one_claim_cannot_recheck() {
        let mut registry = stable_registry(&[10]);
        registry
            .register_value(registration(11, 0))
            .expect("second value registered");
        let before = registry.snapshot();
        let chain = IdentityNarrativeChain::new();
        let mut ledger = IdentityMigrationLedger::new();

        let mut request = review_request(2_500);
        request.affected_value_tokens = vec![10, 11];
        assert_eq!(
            ledger.open_review(&mut registry, &chain, request).err(),
            Some(IdentityRegistryError::InvalidTransition)
        );
        assert_eq!(registry.snapshot(), before);
        assert!(ledger.is_empty());
        assert_eq!(ledger.next_review_seq(), 1);
    }

    #[test]
    fn migration_reviews_are_bounded() {
        let tokens: Vec<u32> = (10..19).collect();
        let mut registry = stable_registry(&tokens);
        let chain = IdentityNarrativeChain::new();
        let mut ledger = IdentityMigrationLedger::new();

        for index in 0..MAX_IDENTITY_MIGRATION_REVIEWS {
            let mut request = review_request(base_time(index as u64) + 500);
            request.affected_value_tokens = vec![tokens[index]];
            ledger
                .open_review(&mut registry, &chain, request)
                .expect("review opened");
        }
        assert_eq!(ledger.len(), MAX_IDENTITY_MIGRATION_REVIEWS);
        assert_eq!(ledger.row_count(), MAX_IDENTITY_MIGRATION_REVIEWS);

        let mut overflow = review_request(base_time(8) + 500);
        overflow.affected_value_tokens = vec![tokens[MAX_IDENTITY_MIGRATION_REVIEWS]];
        assert_eq!(
            ledger.open_review(&mut registry, &chain, overflow).err(),
            Some(IdentityRegistryError::Capacity)
        );
    }

    #[test]
    fn migration_restore_rebuilds_reviews_and_rejects_broken_rows() {
        let mut registry = stable_registry(&[10]);
        let mut chain = IdentityNarrativeChain::new();
        chain
            .append(
                &registry,
                narrative_request(
                    IdentityNarrativeStatus::Accepted,
                    0,
                    10,
                    head_event_seq(&registry, 10),
                    2_000,
                ),
            )
            .expect("genesis");

        let mut ledger = IdentityMigrationLedger::new();
        let mut request = review_request(2_500);
        request.rollback_narrative_seq = 1;
        ledger
            .open_review(&mut registry, &chain, request)
            .expect("opened");
        recheck(&mut registry, IdentityValueStatus::Held, 2_600);
        ledger
            .resolve_review(
                &registry,
                resolve_request(MigrationReviewStatus::Held, 2_700),
            )
            .expect("resolved");

        let snapshot = ledger.snapshot();
        let restored = IdentityMigrationLedger::restore(snapshot.rows.clone(), &registry, &chain)
            .expect("replay");
        assert_eq!(restored.snapshot(), snapshot);
        assert_eq!(
            restored.review(1).map(|review| review.status),
            Some(MigrationReviewStatus::Held)
        );
        assert_eq!(restored.reviews().len(), 1);

        let mut gap = snapshot.rows.clone();
        gap[1].seq = 4;
        assert_eq!(
            IdentityMigrationLedger::restore(gap, &registry, &chain).err(),
            Some(IdentityRegistryError::UnknownSequence)
        );

        let mut wrong_outcome = snapshot.rows.clone();
        wrong_outcome[1].status = MigrationReviewStatus::Rechecked;
        assert_eq!(
            IdentityMigrationLedger::restore(wrong_outcome, &registry, &chain).err(),
            Some(IdentityRegistryError::MigrationMismatch)
        );

        let mut moved_anchor = snapshot.rows.clone();
        moved_anchor[1].affected_refs[0].recheck_event_seq = 1;
        assert_eq!(
            IdentityMigrationLedger::restore(moved_anchor, &registry, &chain).err(),
            Some(IdentityRegistryError::MigrationMismatch)
        );

        let mut not_a_recheck = snapshot.rows.clone();
        not_a_recheck[0].affected_refs[0].recheck_event_seq = 3;
        assert_eq!(
            IdentityMigrationLedger::restore(not_a_recheck, &registry, &chain).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut unknown_narrative = snapshot.rows.clone();
        unknown_narrative[0].rollback_narrative_seq = 9;
        assert_eq!(
            IdentityMigrationLedger::restore(unknown_narrative, &registry, &chain).err(),
            Some(IdentityRegistryError::InvalidNarrativeReference)
        );

        let mut overflow = snapshot.rows.clone();
        while overflow.len() <= MAX_IDENTITY_MIGRATION_ROWS {
            overflow.push(snapshot.rows[0].clone());
        }
        assert_eq!(
            IdentityMigrationLedger::restore(overflow, &registry, &chain).err(),
            Some(IdentityRegistryError::Capacity)
        );
    }

    #[test]
    fn migration_outcome_is_derived_from_the_weakest_claim() {
        fn refs(statuses: &[IdentityValueStatus]) -> Vec<IdentityMigrationValueRef> {
            statuses
                .iter()
                .enumerate()
                .map(|(index, status)| IdentityMigrationValueRef {
                    value_token: 10 + index as u32,
                    recheck_event_seq: 4 + index as u64,
                    resolved_status: *status,
                })
                .collect()
        }

        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::StablyClaimed,
                IdentityValueStatus::StablyClaimed
            ])),
            MigrationReviewStatus::Rechecked
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::StablyClaimed,
                IdentityValueStatus::Held
            ])),
            MigrationReviewStatus::Held
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::Countered,
                IdentityValueStatus::StablyClaimed
            ])),
            MigrationReviewStatus::Held
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::RolledBack,
                IdentityValueStatus::Held
            ])),
            MigrationReviewStatus::RolledBack
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::Withdrawn,
                IdentityValueStatus::RolledBack
            ])),
            MigrationReviewStatus::FailedClosed
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[
                IdentityValueStatus::RecheckRequired,
                IdentityValueStatus::StablyClaimed
            ])),
            MigrationReviewStatus::FailedClosed
        );
        assert_eq!(
            derive_migration_outcome(&refs(&[IdentityValueStatus::Superseded])),
            MigrationReviewStatus::FailedClosed
        );
    }

    #[test]
    fn closed_code_round_trips_cover_narrative_and_migration_enums() {
        for code in 0..IDENTITY_NARRATIVE_STATUS_COUNT as u16 {
            assert_eq!(
                IdentityNarrativeStatus::from_code(code).unwrap().code(),
                code
            );
        }
        assert!(
            IdentityNarrativeStatus::from_code(IDENTITY_NARRATIVE_STATUS_COUNT as u16).is_none()
        );
        for code in 0..IDENTITY_MIGRATION_REVIEW_STATUS_COUNT as u16 {
            assert_eq!(MigrationReviewStatus::from_code(code).unwrap().code(), code);
        }
        assert!(
            MigrationReviewStatus::from_code(IDENTITY_MIGRATION_REVIEW_STATUS_COUNT as u16)
                .is_none()
        );
        for code in 0..IDENTITY_MIGRATION_REVIEW_STEP_COUNT as u16 {
            assert_eq!(MigrationReviewStep::from_code(code).unwrap().code(), code);
        }
        assert!(
            MigrationReviewStep::from_code(IDENTITY_MIGRATION_REVIEW_STEP_COUNT as u16).is_none()
        );
        assert!(IdentityNarrativeStatus::Accepted.is_current());
        assert!(IdentityNarrativeStatus::RolledBack.is_current());
        assert!(!IdentityNarrativeStatus::Candidate.is_current());
        assert!(IdentityNarrativeStatus::RolledBack.carries_content());
        assert!(!IdentityNarrativeStatus::Superseded.carries_content());
        assert!(!MigrationReviewStatus::Pending.is_terminal());
        assert!(MigrationReviewStatus::FailedClosed.is_terminal());
        assert_eq!(
            MAX_IDENTITY_MIGRATION_ROWS,
            2 * MAX_IDENTITY_MIGRATION_REVIEWS
        );
    }
}
