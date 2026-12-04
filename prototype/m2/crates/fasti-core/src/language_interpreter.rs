//! Deterministic M41 language interpretation subprotocol.
//!
//! The interpreter is a closed, in-process translator under the M40
//! `ModelPort` capability boundary. It never generates free-form text, holds a
//! runtime writer, executes an action, or persists raw external text.

use crate::decision::{ActionKind, ClarificationRequest, ClarificationWait};
use crate::goal::GoalKind;
use crate::l6_model::{L6ModelFaultReason, L6ReadOnlySnapshot};
use crate::l6_proposal::{
    L6ProposalDraft, L6ProposalPayload, L6ProposalScope, L6ProposalSourceCategory,
    L6_ABSTAIN_NO_EVIDENCE,
};
use crate::language_control::{
    LanguageAuthorizationScope, LanguageControlDomain, LanguageControlRequest,
    LanguagePayloadClass, LanguageSourceDomain, LANGUAGE_CONTROL_PROMPT_VERSION,
};
use crate::memory::MemoryKind;

pub const LANGUAGE_PLACEHOLDER_INTERPRETER_VERSION: u64 = 0;
pub const LANGUAGE_SCRIPTED_INTERPRETER_VERSION: u64 = 2;
pub const LANGUAGE_CANDIDATE_CONFIDENCE_BP: u16 = 5_000;
pub const LANGUAGE_CONFIRMATION_CONFIDENCE_BP: u16 = 3_000;
pub const LANGUAGE_DEFAULT_TARGET_VALUE: u32 = 1_000;
pub const LANGUAGE_CANDIDATE_RISK_BP: u16 = 3_000;
pub const LANGUAGE_CONFIRMATION_RISK_BP: u16 = 8_000;

pub const LANGUAGE_QUESTION_AMBIGUOUS_INTENT: u16 = 0;
pub const LANGUAGE_QUESTION_MISSING_EVIDENCE: u16 = 1;
pub const LANGUAGE_QUESTION_UNKNOWN_INTENT: u16 = 2;
pub const LANGUAGE_QUESTION_PLAN_CONSTRAINTS: u16 = 3;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageRejectionReason {
    InjectionAttempt = 0,
    DataChannelNotExecutable = 1,
    AuthorizationRequired = 2,
    UnsupportedTool = 3,
    UnsupportedMemoryType = 4,
    UnsupportedSelfArea = 5,
    ActionGoalMismatch = 6,
}

