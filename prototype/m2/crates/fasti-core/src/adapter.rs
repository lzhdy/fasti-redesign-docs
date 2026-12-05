//! M46 外部感知/行动适配器接入契约。
//!
//! 适配器是 `WorldPort` 的**外部实现方**（真实硬件、外部驱动或第三方运行时的落点）。
//! 核心只认 [`WorldAdapter`] trait，并保证两条纪律：
//!
//! 1. **失败不污染内部状态**：感知侧校验失败或适配器报错时不入内部队列、不消耗事件 ID；
//!    行动侧外部闸门失败时不执行沙箱、不写学习样本、不推进目标。
//! 2. **外部时间戳只进审计**：[`AdapterPercept::observed_ns`] 只写入审计事件 payload，
//!    不进状态文件、不参与内部水位；内部事件仍用逻辑时钟。
//!
//! 本模块不持有任何写文件句柄、不命名状态文件、不实现存储端口——由
//! `m39_boundary_tests` 的静态扫描持续守卫。适配器输出里没有生理字段：
//! 无真实传感器来源时不得虚构体温、心跳、呼吸。

use crate::action::{
    decode_action_permission, decode_candidate_id, ActionCandidate, ActionGate, ActionGrant,
    ActionPermission, AuthorizationDenial,
};
use crate::decision::ActionKind;
use crate::event::Event;
use crate::world_boundary::{WorldInputRequest, WorldObserverRole};

/// 适配器协议版本。感知帧必须携带并与本值一致。
pub const ADAPTER_PROTOCOL_VERSION: u16 = 1;

/// 适配器侧失败原因（封闭枚举，码值稳定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum AdapterError {
    /// 适配器超时未响应。
    Timeout = 1,
    /// 适配器不可用（未接好、被占用、无真实来源）。
    Unavailable = 2,
    /// 协议版本或帧格式不符。
    ProtocolMismatch = 3,
    /// 读数越出约定范围。
    OutOfRange = 4,
    /// 脏数据（校验和失败、解析残缺）。
    DirtyData = 5,
    /// 适配器明确拒绝执行该动作。
    Refused = 6,
}

impl AdapterError {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn try_from_code(code: u16) -> Option<Self> {
        match code {
            1 => Some(Self::Timeout),
            2 => Some(Self::Unavailable),
            3 => Some(Self::ProtocolMismatch),
            4 => Some(Self::OutOfRange),
            5 => Some(Self::DirtyData),
            6 => Some(Self::Refused),
            _ => None,
        }
    }
}

/// 外部感知原始帧（未校验）。
///
/// 刻意**不提供任何生理字段**：体温、心跳、呼吸只能来自真实传感器，
/// 无来源时一律保持 `Unavailable`，不得由适配器或占位实现虚构。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdapterPercept {
    pub protocol_version: u16,
    pub observer_id: u16,
    /// `WorldObserverRole` 的码值。
    pub observer_role: u16,
    pub threat: f64,
    pub content: u64,
    pub correlation_id: u32,
    /// 外部观测时间戳：只进审计，不进状态文件、不参与内部水位。
    pub observed_ns: u64,
}

impl AdapterPercept {
    pub const fn environment(threat: f64, content: u64, observed_ns: u64) -> Self {
        Self {
            protocol_version: ADAPTER_PROTOCOL_VERSION,
            observer_id: crate::world_boundary::DEFAULT_ENVIRONMENT_OBSERVER_ID,
            observer_role: WorldObserverRole::Environment.code(),
            threat,
            content,
            correlation_id: 0,
            observed_ns,
        }
    }
}

/// 适配器动作回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterReceipt {
    pub delivered: bool,
    pub evidence: u64,
}

/// 外部适配器必须实现的契约。
pub trait WorldAdapter {
    /// 取一帧外部感知；没有新观测时返回 `Ok(None)`。
    fn perceive(&mut self) -> Result<Option<AdapterPercept>, AdapterError>;

    /// 执行一个已通过三闸的外部动作。
    fn act(&mut self, action: &Event) -> Result<AdapterReceipt, AdapterError>;
}

