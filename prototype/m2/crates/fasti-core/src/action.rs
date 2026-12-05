#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionCandidate {
    pub id: u32,
    pub name: &'static str,
    pub risk: f32,
    pub reversible: bool,
}

impl ActionCandidate {
    pub const fn new(id: u32, name: &'static str, risk: f32, reversible: bool) -> Self {
        Self {
            id,
            name,
            risk,
            reversible,
        }
    }
}

/// M46 动作权限来源。
///
/// `Internal` 是现状默认路径：动作只在内部沙箱生效，不需要外部授权。
/// `External` 表示动作会产生真实外部效果，必须由部署侧显式授权。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum ActionPermission {
    #[default]
    Internal = 0,
    External = 1,
}

impl ActionPermission {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn try_from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Internal),
            1 => Some(Self::External),
            _ => None,
        }
    }
}

/// 外部效果授权：按 `ActionKind::code()` 的位掩码。
///
/// 默认空集表示「不授权任何外部效果」。掩码只表达部署侧授予的动作种类，
/// 不表达风险高低——风险与可逆性仍由 [`ActionGate`] 独立裁决。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionGrant(u32);

impl ActionGrant {
    pub const NONE: ActionGrant = ActionGrant(0);

    pub const fn none() -> Self {
        Self(0)
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 授予某个动作种类（`kind_code` 超出 32 位掩码范围时忽略，不 panic）。
    pub fn allow(mut self, kind_code: u16) -> Self {
        if kind_code < 32 {
            self.0 |= 1_u32 << kind_code;
        }
        self
    }

    pub const fn allows(self, kind_code: u16) -> bool {
        kind_code < 32 && (self.0 >> kind_code) & 1 == 1
    }
}

/// 三闸拒绝原因（封闭枚举，码值稳定，供审计与跨进程比对）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum AuthorizationDenial {
    /// 未获授权的外部效果动作。权限闸先于风险闸裁决。
    Permission = 1,
    /// 风险值非法（非有限或越出 `[0, 1]`）。
    Risk = 2,
    /// 风险超过上限且动作不可逆。
    Irreversible = 3,
}

impl AuthorizationDenial {
    pub const fn code(self) -> u16 {
        self as u16
    }
}

/// 动作事件 `word(0)` 的权限位偏移：`candidate_id` 占低 32 位，权限码占高 32 位。
pub const ACTION_PERMISSION_SHIFT: u32 = 32;

/// 编码动作事件的 `word(0)`。`Internal` 时与裸 `candidate_id` 逐位相同。
pub const fn encode_action_permission(candidate_id: u32, permission: ActionPermission) -> u64 {
    (candidate_id as u64) | ((permission.code() as u64) << ACTION_PERMISSION_SHIFT)
}

pub const fn decode_candidate_id(word0: u64) -> u32 {
    word0 as u32
}