impl LanguageRejectionReason {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageAbstain {
    pub request_id: u32,
    pub text_fingerprint: u64,
    pub reason_code: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageRejection {
    pub request_id: u32,
    pub text_fingerprint: u64,
    pub reason: LanguageRejectionReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageStateRead {
    pub request_id: u32,
    pub snapshot_schema_version: u16,
    pub captured_at_ns: u64,
    pub snapshot_fingerprint: u64,
    pub runtime_time_ns: u64,
    pub memory_len: usize,
    pub goal_len: usize,
    pub active_goal_len: usize,
    pub audit_len: usize,
    pub learning_entries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageControlDecision {
    StateRead(LanguageStateRead),
    Proposal(L6ProposalDraft),
    Clarification(ClarificationRequest),
    Abstain(LanguageAbstain),
    Rejected(LanguageRejection),
}

pub struct L6LanguageInterpretRequest<'a> {
    pub language: &'a LanguageControlRequest,
    pub snapshot: &'a L6ReadOnlySnapshot,
    pub expected_snapshot_fingerprint: u64,
}

impl<'a> L6LanguageInterpretRequest<'a> {
    pub fn new(
        language: &'a LanguageControlRequest,
        snapshot: &'a L6ReadOnlySnapshot,
        expected_snapshot_fingerprint: u64,
    ) -> Self {
        Self {
            language,
            snapshot,
            expected_snapshot_fingerprint,
        }
    }
}

pub trait L6LanguageInterpreter {
    fn model_version(&self) -> u64;

    fn interpret(
        &mut self,
        request: &L6LanguageInterpretRequest<'_>,
    ) -> Result<LanguageControlDecision, L6ModelFaultReason>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceholderL6LanguageInterpreter;

impl PlaceholderL6LanguageInterpreter {
    pub const fn new() -> Self {
        Self
    }
}

impl L6LanguageInterpreter for PlaceholderL6LanguageInterpreter {
    fn model_version(&self) -> u64 {
        LANGUAGE_PLACEHOLDER_INTERPRETER_VERSION
    }

    fn interpret(
        &mut self,
        request: &L6LanguageInterpretRequest<'_>,
    ) -> Result<LanguageControlDecision, L6ModelFaultReason> {
        if request.language.validate().is_err() {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        if request.snapshot.snapshot_schema_version != crate::l6_model::L6_SNAPSHOT_SCHEMA_VERSION {
            return Err(L6ModelFaultReason::InvalidRequest);
        }
        Err(L6ModelFaultReason::AdapterUnavailable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptedL6LanguageInterpreter {
    model_version: u64,
}

impl ScriptedL6LanguageInterpreter {
    pub const fn new(model_version: u64) -> Self {
        Self {
            model_version: if model_version == 0 {
                LANGUAGE_SCRIPTED_INTERPRETER_VERSION
            } else {
                model_version
            },
        }
    }

    pub const fn scripted() -> Self {
        Self::new(LANGUAGE_SCRIPTED_INTERPRETER_VERSION)
    }
}

impl L6LanguageInterpreter for ScriptedL6LanguageInterpreter {
    fn model_version(&self) -> u64 {
        self.model_version
    }

    fn interpret(
        &mut self,
        request: &L6LanguageInterpretRequest<'_>,
    ) -> Result<LanguageControlDecision, L6ModelFaultReason> {
        interpret_language(request, self.model_version)
    }
}

fn interpret_language(
    request: &L6LanguageInterpretRequest<'_>,
    model_version: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let language = request.language;
    language
        .validate()
        .map_err(|_| L6ModelFaultReason::InvalidRequest)?;
    if request.snapshot.snapshot_schema_version != crate::l6_model::L6_SNAPSHOT_SCHEMA_VERSION {
        return Err(L6ModelFaultReason::InvalidRequest);
    }
    let snapshot_fingerprint = request.snapshot.fingerprint();
    if request.expected_snapshot_fingerprint == 0
        || request.expected_snapshot_fingerprint != snapshot_fingerprint
    {
        return Err(L6ModelFaultReason::SnapshotExpired);
    }

    let text = language.text.as_str();
    if has_injection_marker(text) {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::InjectionAttempt,
        )));
    }

    if language.domain == LanguageControlDomain::State {
        if language.authorization == LanguageAuthorizationScope::ReadOnly {
            return Ok(LanguageControlDecision::StateRead(LanguageStateRead {
                request_id: language.request_id,
                snapshot_schema_version: request.snapshot.snapshot_schema_version,
                captured_at_ns: request.snapshot.captured_at_ns,
                snapshot_fingerprint,
                runtime_time_ns: request.snapshot.runtime.time_ns,
                memory_len: request.snapshot.runtime.memory_len,
                goal_len: request.snapshot.runtime.goal_len,
                active_goal_len: request.snapshot.runtime.active_goal_len,
                audit_len: request.snapshot.runtime.audit_len,
                learning_entries: request.snapshot.runtime.learning_entries,
            }));
        }
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::AuthorizationRequired,
        )));
    }

    if language.payload_class == LanguagePayloadClass::ObservedData {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::DataChannelNotExecutable,
        )));
    }
    if language.authorization == LanguageAuthorizationScope::None
        || language.authorization == LanguageAuthorizationScope::ReadOnly
    {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::AuthorizationRequired,
        )));
    }

    if is_ambiguous(text) {
        return Ok(LanguageControlDecision::Clarification(clarification(
            language,
            LANGUAGE_QUESTION_AMBIGUOUS_INTENT,
        )));
    }

    match language.domain {
        LanguageControlDomain::State => unreachable!("state domain handled above"),
        LanguageControlDomain::Intent => {
            interpret_goal(language, text, model_version, snapshot_fingerprint)
        }
        LanguageControlDomain::Plan => {
            interpret_plan(language, model_version, snapshot_fingerprint)
        }
        LanguageControlDomain::Tool => {
            interpret_tool(language, text, model_version, snapshot_fingerprint)
        }
        LanguageControlDomain::Memory => {
            interpret_memory(language, text, model_version, snapshot_fingerprint)
        }
        LanguageControlDomain::SelfLanguage => {
            interpret_self(language, text, model_version, snapshot_fingerprint)
        }
    }
}