/// 感知帧校验拒绝原因（封闭枚举）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum PerceptRejection {
    ProtocolMismatch = 1,
    InvalidObserver = 2,
    InvalidRole = 3,
    InvalidThreat = 4,
}

impl PerceptRejection {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

/// 校验外部感知帧并转成内部世界输入请求。
///
/// 纯函数：校验失败不产生任何内部副作用（不消耗事件 ID、不入队列）。
/// 通过后仍由 `WorldBoundary::inject` 做第二次边界校验。
pub fn validate_percept(percept: &AdapterPercept) -> Result<WorldInputRequest, PerceptRejection> {
    if percept.protocol_version != ADAPTER_PROTOCOL_VERSION {
        return Err(PerceptRejection::ProtocolMismatch);
    }
    if percept.observer_id == 0 {
        return Err(PerceptRejection::InvalidObserver);
    }
    let observer_role = WorldObserverRole::try_from_code(percept.observer_role)
        .map_err(|_| PerceptRejection::InvalidRole)?;
    if !percept.threat.is_finite() || !(0.0..=1.0).contains(&percept.threat) {
        return Err(PerceptRejection::InvalidThreat);
    }
    Ok(WorldInputRequest {
        observer_id: percept.observer_id,
        observer_role,
        threat: percept.threat,
        content: percept.content,
        correlation_id: percept.correlation_id,
    })
}

/// 外部闸门拒绝原因（封闭枚举）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalDenial {
    /// 动作事件无法解码（权限码非法、种类码非法、非外部权限声明）。
    MalformedEvent,
    /// 三闸拒绝（权限 / 风险 / 不可逆）。
    Gate(AuthorizationDenial),
    /// 适配器执行失败。
    AdapterFault(AdapterError),
}

impl ExternalDenial {
    /// 稳定外码：1 = 事件非法，2 = 三闸拒绝，3 = 适配器故障。
    pub const fn code(&self) -> u16 {
        match self {
            Self::MalformedEvent => 1,
            Self::Gate(_) => 2,
            Self::AdapterFault(_) => 3,
        }
    }

    /// 细分码：三闸或适配器故障的具体原因；事件非法时为 0。
    pub const fn detail(&self) -> u16 {
        match self {
            Self::MalformedEvent => 0,
            Self::Gate(denial) => denial.code(),
            Self::AdapterFault(error) => error.code(),
        }
    }
}

/// 适配器侧计数。全部只增不减，用于「失败不污染内部状态」的对照证据。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdapterCounters {
    /// 校验通过并成功注入内部世界队列的感知帧。
    pub percepts_accepted: u64,
    /// 校验失败被边界拒绝的感知帧。
    pub percepts_rejected: u64,
    /// 适配器 `perceive` 返回错误的次数。
    pub percept_faults: u64,
    /// 校验通过但内部 `WorldBoundary::inject` 拒绝（容量等）的次数。
    pub boundary_rejections: u64,
    /// 通过三闸并成功转发给适配器的动作。
    pub actions_forwarded: u64,
    /// 被三闸拒绝的外部动作。
    pub actions_denied: u64,
    /// 适配器 `act` 返回错误的次数。
    pub action_faults: u64,
}

impl AdapterCounters {
    fn bump(counter: &mut u64) {
        *counter = counter.saturating_add(1);
    }
}

/// 一次 `pump_adapter` 的结果汇总（只读证据，不含内部状态）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdapterPumpReport {
    /// 校验通过并注入内部世界队列的感知帧数。
    pub accepted: u64,
    /// 校验失败被边界拒绝的感知帧数。
    pub rejected: u64,
    /// 校验通过但内部边界拒绝（容量等）的帧数。
    pub boundary_rejections: u64,
    /// 适配器 `perceive` 报错的次数。
    pub faults: u64,
}

/// 适配器槽：适配器实例 + 部署侧授权 + 计数。
pub struct AdapterSlot {
    adapter: Box<dyn WorldAdapter>,
    grant: ActionGrant,
    counters: AdapterCounters,
}

