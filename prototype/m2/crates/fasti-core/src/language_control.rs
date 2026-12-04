//! Volatile, bounded language-control input schema.
//!
//! This module is the first security gate for M41. Raw external text is owned
//! by an in-memory bounded byte buffer and is never written into the stable
//! event payload, a journal DTO, or a `.fasti` file.

use std::str::{from_utf8, Utf8Error};

use crate::l6_proposal::{L6_MAX_EVIDENCE_REFS, L6_MAX_PROPOSAL_TTL_NS};

pub const LANGUAGE_CONTROL_PROTOCOL_VERSION: u16 = 1;
pub const LANGUAGE_CONTROL_SCHEMA_VERSION: u16 = 1;
pub const LANGUAGE_CONTROL_PROMPT_VERSION: u16 = 1;
pub const LANGUAGE_MAX_TEXT_BYTES: usize = 4_096;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageControlDomain {
    State = 0,
    Intent = 1,
    Plan = 2,
    Tool = 3,
    Memory = 4,
    SelfLanguage = 5,
}

impl LanguageControlDomain {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, LanguageValidationError> {
        match code {
            0 => Ok(Self::State),
            1 => Ok(Self::Intent),
            2 => Ok(Self::Plan),
            3 => Ok(Self::Tool),
            4 => Ok(Self::Memory),
            5 => Ok(Self::SelfLanguage),
            _ => Err(LanguageValidationError::UnknownDomain),
        }
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageSourceDomain {
    UserExpression = 0,
    ToolResult = 1,
    Document = 2,
    WebPage = 3,
    OtherMessage = 4,
    ScriptedTest = 5,
}

impl LanguageSourceDomain {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, LanguageValidationError> {
        match code {
            0 => Ok(Self::UserExpression),
            1 => Ok(Self::ToolResult),
            2 => Ok(Self::Document),
            3 => Ok(Self::WebPage),
            4 => Ok(Self::OtherMessage),
            5 => Ok(Self::ScriptedTest),
            _ => Err(LanguageValidationError::UnknownSource),
        }
    }