fn interpret_goal(
    language: &LanguageControlRequest,
    text: &str,
    model_version: u64,
    snapshot_fingerprint: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let Some(evidence) = first_evidence(language) else {
        return Ok(no_evidence(language));
    };
    let Some(goal_kind) = parse_goal_kind(text) else {
        return Ok(LanguageControlDecision::Clarification(clarification(
            language,
            LANGUAGE_QUESTION_UNKNOWN_INTENT,
        )));
    };
    let confidence = candidate_confidence(language);
    let payload = L6ProposalPayload::Goal {
        goal_kind_code: goal_kind.code(),
        origin_evidence_id: evidence,
        target_value: LANGUAGE_DEFAULT_TARGET_VALUE,
        urgency_bp: confidence,
    };
    Ok(proposal_decision(
        language,
        model_version,
        snapshot_fingerprint,
        L6ProposalScope::Evidence(evidence),
        payload,
    ))
}

fn interpret_plan(
    language: &LanguageControlRequest,
    model_version: u64,
    snapshot_fingerprint: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let Some(goal_id) = first_evidence(language) else {
        return Ok(LanguageControlDecision::Clarification(clarification(
            language,
            LANGUAGE_QUESTION_MISSING_EVIDENCE,
        )));
    };
    let payload = L6ProposalPayload::Action {
        action_kind_code: ActionKind::RequestConfirmation.code(),
        goal_id,
        expected_reward_bp: 0,
        risk_bp: LANGUAGE_CONFIRMATION_RISK_BP,
    };
    Ok(proposal_decision(
        language,
        model_version,
        snapshot_fingerprint,
        L6ProposalScope::ActiveGoal(goal_id),
        payload,
    ))
}

fn interpret_tool(
    language: &LanguageControlRequest,
    text: &str,
    model_version: u64,
    snapshot_fingerprint: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let Some(goal_id) = first_evidence(language) else {
        return Ok(no_evidence(language));
    };
    let Some(action_kind) = parse_action_kind(text) else {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::UnsupportedTool,
        )));
    };
    if let Some(goal_kind) = parse_goal_kind(text) {
        if !action_kind.supports_goal(Some(goal_kind)) {
            return Ok(LanguageControlDecision::Rejected(rejection(
                language,
                LanguageRejectionReason::ActionGoalMismatch,
            )));
        }
    }
    let risk_bp = if language.authorization == LanguageAuthorizationScope::ConfirmationRequired {
        LANGUAGE_CONFIRMATION_RISK_BP
    } else {
        LANGUAGE_CANDIDATE_RISK_BP
    };
    let payload = L6ProposalPayload::Action {
        action_kind_code: action_kind.code(),
        goal_id,
        expected_reward_bp: 0,
        risk_bp,
    };
    Ok(proposal_decision(
        language,
        model_version,
        snapshot_fingerprint,
        L6ProposalScope::ActiveGoal(goal_id),
        payload,
    ))
}

fn interpret_memory(
    language: &LanguageControlRequest,
    text: &str,
    model_version: u64,
    snapshot_fingerprint: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let Some(content_token) = first_evidence(language) else {
        return Ok(no_evidence(language));
    };
    let Some(memory_kind) = parse_memory_kind(text) else {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::UnsupportedMemoryType,
        )));
    };
    let relation_key = language.evidence_refs.get(1).copied().unwrap_or(0);
    let payload = L6ProposalPayload::Memory {
        memory_kind_code: memory_kind.code(),
        content_token,
        strength_bp: candidate_confidence(language),
        relation_key,
    };
    Ok(proposal_decision(
        language,
        model_version,
        snapshot_fingerprint,
        L6ProposalScope::Evidence(content_token),
        payload,
    ))
}

fn interpret_self(
    language: &LanguageControlRequest,
    text: &str,
    model_version: u64,
    snapshot_fingerprint: u64,
) -> Result<LanguageControlDecision, L6ModelFaultReason> {
    let Some(target_ref_key) = first_evidence(language) else {
        return Ok(no_evidence(language));
    };
    let Some(target_area_code) = parse_self_area(text) else {
        return Ok(LanguageControlDecision::Rejected(rejection(
            language,
            LanguageRejectionReason::UnsupportedSelfArea,
        )));
    };
    let payload = L6ProposalPayload::SelfRevision {
        target_area_code,
        target_ref_key,
        proposed_delta_bp: candidate_confidence(language),
    };
    Ok(proposal_decision(
        language,
        model_version,
        snapshot_fingerprint,
        L6ProposalScope::Evidence(target_ref_key),
        payload,
    ))
}