impl AdapterSlot {
    pub fn new(adapter: Box<dyn WorldAdapter>, grant: ActionGrant) -> Self {
        Self {
            adapter,
            grant,
            counters: AdapterCounters::default(),
        }
    }

    pub const fn grant(&self) -> ActionGrant {
        self.grant
    }

    pub const fn counters(&self) -> AdapterCounters {
        self.counters
    }

    /// 该动作种类是否被部署侧授予外部效果。
    pub fn grants(&self, kind_code: u16) -> bool {
        self.grant.allows(kind_code)
    }

    pub fn note_percept_accepted(&mut self) {
        AdapterCounters::bump(&mut self.counters.percepts_accepted);
    }

    pub fn note_percept_rejected(&mut self) {
        AdapterCounters::bump(&mut self.counters.percepts_rejected);
    }

    pub fn note_boundary_rejection(&mut self) {
        AdapterCounters::bump(&mut self.counters.boundary_rejections);
    }

    /// 取一帧外部感知；适配器报错只计数，不触碰内部状态。
    pub fn perceive(&mut self) -> Result<Option<AdapterPercept>, AdapterError> {
        match self.adapter.perceive() {
            Ok(percept) => Ok(percept),
            Err(error) => {
                AdapterCounters::bump(&mut self.counters.percept_faults);
                Err(error)
            }
        }
    }

    /// 外部闸门：解码 → 三闸（含种类授权）→ 转发。
    ///
    /// 任何一步失败都只计数并返回拒绝原因；调用方据此**不执行内部提交**。
    pub fn authorize_and_forward(
        &mut self,
        action: &Event,
        gate: ActionGate,
    ) -> Result<AdapterReceipt, ExternalDenial> {
        let word0 = action.payload.word(0);
        let word1 = action.payload.word(1);
        let kind_code = action.payload.word(2) as u16;
        let Some(permission) = decode_action_permission(word0) else {
            AdapterCounters::bump(&mut self.counters.actions_denied);
            return Err(ExternalDenial::MalformedEvent);
        };
        if permission != ActionPermission::External {
            AdapterCounters::bump(&mut self.counters.actions_denied);
            return Err(ExternalDenial::MalformedEvent);
        }
        let Some(kind) = ActionKind::from_code(kind_code) else {
            AdapterCounters::bump(&mut self.counters.actions_denied);
            return Err(ExternalDenial::MalformedEvent);
        };
        if !kind.is_world_action() {
            AdapterCounters::bump(&mut self.counters.actions_denied);
            return Err(ExternalDenial::MalformedEvent);
        }
        let risk = f32::from_bits(word1 as u32);
        let reversible = (word1 >> 32) & 1 == 1;
        let candidate =
            ActionCandidate::new(decode_candidate_id(word0), kind.name(), risk, reversible);
        let granted = self.grant.allows(kind_code);
        if let Err(denial) = gate.authorize_with(candidate, ActionPermission::External, granted) {
            AdapterCounters::bump(&mut self.counters.actions_denied);
            return Err(ExternalDenial::Gate(denial));
        }
        match self.adapter.act(action) {
            Ok(receipt) => {
                AdapterCounters::bump(&mut self.counters.actions_forwarded);
                Ok(receipt)
            }
            Err(error) => {
                AdapterCounters::bump(&mut self.counters.action_faults);
                Err(ExternalDenial::AdapterFault(error))
            }
        }
    }
}

