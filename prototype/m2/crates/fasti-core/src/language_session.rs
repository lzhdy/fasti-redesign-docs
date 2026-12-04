//! Volatile, bounded Runtime-side language session state.
//!
//! This coordinator stores raw language bytes only in memory and keeps a
//! separate numeric audit trail. It has no file/journal API, publisher,
//! execution handle, or stable-state writer.

use std::collections::VecDeque;

use crate::language_control::{
    LanguageControlRequest, LanguageRequestReceipt, LanguageRequestStatus, LanguageValidationError,
};

pub const LANGUAGE_SESSION_CAPACITY: usize = 32;
pub const LANGUAGE_AUDIT_CAPACITY: usize = 32;
pub const LANGUAGE_DETAIL_CIRCUIT_OPEN: u16 = 100;
pub const LANGUAGE_DETAIL_SESSION_CAPACITY: u16 = 101;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageSessionDisposition {
    CircuitOpen = 0,
    StateRead = 1,
    ProposalSubmitted = 2,
    ClarificationRequired = 3,
    Abstained = 4,
    Rejected = 5,
    Faulted = 6,
    CapacityRejected = 7,
    ProposalInvalid = 8,
}

impl LanguageSessionDisposition {
    pub const fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageSessionError {
    InvalidRequest(LanguageValidationError),
    DuplicateRequest,
    SessionCapacityRejected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LanguageRuntimeStats {
    pub requests_received: u64,
    pub validation_rejections: u64,
    pub duplicate_rejections: u64,
    pub session_capacity_rejections: u64,
    pub circuit_open_skips: u64,
    pub state_reads: u64,
    pub proposals_submitted: u64,
    pub proposal_capacity_rejections: u64,
    pub proposal_invalid_rejections: u64,
    pub clarifications: u64,
    pub abstentions: u64,
    pub rejections: u64,
    pub faults: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageAuditEntry {
    pub at_ns: u64,
    pub request_id: u32,
    pub correlation_id: u32,
    pub source_code: u16,
    pub domain_code: u16,
    pub text_bytes: usize,
    pub text_fingerprint: u64,
    pub disposition_code: u8,
    pub detail_code: u16,
    pub model_version: u64,
    pub snapshot_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageSessionRecord {
    request: LanguageControlRequest,
    receipt: LanguageRequestReceipt,
    disposition: LanguageSessionDisposition,
    detail_code: u16,
    model_version: u64,
    snapshot_fingerprint: u64,
    envelope_ids: Vec<u64>,
}

impl LanguageSessionRecord {
    pub fn request(&self) -> &LanguageControlRequest {
        &self.request
    }

    pub const fn receipt(&self) -> LanguageRequestReceipt {
        self.receipt
    }

    pub const fn disposition(&self) -> LanguageSessionDisposition {
        self.disposition
    }

    pub const fn detail_code(&self) -> u16 {
        self.detail_code
    }

    pub const fn model_version(&self) -> u64 {
        self.model_version
    }

    pub const fn snapshot_fingerprint(&self) -> u64 {
        self.snapshot_fingerprint
    }

    pub fn envelope_ids(&self) -> &[u64] {
        &self.envelope_ids
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageSubmissionReport {
    pub receipt: LanguageRequestReceipt,
    pub disposition: LanguageSessionDisposition,
    pub detail_code: u16,
    pub model_version: u64,
    pub snapshot_fingerprint: u64,
    pub envelope_ids: Vec<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct LanguageRuntimeSession {
    records: VecDeque<LanguageSessionRecord>,
    audit: VecDeque<LanguageAuditEntry>,
    stats: LanguageRuntimeStats,
}

impl LanguageRuntimeSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn capacity() -> usize {
        LANGUAGE_SESSION_CAPACITY
    }

    pub const fn audit_capacity() -> usize {
        LANGUAGE_AUDIT_CAPACITY
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn audit_len(&self) -> usize {
        self.audit.len()
    }

    pub fn stats(&self) -> LanguageRuntimeStats {
        self.stats
    }

    pub fn records(&self) -> impl Iterator<Item = &LanguageSessionRecord> {
        self.records.iter()
    }

    pub fn audit_entries(&self) -> impl Iterator<Item = &LanguageAuditEntry> {
        self.audit.iter()
    }

    pub fn latest_audit(&self) -> Option<LanguageAuditEntry> {
        self.audit.back().copied()
    }

    pub fn sweep_expired(&mut self, now_ns: u64) -> usize {
        let before = self.records.len();
        self.records
            .retain(|record| record.receipt.expires_at_ns > now_ns);
        before - self.records.len()
    }

    pub fn validate_and_store(
        &mut self,
        now_ns: u64,
        request: &LanguageControlRequest,
    ) -> Result<LanguageRequestReceipt, LanguageSessionError> {
        if let Err(error) = request.validate() {
            self.stats.validation_rejections = self.stats.validation_rejections.saturating_add(1);
            return Err(LanguageSessionError::InvalidRequest(error));
        }

        self.sweep_expired(now_ns);
        if self.records.iter().any(|record| {
            record.receipt.request_id == request.request_id
                && record.receipt.correlation_id == request.correlation_id
        }) {
            self.stats.duplicate_rejections = self.stats.duplicate_rejections.saturating_add(1);
            return Err(LanguageSessionError::DuplicateRequest);
        }
        if self.records.len() >= LANGUAGE_SESSION_CAPACITY {
            self.stats.session_capacity_rejections =
                self.stats.session_capacity_rejections.saturating_add(1);
            self.record_audit(
                now_ns,
                request,
                LanguageSessionDisposition::CapacityRejected,
                LANGUAGE_DETAIL_SESSION_CAPACITY,
                0,
                0,
                Vec::new(),
            );
            return Err(LanguageSessionError::SessionCapacityRejected);
        }

        let receipt = request
            .receipt(now_ns)
            .ok_or(LanguageSessionError::InvalidRequest(
                LanguageValidationError::InvalidTtl,
            ))?;
        self.records.push_back(LanguageSessionRecord {
            request: request.clone(),
            receipt,
            disposition: LanguageSessionDisposition::CircuitOpen,
            detail_code: LANGUAGE_DETAIL_CIRCUIT_OPEN,
            model_version: 0,
            snapshot_fingerprint: 0,
            envelope_ids: Vec::new(),
        });
        self.stats.requests_received = self.stats.requests_received.saturating_add(1);
        Ok(receipt)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        &mut self,
        now_ns: u64,
        receipt: LanguageRequestReceipt,
        disposition: LanguageSessionDisposition,
        detail_code: u16,
        model_version: u64,
        snapshot_fingerprint: u64,
        envelope_ids: Vec<u64>,
    ) -> LanguageSubmissionReport {
        if let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.receipt.request_id == receipt.request_id)
        {
            record.disposition = disposition;
            record.detail_code = detail_code;
            record.model_version = model_version;
            record.snapshot_fingerprint = snapshot_fingerprint;
            record.envelope_ids = envelope_ids.clone();
            record.receipt.status = match disposition {
                LanguageSessionDisposition::ClarificationRequired => {
                    LanguageRequestStatus::ClarificationRequired
                }
                LanguageSessionDisposition::Abstained => LanguageRequestStatus::Abstained,
                LanguageSessionDisposition::Rejected
                | LanguageSessionDisposition::CapacityRejected
                | LanguageSessionDisposition::ProposalInvalid => LanguageRequestStatus::Rejected,
                LanguageSessionDisposition::Faulted | LanguageSessionDisposition::CircuitOpen => {
                    LanguageRequestStatus::Faulted
                }
                LanguageSessionDisposition::StateRead
                | LanguageSessionDisposition::ProposalSubmitted => LanguageRequestStatus::Validated,
            };
        }

        self.count_disposition(disposition);
        let request = self
            .records
            .iter()
            .find(|record| record.receipt.request_id == receipt.request_id)
            .map(|record| record.request.clone());
        if let Some(request) = request {
            self.record_audit(
                now_ns,
                &request,
                disposition,
                detail_code,
                model_version,
                snapshot_fingerprint,
                envelope_ids.clone(),
            );
        }

        LanguageSubmissionReport {
            receipt,
            disposition,
            detail_code,
            model_version,
            snapshot_fingerprint,
            envelope_ids,
        }
    }

    fn count_disposition(&mut self, disposition: LanguageSessionDisposition) {
        let counter = match disposition {
            LanguageSessionDisposition::CircuitOpen => &mut self.stats.circuit_open_skips,
            LanguageSessionDisposition::StateRead => &mut self.stats.state_reads,
            LanguageSessionDisposition::ProposalSubmitted => &mut self.stats.proposals_submitted,
            LanguageSessionDisposition::ClarificationRequired => &mut self.stats.clarifications,
            LanguageSessionDisposition::Abstained => &mut self.stats.abstentions,
            LanguageSessionDisposition::Rejected => &mut self.stats.rejections,
            LanguageSessionDisposition::Faulted => &mut self.stats.faults,
            LanguageSessionDisposition::CapacityRejected => {
                &mut self.stats.proposal_capacity_rejections
            }
            LanguageSessionDisposition::ProposalInvalid => {
                &mut self.stats.proposal_invalid_rejections
            }
        };
        *counter = counter.saturating_add(1);
    }

    #[allow(clippy::too_many_arguments)]
    fn record_audit(
        &mut self,
        now_ns: u64,
        request: &LanguageControlRequest,
        disposition: LanguageSessionDisposition,
        detail_code: u16,
        model_version: u64,
        snapshot_fingerprint: u64,
        envelope_ids: Vec<u64>,
    ) -> LanguageAuditEntry {
        if self.audit.len() >= LANGUAGE_AUDIT_CAPACITY {
            self.audit.pop_front();
        }
        let entry = LanguageAuditEntry {
            at_ns: now_ns,
            request_id: request.request_id,
            correlation_id: request.correlation_id,
            source_code: request.source.code(),
            domain_code: request.domain.code(),
            text_bytes: request.text_len(),
            text_fingerprint: request.text_fingerprint(),
            disposition_code: disposition.code(),
            detail_code,
            model_version,
            snapshot_fingerprint,
        };
        self.audit.push_back(entry);
        let _ = envelope_ids;
        entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language_control::{
        BoundedLanguageText, LanguageAuthorizationScope, LanguageControlDomain,
        LanguagePayloadClass, LanguageSourceDomain,
    };

    fn request(id: u32, ttl_ns: u64) -> LanguageControlRequest {
        LanguageControlRequest::new(
            id,
            id.wrapping_add(100),
            LanguageSourceDomain::ScriptedTest,
            LanguagePayloadClass::ControlExpression,
            LanguageControlDomain::Intent,
            LanguageAuthorizationScope::BoundedCandidate,
            BoundedLanguageText::try_from_str("resource goal").expect("valid text"),
            vec![u64::from(id) + 10],
            0,
            ttl_ns,
        )
        .expect("valid request")
    }

    #[test]
    fn session_is_bounded_and_sweeps_volatile_requests_by_logical_ttl() {
        let mut session = LanguageRuntimeSession::new();
        for id in 1..=LANGUAGE_SESSION_CAPACITY as u32 {
            session
                .validate_and_store(0, &request(id, 100))
                .expect("session capacity");
        }
        assert_eq!(session.len(), LANGUAGE_SESSION_CAPACITY);
        assert_eq!(
            session.validate_and_store(0, &request(99, 100)),
            Err(LanguageSessionError::SessionCapacityRejected)
        );
        assert_eq!(session.audit_len(), 1);

        assert_eq!(session.sweep_expired(100), LANGUAGE_SESSION_CAPACITY);
        assert!(session.is_empty());
        let receipt = session
            .validate_and_store(100, &request(99, 100))
            .expect("space after TTL sweep");
        assert_eq!(receipt.request_id, 99);
    }

    #[test]
    fn finish_records_numeric_audit_and_keeps_raw_text_only_in_session_record() {
        let mut session = LanguageRuntimeSession::new();
        let request = request(7, 100);
        let receipt = session.validate_and_store(0, &request).expect("stored");
        let report = session.finish(
            0,
            receipt,
            LanguageSessionDisposition::ProposalSubmitted,
            0,
            2,
            123_456,
            vec![1],
        );
        assert_eq!(report.envelope_ids, vec![1]);
        assert_eq!(session.stats.proposals_submitted, 1);
        let audit = session.latest_audit().expect("audit entry");
        assert_eq!(audit.text_fingerprint, request.text_fingerprint());
        assert_eq!(audit.text_bytes, request.text_len());
        assert_eq!(session.records().next().unwrap().request().text_len(), 13);
    }

    #[test]
    fn proposal_queue_capacity_is_counted_separately_from_session_capacity() {
        let mut session = LanguageRuntimeSession::new();
        let receipt = session
            .validate_and_store(0, &request(8, 100))
            .expect("stored");
        session.finish(
            0,
            receipt,
            LanguageSessionDisposition::CapacityRejected,
            1,
            2,
            123,
            Vec::new(),
        );
        assert_eq!(session.stats.proposal_capacity_rejections, 1);
        assert_eq!(session.stats.session_capacity_rejections, 0);
    }
}