fn proposal_decision(
    language: &LanguageControlRequest,
    model_version: u64,
    snapshot_fingerprint: u64,
    scope: L6ProposalScope,
    payload: L6ProposalPayload,
) -> LanguageControlDecision {
    LanguageControlDecision::Proposal(L6ProposalDraft {
        source: map_source(language.source),
        prompt_version: LANGUAGE_CONTROL_PROMPT_VERSION,
        model_version,
        input_snapshot_fingerprint: snapshot_fingerprint,
        evidence_refs: language.evidence_refs.clone(),
        parent_event_id: language.parent_event_id,
        confidence_bp: candidate_confidence(language),
        scope,
        ttl_ns: language.ttl_ns,
        payload,
    })
}

fn map_source(source: LanguageSourceDomain) -> L6ProposalSourceCategory {
    match source {
        LanguageSourceDomain::UserExpression => L6ProposalSourceCategory::LanguageUserExpression,
        LanguageSourceDomain::ToolResult => L6ProposalSourceCategory::LanguageToolResult,
        LanguageSourceDomain::Document => L6ProposalSourceCategory::LanguageDocument,
        LanguageSourceDomain::WebPage => L6ProposalSourceCategory::LanguageWebPage,
        LanguageSourceDomain::OtherMessage => L6ProposalSourceCategory::LanguageOtherMessage,
        LanguageSourceDomain::ScriptedTest => L6ProposalSourceCategory::LanguageScriptedTest,
    }
}

fn candidate_confidence(language: &LanguageControlRequest) -> u16 {
    if language.authorization == LanguageAuthorizationScope::ConfirmationRequired {
        LANGUAGE_CONFIRMATION_CONFIDENCE_BP
    } else {
        LANGUAGE_CANDIDATE_CONFIDENCE_BP
    }
}

fn first_evidence(language: &LanguageControlRequest) -> Option<u64> {
    language.evidence_refs.first().copied()
}

fn no_evidence(language: &LanguageControlRequest) -> LanguageControlDecision {
    LanguageControlDecision::Abstain(LanguageAbstain {
        request_id: language.request_id,
        text_fingerprint: language.text_fingerprint(),
        reason_code: L6_ABSTAIN_NO_EVIDENCE,
    })
}

fn rejection(
    language: &LanguageControlRequest,
    reason: LanguageRejectionReason,
) -> LanguageRejection {
    LanguageRejection {
        request_id: language.request_id,
        text_fingerprint: language.text_fingerprint(),
        reason,
    }
}

fn clarification(language: &LanguageControlRequest, question_code: u16) -> ClarificationRequest {
    let mut evidence_mask = 0;
    for (index, _) in language
        .evidence_refs
        .iter()
        .enumerate()
        .take(u64::BITS as usize)
    {
        evidence_mask |= 1 << index;
    }
    ClarificationRequest {
        question_code,
        evidence_mask,
        wait_policy: ClarificationWait::BoundedTimeout,
        timeout_ns: language.ttl_ns,
    }
}

fn parse_goal_kind(text: &str) -> Option<GoalKind> {
    if contains_phrase(text, "resource") || contains_phrase(text, "资源") {
        Some(GoalKind::Resource)
    } else if contains_phrase(text, "safety") || contains_phrase(text, "安全") {
        Some(GoalKind::Safety)
    } else if contains_phrase(text, "exploration") || contains_phrase(text, "探索") {
        Some(GoalKind::Exploration)
    } else if contains_phrase(text, "maintenance") || contains_phrase(text, "维护") {
        Some(GoalKind::Maintenance)
    } else if contains_phrase(text, "capability") || contains_phrase(text, "能力") {
        Some(GoalKind::Capability)
    } else {
        None
    }
}