impl std::fmt::Debug for AdapterSlot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AdapterSlot")
            .field("grant_bits", &self.grant.bits())
            .field("counters", &self.counters)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Payload, KIND_WORLD_ACTION, MODULE_ACTION, MODULE_WORLD};

    /// 脚本化适配器：按预设序列返回感知帧或错误，动作侧按预设回执或错误响应。
    struct ScriptedAdapter {
        percepts: Vec<Result<Option<AdapterPercept>, AdapterError>>,
        act_result: Result<AdapterReceipt, AdapterError>,
        acted: u64,
    }

    impl ScriptedAdapter {
        fn new(
            percepts: Vec<Result<Option<AdapterPercept>, AdapterError>>,
            act_result: Result<AdapterReceipt, AdapterError>,
        ) -> Self {
            Self {
                percepts,
                act_result,
                acted: 0,
            }
        }
    }

    impl WorldAdapter for ScriptedAdapter {
        fn perceive(&mut self) -> Result<Option<AdapterPercept>, AdapterError> {
            if self.percepts.is_empty() {
                return Ok(None);
            }
            self.percepts.remove(0)
        }

        fn act(&mut self, _action: &Event) -> Result<AdapterReceipt, AdapterError> {
            self.acted = self.acted.saturating_add(1);
            self.act_result
        }
    }

    fn external_action(candidate_id: u32, kind: ActionKind, risk: f32, reversible: bool) -> Event {
        let reversible_bit = if reversible { 1_u64 << 32 } else { 0 };
        Event::new(
            candidate_id,
            0,
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(
                crate::action::encode_action_permission(candidate_id, ActionPermission::External),
                reversible_bit | u64::from(risk.to_bits()),
                u64::from(kind.code()),
                0,
            ),
        )
    }

    #[test]
    fn percept_validation_rejects_each_reason_without_side_effects() {
        let valid = AdapterPercept::environment(0.25, 7, 1_000);
        let request = validate_percept(&valid).expect("valid percept");
        assert_eq!(request.observer_id, valid.observer_id);
        assert_eq!(request.threat, 0.25);
        assert_eq!(request.content, 7);

        let mut protocol = valid;
        protocol.protocol_version = ADAPTER_PROTOCOL_VERSION + 1;
        assert_eq!(
            validate_percept(&protocol),
            Err(PerceptRejection::ProtocolMismatch)
        );

        let mut observer = valid;
        observer.observer_id = 0;
        assert_eq!(
            validate_percept(&observer),
            Err(PerceptRejection::InvalidObserver)
        );

        let mut role = valid;
        role.observer_role = 9;
        assert_eq!(validate_percept(&role), Err(PerceptRejection::InvalidRole));

        for threat in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
            let mut invalid = valid;
            invalid.threat = threat;
            assert_eq!(
                validate_percept(&invalid),
                Err(PerceptRejection::InvalidThreat),
                "threat {threat} must be rejected"
            );
        }
    }

    #[test]
    fn adapter_error_codes_round_trip() {
        for error in [
            AdapterError::Timeout,
            AdapterError::Unavailable,
            AdapterError::ProtocolMismatch,
            AdapterError::OutOfRange,
            AdapterError::DirtyData,
            AdapterError::Refused,
        ] {
            assert_eq!(AdapterError::try_from_code(error.code()), Some(error));
        }
        assert_eq!(AdapterError::try_from_code(0), None);
        assert_eq!(AdapterError::try_from_code(7), None);
    }

    #[test]
    fn perceive_faults_only_touch_counters() {
        let adapter = ScriptedAdapter::new(
            vec![
                Ok(Some(AdapterPercept::environment(0.1, 1, 10))),
                Err(AdapterError::Timeout),
            ],
            Ok(AdapterReceipt {
                delivered: true,
                evidence: 1,
            }),
        );
        let mut slot = AdapterSlot::new(Box::new(adapter), ActionGrant::none());
        assert!(slot.perceive().expect("first percept").is_some());
        assert_eq!(slot.perceive(), Err(AdapterError::Timeout));
        assert!(slot.perceive().expect("drained").is_none());
        let counters = slot.counters();
        assert_eq!(counters.percept_faults, 1);
        assert_eq!(counters.percepts_accepted, 0);
        assert_eq!(counters.percepts_rejected, 0);
    }

    #[test]
    fn external_gate_enforces_grant_risk_and_reversibility() {
        let mut slot = AdapterSlot::new(
            Box::new(ScriptedAdapter::new(
                Vec::new(),
                Ok(AdapterReceipt {
                    delivered: true,
                    evidence: 42,
                }),
            )),
            ActionGrant::none().allow(ActionKind::Observe.code()),
        );
        let gate = ActionGate;

        // 未授权种类：权限闸拒绝，适配器不被调用。
        let denied = external_action(1, ActionKind::Maintain, 0.1, true);
        assert_eq!(
            slot.authorize_and_forward(&denied, gate),
            Err(ExternalDenial::Gate(AuthorizationDenial::Permission))
        );
        assert_eq!(slot.counters().actions_denied, 1);
        assert_eq!(slot.counters().actions_forwarded, 0);

        // 已授权但高风险不可逆：可逆性闸拒绝。
        let risky = external_action(2, ActionKind::Observe, 0.95, false);
        assert_eq!(
            slot.authorize_and_forward(&risky, gate),
            Err(ExternalDenial::Gate(AuthorizationDenial::Irreversible))
        );

        // 已授权且合法：转发成功。
        let allowed = external_action(3, ActionKind::Observe, 0.2, false);
        let receipt = slot
            .authorize_and_forward(&allowed, gate)
            .expect("authorized action forwards");
        assert!(receipt.delivered);
        assert_eq!(receipt.evidence, 42);
        let counters = slot.counters();
        assert_eq!(counters.actions_forwarded, 1);
        assert_eq!(counters.actions_denied, 2);
    }

    #[test]
    fn malformed_external_events_are_denied_before_the_adapter() {
        let mut slot = AdapterSlot::new(
            Box::new(ScriptedAdapter::new(
                Vec::new(),
                Ok(AdapterReceipt {
                    delivered: true,
                    evidence: 1,
                }),
            )),
            ActionGrant::from_bits(u32::MAX),
        );
        let gate = ActionGate;

        // 内部权限声明不得走外部闸门。
        let internal = Event::new(
            1,
            0,
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(1, 0, u64::from(ActionKind::Observe.code()), 0),
        );
        assert_eq!(
            slot.authorize_and_forward(&internal, gate),
            Err(ExternalDenial::MalformedEvent)
        );

        // 非法权限码。
        let forged = Event::new(
            2,
            0,
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(2 | (7_u64 << 32), 0, 0, 0),
        );
        assert_eq!(
            slot.authorize_and_forward(&forged, gate),
            Err(ExternalDenial::MalformedEvent)
        );

        // 非法种类码。
        let unknown_kind = Event::new(
            3,
            0,
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(
                crate::action::encode_action_permission(3, ActionPermission::External),
                0,
                99,
                0,
            ),
        );
        assert_eq!(
            slot.authorize_and_forward(&unknown_kind, gate),
            Err(ExternalDenial::MalformedEvent)
        );

        // 非世界动作种类（Wait 不产生外部效果）。
        let non_world = external_action(4, ActionKind::Wait, 0.1, true);
        assert_eq!(
            slot.authorize_and_forward(&non_world, gate),
            Err(ExternalDenial::MalformedEvent)
        );

        assert_eq!(slot.counters().actions_forwarded, 0);
        assert_eq!(slot.counters().actions_denied, 4);
    }

    #[test]
    fn adapter_action_faults_are_counted_and_isolated() {
        let mut slot = AdapterSlot::new(
            Box::new(ScriptedAdapter::new(Vec::new(), Err(AdapterError::Refused))),
            ActionGrant::none().allow(ActionKind::Observe.code()),
        );
        let action = external_action(9, ActionKind::Observe, 0.1, true);
        let denial = slot
            .authorize_and_forward(&action, ActionGate)
            .expect_err("adapter refusal must surface");
        assert_eq!(denial, ExternalDenial::AdapterFault(AdapterError::Refused));
        assert_eq!(denial.code(), 3);
        assert_eq!(denial.detail(), AdapterError::Refused.code());
        let counters = slot.counters();
        assert_eq!(counters.action_faults, 1);
        assert_eq!(counters.actions_forwarded, 0);
    }

    #[test]
    fn slot_debug_view_does_not_expose_adapter_internals() {
        let slot = AdapterSlot::new(
            Box::new(ScriptedAdapter::new(Vec::new(), Err(AdapterError::Timeout))),
            ActionGrant::none().allow(0),
        );
        let rendered = format!("{slot:?}");
        assert!(rendered.contains("AdapterSlot"));
        assert!(rendered.contains("grant_bits"));
        assert!(!rendered.contains("ScriptedAdapter"));
    }
}