/// 解码权限位。高 32 位含非法码或超出 `u16` 时返回 `None`（调用方按伪造拒绝）。
pub const fn decode_action_permission(word0: u64) -> Option<ActionPermission> {
    let high = word0 >> ACTION_PERMISSION_SHIFT;
    if high > u16::MAX as u64 {
        return None;
    }
    ActionPermission::try_from_code(high as u16)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionGate;

impl ActionGate {
    /// 风险上限（闭区间）。超过它必须可逆。
    pub const MAX_AUTHORIZED_RISK: f32 = 0.8;

    /// M26 起的既有入口：等价于 `Internal` 权限下的三闸裁决。
    pub fn authorize(&self, candidate: ActionCandidate) -> bool {
        self.authorize_with(candidate, ActionPermission::Internal, false)
            .is_ok()
    }

    /// 三闸裁决：权限 → 风险合法性 → 风险/可逆性。
    ///
    /// - 权限闸：`External` 必须由调用方给出 `granted`；`Internal` 忽略 `granted`。
    /// - 风险闸：非有限或越出 `[0, 1]` 的风险值一律拒绝（M46 前 `NaN` 风险在可逆动作上会被放行）。
    /// - 可逆性闸：风险超过 [`Self::MAX_AUTHORIZED_RISK`] 时动作必须可逆。
    pub fn authorize_with(
        &self,
        candidate: ActionCandidate,
        permission: ActionPermission,
        granted: bool,
    ) -> Result<(), AuthorizationDenial> {
        if permission == ActionPermission::External && !granted {
            return Err(AuthorizationDenial::Permission);
        }
        if !candidate.risk.is_finite() || !(0.0..=1.0).contains(&candidate.risk) {
            return Err(AuthorizationDenial::Risk);
        }
        if candidate.risk > Self::MAX_AUTHORIZED_RISK && !candidate.reversible {
            return Err(AuthorizationDenial::Irreversible);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_irreversible_high_risk_action() {
        let gate = ActionGate;
        let candidate = ActionCandidate::new(1, "dangerous", 0.9, false);
        assert!(!gate.authorize(candidate));
        assert_eq!(
            gate.authorize_with(candidate, ActionPermission::Internal, false),
            Err(AuthorizationDenial::Irreversible)
        );
    }

    #[test]
    fn allows_reversible_high_risk_action() {
        let gate = ActionGate;
        let candidate = ActionCandidate::new(1, "experiment", 0.9, true);
        assert!(gate.authorize(candidate));
        assert!(gate
            .authorize_with(candidate, ActionPermission::Internal, false)
            .is_ok());
    }

    #[test]
    fn legacy_authorize_keeps_internal_semantics() {
        let gate = ActionGate;
        assert!(gate.authorize(ActionCandidate::new(1, "observe", 0.3, false)));
        assert!(gate.authorize(ActionCandidate::new(2, "edge", 0.8, false)));
        assert!(!gate.authorize(ActionCandidate::new(3, "over", 0.81, false)));
        // 内部动作不需要外部授权。
        assert!(gate
            .authorize_with(
                ActionCandidate::new(4, "internal", 0.1, false),
                ActionPermission::Internal,
                false
            )
            .is_ok());
    }

    #[test]
    fn invalid_risk_values_are_denied_even_when_reversible() {
        let gate = ActionGate;
        for risk in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.01] {
            let candidate = ActionCandidate::new(7, "invalid_risk", risk, true);
            assert_eq!(
                gate.authorize_with(candidate, ActionPermission::Internal, false),
                Err(AuthorizationDenial::Risk),
                "risk {risk} must be denied"
            );
            assert!(!gate.authorize(candidate), "risk {risk} must not authorize");
        }
    }

    #[test]
    fn external_permission_is_checked_before_risk() {
        let gate = ActionGate;
        let safe = ActionCandidate::new(1, "observe", 0.1, true);
        assert_eq!(
            gate.authorize_with(safe, ActionPermission::External, false),
            Err(AuthorizationDenial::Permission)
        );
        assert!(gate
            .authorize_with(safe, ActionPermission::External, true)
            .is_ok());
        // 未授权 + 非法风险：权限拒绝优先，审计归因唯一。
        let invalid = ActionCandidate::new(2, "nan", f32::NAN, true);
        assert_eq!(
            gate.authorize_with(invalid, ActionPermission::External, false),
            Err(AuthorizationDenial::Permission)
        );
        assert_eq!(
            gate.authorize_with(invalid, ActionPermission::External, true),
            Err(AuthorizationDenial::Risk)
        );
    }

    #[test]
    fn permission_codec_round_trips_and_rejects_garbage() {
        for permission in [ActionPermission::Internal, ActionPermission::External] {
            let word = encode_action_permission(42, permission);
            assert_eq!(decode_candidate_id(word), 42);
            assert_eq!(decode_action_permission(word), Some(permission));
        }
        // 默认内部权限与裸 candidate_id 逐位相同（默认路径零改动）。
        assert_eq!(encode_action_permission(42, ActionPermission::Internal), 42);
        // 非法权限码与越界高位一律解码失败，按伪造拒绝。
        assert_eq!(
            decode_action_permission(2_u64 << ACTION_PERMISSION_SHIFT),
            None
        );
        assert_eq!(
            decode_action_permission((u64::from(u16::MAX) + 1) << ACTION_PERMISSION_SHIFT),
            None
        );
        assert_eq!(decode_action_permission(u64::MAX), None);
        assert_eq!(decode_candidate_id(u64::MAX), u32::MAX);
    }

    #[test]
    fn grant_mask_covers_action_kind_codes() {
        let grant = ActionGrant::none().allow(0).allow(7);
        assert!(grant.allows(0));
        assert!(grant.allows(7));
        assert!(!grant.allows(1));
        assert!(!grant.allows(8));
        // 越界种类码被忽略，不 panic、不污染掩码。
        let bounded = ActionGrant::none().allow(32).allow(u16::MAX);
        assert!(bounded.is_empty());
        assert_eq!(ActionGrant::NONE.bits(), 0);
        assert_eq!(ActionGrant::from_bits(grant.bits()), grant);
    }
}