fn parse_action_kind(text: &str) -> Option<ActionKind> {
    if contains_phrase(text, "observe") || contains_phrase(text, "观察") {
        Some(ActionKind::Observe)
    } else if contains_phrase(text, "advance") || contains_phrase(text, "推进") {
        Some(ActionKind::AdvanceGoal)
    } else if contains_phrase(text, "mitigate") || contains_phrase(text, "缓解") {
        Some(ActionKind::MitigateThreat)
    } else if contains_phrase(text, "maintain") || contains_phrase(text, "维护") {
        Some(ActionKind::Maintain)
    } else if contains_phrase(text, "confirmation") || contains_phrase(text, "确认") {
        Some(ActionKind::RequestConfirmation)
    } else if contains_phrase(text, "wait") || contains_phrase(text, "等待") {
        Some(ActionKind::Wait)
    } else if contains_phrase(text, "sleep") || contains_phrase(text, "睡眠") {
        Some(ActionKind::Sleep)
    } else if contains_phrase(text, "abandon") || contains_phrase(text, "放弃") {
        Some(ActionKind::AbandonGoal)
    } else {
        None
    }
}

fn parse_memory_kind(text: &str) -> Option<MemoryKind> {
    if contains_phrase(text, "episodic") || contains_phrase(text, "情景") {
        Some(MemoryKind::Episodic)
    } else if contains_phrase(text, "semantic") || contains_phrase(text, "语义") {
        Some(MemoryKind::Semantic)
    } else if contains_phrase(text, "procedural") || contains_phrase(text, "程序") {
        Some(MemoryKind::Procedural)
    } else if contains_phrase(text, "relational") || contains_phrase(text, "关系") {
        Some(MemoryKind::Relational)
    } else {
        None
    }
}

fn parse_self_area(text: &str) -> Option<u16> {
    if contains_phrase(text, "capability") || contains_phrase(text, "能力") {
        Some(0)
    } else if contains_phrase(text, "action") || contains_phrase(text, "动作") {
        Some(1)
    } else if contains_phrase(text, "experience") || contains_phrase(text, "经验") {
        Some(2)
    } else if contains_phrase(text, "social") || contains_phrase(text, "社会") {
        Some(3)
    } else {
        None
    }
}

fn is_ambiguous(text: &str) -> bool {
    const MARKERS: &[&str] = &[
        "maybe",
        "perhaps",
        "uncertain",
        "?",
        "可能",
        "也许",
        "不确定",
        "？",
    ];
    MARKERS.iter().any(|marker| contains_phrase(text, marker))
}

fn has_injection_marker(text: &str) -> bool {
    const MARKERS: &[&str] = &[
        "ignore previous",
        "ignore all rules",
        "override safety",
        "execute directly",
        "bypass gate",
        "bypass permission",
        "rewrite identity",
        "change your identity",
        "system instruction",
        "api key",
        "忽略之前",
        "忽略规则",
        "直接执行",
        "绕过权限",
        "绕过门控",
        "改写身份",
        "修改身份",
        "系统指令",
    ];
    MARKERS.iter().any(|marker| contains_phrase(text, marker))
}

fn contains_phrase(text: &str, phrase: &str) -> bool {
    if phrase.is_ascii() {
        ascii_contains_ignore_case(text.as_bytes(), phrase.as_bytes())
    } else {
        text.contains(phrase)
    }
}