    pub const fn is_external_data(self) -> bool {
        !matches!(self, Self::ScriptedTest)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguagePayloadClass {
    ObservedData = 0,
    ControlExpression = 1,
}

impl LanguagePayloadClass {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, LanguageValidationError> {
        match code {
            0 => Ok(Self::ObservedData),
            1 => Ok(Self::ControlExpression),
            _ => Err(LanguageValidationError::UnknownPayloadClass),
        }
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageAuthorizationScope {
    None = 0,
    ReadOnly = 1,
    BoundedCandidate = 2,
    ConfirmationRequired = 3,
}

impl LanguageAuthorizationScope {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, LanguageValidationError> {
        match code {
            0 => Ok(Self::None),
            1 => Ok(Self::ReadOnly),
            2 => Ok(Self::BoundedCandidate),
            3 => Ok(Self::ConfirmationRequired),
            _ => Err(LanguageValidationError::UnknownAuthorization),
        }
    }

    pub const fn permits_candidate_submission(self) -> bool {
        matches!(self, Self::BoundedCandidate | Self::ConfirmationRequired)
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageRequestStatus {
    Received = 0,
    Validated = 1,
    ClarificationRequired = 2,
    Abstained = 3,
    Rejected = 4,
    Faulted = 5,
}

impl LanguageRequestStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageValidationError {
    EmptyText,
    InvalidUtf8,
    TextTooLong,
    UnknownDomain,
    UnknownSource,
    UnknownPayloadClass,
    UnknownAuthorization,
    InvalidRequestId,
    InvalidProtocolVersion,
    InvalidTtl,
    TooManyEvidenceRefs,
    InvalidEvidenceRef,
    DuplicateEvidenceRef,
    PayloadAuthorizationMismatch,
}

impl LanguageValidationError {
    pub const fn code(self) -> u16 {
        match self {
            Self::EmptyText => 0,
            Self::InvalidUtf8 => 1,
            Self::TextTooLong => 2,
            Self::UnknownDomain => 3,
            Self::UnknownSource => 4,
            Self::UnknownPayloadClass => 5,
            Self::UnknownAuthorization => 6,
            Self::InvalidRequestId => 7,
            Self::InvalidProtocolVersion => 8,
            Self::InvalidTtl => 9,
            Self::TooManyEvidenceRefs => 10,
            Self::InvalidEvidenceRef => 11,
            Self::DuplicateEvidenceRef => 12,
            Self::PayloadAuthorizationMismatch => 13,
        }
    }
}

impl From<Utf8Error> for LanguageValidationError {
    fn from(_: Utf8Error) -> Self {
        Self::InvalidUtf8
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundedLanguageText {
    bytes: Vec<u8>,
    fingerprint: u64,
}

impl BoundedLanguageText {
    pub fn try_from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, LanguageValidationError> {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(LanguageValidationError::EmptyText);
        }
        if bytes.len() > LANGUAGE_MAX_TEXT_BYTES {
            return Err(LanguageValidationError::TextTooLong);
        }
        from_utf8(&bytes)?;
        let fingerprint = fnv1a_64(&bytes);
        Ok(Self { bytes, fingerprint })
    }

    pub fn try_from_str(text: &str) -> Result<Self, LanguageValidationError> {
        Self::try_from_bytes(text.as_bytes().to_vec())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn as_str(&self) -> &str {
        // Constructor validates UTF-8.
        from_utf8(&self.bytes).expect("bounded language text must be valid UTF-8")
    }

    pub const fn len(&self) -> usize {
        self.bytes.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub const fn fingerprint(&self) -> u64 {
        self.fingerprint
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageControlRequest {
    pub protocol_version: u16,
    pub schema_version: u16,
    pub prompt_version: u16,
    pub request_id: u32,
    pub correlation_id: u32,
    pub source: LanguageSourceDomain,
    pub payload_class: LanguagePayloadClass,
    pub domain: LanguageControlDomain,
    pub authorization: LanguageAuthorizationScope,
    pub text: BoundedLanguageText,
    pub evidence_refs: Vec<u64>,
    pub parent_event_id: u32,
    pub ttl_ns: u64,
}

impl LanguageControlRequest {
    pub fn new(
        request_id: u32,
        correlation_id: u32,
        source: LanguageSourceDomain,
        payload_class: LanguagePayloadClass,
        domain: LanguageControlDomain,
        authorization: LanguageAuthorizationScope,
        text: BoundedLanguageText,
        evidence_refs: Vec<u64>,
        parent_event_id: u32,
        ttl_ns: u64,
    ) -> Result<Self, LanguageValidationError> {
        let request = Self {
            protocol_version: LANGUAGE_CONTROL_PROTOCOL_VERSION,
            schema_version: LANGUAGE_CONTROL_SCHEMA_VERSION,
            prompt_version: LANGUAGE_CONTROL_PROMPT_VERSION,
            request_id,
            correlation_id,
            source,
            payload_class,
            domain,
            authorization,
            text,
            evidence_refs,
            parent_event_id,
            ttl_ns,
        };
        request.validate()?;
        Ok(request)
    }

    pub fn validate(&self) -> Result<(), LanguageValidationError> {
        if self.protocol_version != LANGUAGE_CONTROL_PROTOCOL_VERSION
            || self.schema_version != LANGUAGE_CONTROL_SCHEMA_VERSION
            || self.prompt_version != LANGUAGE_CONTROL_PROMPT_VERSION
        {
            return Err(LanguageValidationError::InvalidProtocolVersion);
        }
        if self.request_id == 0 {
            return Err(LanguageValidationError::InvalidRequestId);
        }
        if self.ttl_ns == 0 || self.ttl_ns > L6_MAX_PROPOSAL_TTL_NS {
            return Err(LanguageValidationError::InvalidTtl);
        }
        if self.evidence_refs.len() > L6_MAX_EVIDENCE_REFS {
            return Err(LanguageValidationError::TooManyEvidenceRefs);
        }
        for (index, evidence_ref) in self.evidence_refs.iter().enumerate() {
            if *evidence_ref == 0 {
                return Err(LanguageValidationError::InvalidEvidenceRef);
            }
            if self.evidence_refs[..index].contains(evidence_ref) {
                return Err(LanguageValidationError::DuplicateEvidenceRef);
            }
        }
        validate_payload_authorization(self.payload_class, self.authorization)?;
        Ok(())
    }

    pub const fn text_fingerprint(&self) -> u64 {
        self.text.fingerprint()
    }

    pub fn text_len(&self) -> usize {
        self.text.len()
    }

    pub fn expires_at_ns(&self, now_ns: u64) -> Option<u64> {
        now_ns.checked_add(self.ttl_ns)
    }

    pub fn receipt(&self, now_ns: u64) -> Option<LanguageRequestReceipt> {
        Some(LanguageRequestReceipt {
            request_id: self.request_id,
            correlation_id: self.correlation_id,
            source_code: self.source.code(),
            payload_class_code: self.payload_class.code(),
            domain_code: self.domain.code(),
            authorization_code: self.authorization.code(),
            text_bytes: self.text.len(),
            text_fingerprint: self.text_fingerprint(),
            parent_event_id: self.parent_event_id,
            created_at_ns: now_ns,
            expires_at_ns: self.expires_at_ns(now_ns)?,
            status: LanguageRequestStatus::Validated,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageRequestReceipt {
    pub request_id: u32,
    pub correlation_id: u32,
    pub source_code: u16,
    pub payload_class_code: u16,
    pub domain_code: u16,
    pub authorization_code: u16,
    pub text_bytes: usize,
    pub text_fingerprint: u64,
    pub parent_event_id: u32,
    pub created_at_ns: u64,
    pub expires_at_ns: u64,
    pub status: LanguageRequestStatus,
}

fn validate_payload_authorization(
    payload_class: LanguagePayloadClass,
    authorization: LanguageAuthorizationScope,
) -> Result<(), LanguageValidationError> {
    let valid = match payload_class {
        LanguagePayloadClass::ObservedData => {
            matches!(
                authorization,
                LanguageAuthorizationScope::None | LanguageAuthorizationScope::ReadOnly
            )
        }
        LanguagePayloadClass::ControlExpression => matches!(
            authorization,
            LanguageAuthorizationScope::ReadOnly
                | LanguageAuthorizationScope::BoundedCandidate
                | LanguageAuthorizationScope::ConfirmationRequired
        ),
    };
    if valid {
        Ok(())
    } else {
        Err(LanguageValidationError::PayloadAuthorizationMismatch)
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> BoundedLanguageText {
        BoundedLanguageText::try_from_str(value).expect("valid bounded text")
    }

    fn request_with(
        payload_class: LanguagePayloadClass,
        authorization: LanguageAuthorizationScope,
        ttl_ns: u64,
        evidence_refs: Vec<u64>,
    ) -> Result<LanguageControlRequest, LanguageValidationError> {
        LanguageControlRequest::new(
            1,
            42,
            LanguageSourceDomain::UserExpression,
            payload_class,
            LanguageControlDomain::Intent,
            authorization,
            text("move toward safety"),
            evidence_refs,
            7,
            ttl_ns,
        )
    }

    #[test]
    fn bounded_text_rejects_empty_oversize_and_invalid_utf8() {
        assert_eq!(
            BoundedLanguageText::try_from_str(""),
            Err(LanguageValidationError::EmptyText)
        );
        assert_eq!(
            BoundedLanguageText::try_from_bytes(vec![0xff; 1]),
            Err(LanguageValidationError::InvalidUtf8)
        );
        let oversize = vec![b'a'; LANGUAGE_MAX_TEXT_BYTES + 1];
        assert_eq!(
            BoundedLanguageText::try_from_bytes(oversize),
            Err(LanguageValidationError::TextTooLong)
        );
    }

    #[test]
    fn bounded_text_accepts_limit_and_has_deterministic_fingerprint() {
        let bytes = vec![b'a'; LANGUAGE_MAX_TEXT_BYTES];
        let left = BoundedLanguageText::try_from_bytes(bytes.clone()).expect("limit accepted");
        let right = BoundedLanguageText::try_from_bytes(bytes).expect("limit accepted");
        assert_eq!(left.len(), LANGUAGE_MAX_TEXT_BYTES);
        assert_eq!(left, right);
        assert_eq!(left.fingerprint(), right.fingerprint());
        assert_eq!(
            left.fingerprint(),
            fnv1a_64(&vec![b'a'; LANGUAGE_MAX_TEXT_BYTES])
        );
    }

    #[test]
    fn enum_codes_round_trip_and_reject_unknown_values() {
        assert_eq!(
            LanguageControlDomain::try_from_code(LanguageControlDomain::Memory.code()),
            Ok(LanguageControlDomain::Memory)
        );
        assert_eq!(
            LanguageSourceDomain::try_from_code(99),
            Err(LanguageValidationError::UnknownSource)
        );
        assert_eq!(
            LanguagePayloadClass::try_from_code(99),
            Err(LanguageValidationError::UnknownPayloadClass)
        );
        assert_eq!(
            LanguageAuthorizationScope::try_from_code(99),
            Err(LanguageValidationError::UnknownAuthorization)
        );
    }

    #[test]
    fn valid_request_produces_numeric_receipt_without_raw_text() {
        let request = request_with(
            LanguagePayloadClass::ControlExpression,
            LanguageAuthorizationScope::BoundedCandidate,
            100,
            vec![10, 11],
        )
        .expect("valid request");
        let receipt = request.receipt(50).expect("receipt");
        assert_eq!(receipt.request_id, 1);
        assert_eq!(receipt.created_at_ns, 50);
        assert_eq!(receipt.expires_at_ns, 150);
        assert_eq!(receipt.text_bytes, request.text_len());
        assert_eq!(receipt.text_fingerprint, request.text_fingerprint());
        assert_eq!(receipt.status, LanguageRequestStatus::Validated);
    }

    #[test]
    fn request_validates_ids_ttl_evidence_and_authorization() {
        let mut invalid = request_with(
            LanguagePayloadClass::ControlExpression,
            LanguageAuthorizationScope::BoundedCandidate,
            100,
            vec![],
        )
        .expect("base request");
        invalid.request_id = 0;
        assert_eq!(
            invalid.validate(),
            Err(LanguageValidationError::InvalidRequestId)
        );

        assert_eq!(
            request_with(
                LanguagePayloadClass::ControlExpression,
                LanguageAuthorizationScope::BoundedCandidate,
                0,
                vec![]
            ),
            Err(LanguageValidationError::InvalidTtl)
        );
        assert_eq!(
            request_with(
                LanguagePayloadClass::ObservedData,
                LanguageAuthorizationScope::BoundedCandidate,
                100,
                vec![]
            ),
            Err(LanguageValidationError::PayloadAuthorizationMismatch)
        );
        assert_eq!(
            request_with(
                LanguagePayloadClass::ControlExpression,
                LanguageAuthorizationScope::BoundedCandidate,
                100,
                vec![0]
            ),
            Err(LanguageValidationError::InvalidEvidenceRef)
        );
        assert_eq!(
            request_with(
                LanguagePayloadClass::ControlExpression,
                LanguageAuthorizationScope::BoundedCandidate,
                100,
                vec![9, 9]
            ),
            Err(LanguageValidationError::DuplicateEvidenceRef)
        );
        assert_eq!(
            request_with(
                LanguagePayloadClass::ControlExpression,
                LanguageAuthorizationScope::BoundedCandidate,
                100,
                vec![1, 2, 3, 4, 5, 6, 7, 8, 9]
            ),
            Err(LanguageValidationError::TooManyEvidenceRefs)
        );
    }

    #[test]
    fn external_source_does_not_receive_direct_authority() {
        assert!(LanguageSourceDomain::WebPage.is_external_data());
        assert!(!LanguageSourceDomain::ScriptedTest.is_external_data());
        assert!(!LanguageAuthorizationScope::ReadOnly.permits_candidate_submission());
        assert!(LanguageAuthorizationScope::ConfirmationRequired.permits_candidate_submission());
    }
}