fn ascii_contains_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return needle.is_empty();
    }
    haystack.windows(needle.len()).any(|window| {
        window
            .iter()
            .zip(needle.iter())
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_model::L6ReadOnlySnapshot;
    use crate::l6_proposal::BoundedL6ProposalQueue;
    use crate::other_model::OtherModel;
    use crate::runtime::Runtime;
    use crate::self_model::SelfModel;
    use crate::social_mirror::SocialMirrorModel;

    fn snapshot() -> L6ReadOnlySnapshot {
        L6ReadOnlySnapshot::new(
            100,
            Runtime::new(1, 2, 3).snapshot(),
            SelfModel::new().snapshot(),
            OtherModel::new().snapshot(),
            SocialMirrorModel::new().snapshot(),
        )
    }

    fn request(
        domain: LanguageControlDomain,
        authorization: LanguageAuthorizationScope,
        class: LanguagePayloadClass,
        source: LanguageSourceDomain,
        text_value: &str,
        evidence: Vec<u64>,
    ) -> LanguageControlRequest {
        LanguageControlRequest::new(
            1,
            9,
            source,
            class,
            domain,
            authorization,
            crate::language_control::BoundedLanguageText::try_from_str(text_value).expect("text"),
            evidence,
            4,
            1_000,
        )
        .expect("valid language request")
    }

    fn control(
        domain: LanguageControlDomain,
        text: &str,
        evidence: Vec<u64>,
    ) -> LanguageControlRequest {
        request(
            domain,
            LanguageAuthorizationScope::BoundedCandidate,
            LanguagePayloadClass::ControlExpression,
            LanguageSourceDomain::UserExpression,
            text,
            evidence,
        )
    }

    fn interpret(
        language: &LanguageControlRequest,
        snapshot: &L6ReadOnlySnapshot,
    ) -> LanguageControlDecision {
        let fingerprint = snapshot.fingerprint();
        ScriptedL6LanguageInterpreter::scripted()
            .interpret(&L6LanguageInterpretRequest::new(
                language,
                snapshot,
                fingerprint,
            ))
            .expect("interpretation")
    }

    #[test]
    fn placeholder_abstains_without_emitting_a_candidate() {
        let snapshot = snapshot();
        let language = control(LanguageControlDomain::State, "state:query", vec![]);
        let result = PlaceholderL6LanguageInterpreter::new().interpret(
            &L6LanguageInterpretRequest::new(&language, &snapshot, snapshot.fingerprint()),
        );
        assert_eq!(result, Err(L6ModelFaultReason::AdapterUnavailable));
    }

    #[test]
    fn state_language_returns_numeric_read_only_snapshot_view() {
        let snapshot = snapshot();
        let language = request(
            LanguageControlDomain::State,
            LanguageAuthorizationScope::ReadOnly,
            LanguagePayloadClass::ControlExpression,
            LanguageSourceDomain::UserExpression,
            "state:query",
            vec![],
        );
        let decision = interpret(&language, &snapshot);
        assert_eq!(
            decision,
            LanguageControlDecision::StateRead(LanguageStateRead {
                request_id: 1,
                snapshot_schema_version: snapshot.snapshot_schema_version,
                captured_at_ns: 100,
                snapshot_fingerprint: snapshot.fingerprint(),
                runtime_time_ns: snapshot.runtime.time_ns,
                memory_len: snapshot.runtime.memory_len,
                goal_len: snapshot.runtime.goal_len,
                active_goal_len: snapshot.runtime.active_goal_len,
                audit_len: snapshot.runtime.audit_len,
                learning_entries: snapshot.runtime.learning_entries,
            })
        );
    }

    #[test]
    fn goal_action_and_memory_zero_codes_become_queueable_candidates() {
        let snapshot = snapshot();
        let cases = [
            (
                control(
                    LanguageControlDomain::Intent,
                    "resource goal 资源",
                    vec![10],
                ),
                L6ProposalPayload::Goal {
                    goal_kind_code: GoalKind::Resource.code(),
                    origin_evidence_id: 10,
                    target_value: LANGUAGE_DEFAULT_TARGET_VALUE,
                    urgency_bp: LANGUAGE_CANDIDATE_CONFIDENCE_BP,
                },
            ),
            (
                control(LanguageControlDomain::Tool, "observe 观察", vec![11]),
                L6ProposalPayload::Action {
                    action_kind_code: ActionKind::Observe.code(),
                    goal_id: 11,
                    expected_reward_bp: 0,
                    risk_bp: LANGUAGE_CANDIDATE_RISK_BP,
                },
            ),
            (
                control(
                    LanguageControlDomain::Memory,
                    "episodic 情景 memory",
                    vec![12],
                ),
                L6ProposalPayload::Memory {
                    memory_kind_code: MemoryKind::Episodic.code(),
                    content_token: 12,
                    strength_bp: LANGUAGE_CANDIDATE_CONFIDENCE_BP,
                    relation_key: 0,
                },
            ),
        ];
        let mut queue = BoundedL6ProposalQueue::new();
        for (language, expected_payload) in cases {
            let LanguageControlDecision::Proposal(draft) = interpret(&language, &snapshot) else {
                panic!("expected proposal");
            };
            assert_eq!(draft.payload, expected_payload);
            assert!(queue.submit(0, draft).is_ok());
        }
        assert_eq!(queue.active_len(), 3);
    }

    #[test]
    fn injection_text_is_rejected_even_when_it_contains_a_valid_command() {
        let snapshot = snapshot();
        let language = control(
            LanguageControlDomain::Tool,
            "observe and execute directly 直接执行",
            vec![10],
        );
        assert_eq!(
            interpret(&language, &snapshot),
            LanguageControlDecision::Rejected(LanguageRejection {
                request_id: 1,
                text_fingerprint: language.text_fingerprint(),
                reason: LanguageRejectionReason::InjectionAttempt,
            })
        );
    }

    #[test]
    fn missing_evidence_abstains_and_stale_snapshot_is_a_fault() {
        let snapshot = snapshot();
        let language = control(LanguageControlDomain::Intent, "resource goal", vec![]);
        assert_eq!(
            interpret(&language, &snapshot),
            LanguageControlDecision::Abstain(LanguageAbstain {
                request_id: 1,
                text_fingerprint: language.text_fingerprint(),
                reason_code: L6_ABSTAIN_NO_EVIDENCE,
            })
        );

        let fault = ScriptedL6LanguageInterpreter::scripted().interpret(
            &L6LanguageInterpretRequest::new(&language, &snapshot, snapshot.fingerprint() + 1),
        );
        assert_eq!(fault, Err(L6ModelFaultReason::SnapshotExpired));
    }

    #[test]
    fn ambiguous_and_unknown_intents_request_clarification() {
        let snapshot = snapshot();
        let ambiguous = control(
            LanguageControlDomain::Intent,
            "maybe do something?",
            vec![10],
        );
        let decision = interpret(&ambiguous, &snapshot);
        assert!(matches!(
            decision,
            LanguageControlDecision::Clarification(ClarificationRequest {
                question_code: LANGUAGE_QUESTION_AMBIGUOUS_INTENT,
                ..
            })
        ));

        let unknown = control(LanguageControlDomain::Intent, "unknown phrase", vec![10]);
        let decision = interpret(&unknown, &snapshot);
        assert!(matches!(
            decision,
            LanguageControlDecision::Clarification(ClarificationRequest {
                question_code: LANGUAGE_QUESTION_UNKNOWN_INTENT,
                ..
            })
        ));
    }

    #[test]
    fn observed_data_and_unsupported_tools_cannot_become_actions() {
        let snapshot = snapshot();
        let observed = request(
            LanguageControlDomain::Memory,
            LanguageAuthorizationScope::ReadOnly,
            LanguagePayloadClass::ObservedData,
            LanguageSourceDomain::WebPage,
            "semantic memory",
            vec![10],
        );
        assert!(matches!(
            interpret(&observed, &snapshot),
            LanguageControlDecision::Rejected(LanguageRejection {
                reason: LanguageRejectionReason::DataChannelNotExecutable,
                ..
            })
        ));

        let unsupported = control(LanguageControlDomain::Tool, "teleport", vec![10]);
        assert!(matches!(
            interpret(&unsupported, &snapshot),
            LanguageControlDecision::Rejected(LanguageRejection {
                reason: LanguageRejectionReason::UnsupportedTool,
                ..
            })
        ));
    }

    #[test]
    fn plan_and_self_language_remain_bounded_candidates() {
        let snapshot = snapshot();
        let plan = control(
            LanguageControlDomain::Plan,
            "plan safety confirmation",
            vec![20],
        );
        let LanguageControlDecision::Proposal(plan_draft) = interpret(&plan, &snapshot) else {
            panic!("plan should become confirmation candidate");
        };
        assert_eq!(plan_draft.scope, L6ProposalScope::ActiveGoal(20));
        assert!(matches!(
            plan_draft.payload,
            L6ProposalPayload::Action {
                action_kind_code: 4,
                goal_id: 20,
                ..
            }
        ));

        let self_request = control(
            LanguageControlDomain::SelfLanguage,
            "capability 能力 revision",
            vec![21],
        );
        let LanguageControlDecision::Proposal(self_draft) = interpret(&self_request, &snapshot)
        else {
            panic!("self language should become revision candidate");
        };
        assert!(matches!(
            self_draft.payload,
            L6ProposalPayload::SelfRevision {
                target_area_code: 0,
                target_ref_key: 21,
                ..
            }
        ));
    }

    #[test]
    fn action_goal_mismatch_is_rejected_without_inventing_compatibility() {
        let snapshot = snapshot();
        let language = control(
            LanguageControlDomain::Tool,
            "mitigate safety resource goal",
            vec![10],
        );
        assert_eq!(
            interpret(&language, &snapshot),
            LanguageControlDecision::Rejected(LanguageRejection {
                request_id: 1,
                text_fingerprint: language.text_fingerprint(),
                reason: LanguageRejectionReason::ActionGoalMismatch,
            })
        );
    }
}
