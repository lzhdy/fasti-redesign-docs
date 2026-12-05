//! 身份 scope 跳变只读检测（M44.4）。
//!
//! 决策身份 scope 是**派生量**，只由两个运行期事实决定
//! （`Runtime::identity_decision_scope`）：是否配置了沙箱（→ `SandboxDomain`）、社会镜映
//! 是否存在已接受/部分接受的命题（→ `SocialContext`），其余一律 `Unspecified`。这两个事实
//! **都不落盘**：社会镜映 `rebuild` 直接清空全部命题（`social_mirror.rs`），沙箱按 M39.5
//! 冻结口径不持久化。因此**重启前的 scope 本身不可得**，本模块交付的不是跨进程数值 diff，
//! 而是三件可核验的东西：
//!
//! 1. **重建边界处的真实跳变观测**：每个社会镜映重建边界前后各取一次 scope，两端都在同一
//!    进程内可得，跳变（`jumped`）与方向（`from_code` → `to_code`）可直接核验；
//! 2. **封闭原因码**：两个结构性原因码恒置，含义是「本边界无法证明重启前的 scope」；两个
//!    条件性原因码只在命中时置位，说明本次观测到的跳变来源；
//! 3. **跳变后果的可核验计数**：稳定认领价值条数，以及其中因 scope 与边界后的决策 scope
//!    不匹配而必然保持中性（被抑制）的条数。两个计数由 `Runtime` 只读统计后传入——身份
//!    注册表的访问按 M43 静态边界只允许出现在 `runtime.rs` / `identity_ownership.rs` 等
//!    白名单模块，本模块因此**不持有任何身份注册表句柄**，只做纯分类。
//!
//! 边界（必须与结论一起被引用）：
//! - **只读**：纯函数，不做任何 I/O、不修改任何输入、不新增写门、不发审计事件、不改写任何
//!   状态文件、不扩记忆 schema、不改 `passed` 判定。
//! - **不修复**：不做社会镜映持久化（另立工单），不补写任何 scope，不改身份提示规则。
//! - **不证明**：不证明身份连续性、自我同一性、人格或任何脑事实；被抑制计数只说明「身份
//!   提示在该 scope 下按既有规则保持中性」，不说明价值本身失效或被推翻。

use crate::identity_ownership::IdentityScopeCode;

/// 结构性：社会镜映不落盘，重建即清空全部命题，跨进程边界的重启前 scope 不可得。
pub const IDENTITY_SCOPE_MIRROR_NOT_PERSISTED: u32 = 1 << 0;
/// 结构性：沙箱配置不持久化（M39.5 冻结口径），跨进程的 `SandboxDomain` 不可得。
pub const IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED: u32 = 1 << 1;
/// 条件性：边界前为 `SocialContext`、边界后不是——本次跳变由社会镜映重建清空造成。
pub const IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED: u32 = 1 << 2;
/// 条件性：边界前后「是否处于 `SandboxDomain`」发生变化——沙箱配置在边界两侧不同。
pub const IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED: u32 = 1 << 3;
/// 条件性：存在稳定认领价值因 scope 与边界后决策 scope 不匹配而必然中性。
pub const IDENTITY_SCOPE_VALUES_SUPPRESSED: u32 = 1 << 4;

/// 原因码槽位数；供遍历与自检使用。
pub const IDENTITY_SCOPE_JUMP_REASON_SLOTS: usize = 5;

/// 全部原因码（按槽位顺序）。
pub const IDENTITY_SCOPE_JUMP_REASONS: [u32; IDENTITY_SCOPE_JUMP_REASON_SLOTS] = [
    IDENTITY_SCOPE_MIRROR_NOT_PERSISTED,
    IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED,
    IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED,
    IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED,
    IDENTITY_SCOPE_VALUES_SUPPRESSED,
];

/// 单个重建边界的身份 scope 跳变只读报告；全部为纯数值，不含自然语言原文。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdentityScopeJump {
    /// 边界前后 scope 是否不同。
    pub jumped: bool,
    /// 边界前的 scope 码（`IdentityScopeCode::code`）。
    pub from_code: u16,
    /// 边界后的 scope 码。
    pub to_code: u16,
    /// 封闭原因码位掩码（`IDENTITY_SCOPE_*` 的按位或）。
    pub reason_mask: u32,
    /// 稳定认领价值条数（由调用方只读统计后传入）。
    pub stable_values: u32,
    /// 其中因 `current_scope != to` 而必然中性的条数（由调用方只读统计后传入）。
    pub suppressed_values: u32,
}

/// 纯函数：比对重建边界前后的决策身份 scope，并按传入的只读计数标注后果。
/// 不做任何 I/O，不修改任何输入，不持有任何身份注册表句柄。
pub fn evaluate_identity_scope_jump(
    before: IdentityScopeCode,
    after: IdentityScopeCode,
    stable_values: u32,
    suppressed_values: u32,
) -> IdentityScopeJump {
    // 两个结构性原因码恒置：本边界只能观测进程内的两端，无法证明重启前的 scope。
    let mut reason_mask =
        IDENTITY_SCOPE_MIRROR_NOT_PERSISTED | IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED;
    if before == IdentityScopeCode::SocialContext && after != IdentityScopeCode::SocialContext {
        reason_mask |= IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED;
    }
    if (before == IdentityScopeCode::SandboxDomain) != (after == IdentityScopeCode::SandboxDomain) {
        reason_mask |= IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED;
    }
    if suppressed_values > 0 {
        reason_mask |= IDENTITY_SCOPE_VALUES_SUPPRESSED;
    }

    IdentityScopeJump {
        jumped: before != after,
        from_code: before.code(),
        to_code: after.code(),
        reason_mask,
        stable_values,
        suppressed_values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_codes_are_distinct_single_bits_and_slots_match() {
        assert_eq!(
            IDENTITY_SCOPE_JUMP_REASONS.len(),
            IDENTITY_SCOPE_JUMP_REASON_SLOTS
        );
        let mut union = 0u32;
        for reason in IDENTITY_SCOPE_JUMP_REASONS {
            assert_eq!(reason.count_ones(), 1, "reason must be a single bit");
            assert_eq!(union & reason, 0, "reasons must not overlap");
            union |= reason;
        }
    }

    #[test]
    fn unchanged_scope_reports_structural_reasons_only() {
        let jump = evaluate_identity_scope_jump(
            IdentityScopeCode::Unspecified,
            IdentityScopeCode::Unspecified,
            0,
            0,
        );
        assert!(!jump.jumped);
        assert_eq!(jump.from_code, IdentityScopeCode::Unspecified.code());
        assert_eq!(jump.to_code, IdentityScopeCode::Unspecified.code());
        assert_eq!(
            jump.reason_mask,
            IDENTITY_SCOPE_MIRROR_NOT_PERSISTED | IDENTITY_SCOPE_SANDBOX_NOT_PERSISTED
        );
        assert_eq!(jump.stable_values, 0);
        assert_eq!(jump.suppressed_values, 0);
    }

    #[test]
    fn mirror_rebuild_clearing_social_context_is_attributed() {
        let jump = evaluate_identity_scope_jump(
            IdentityScopeCode::SocialContext,
            IdentityScopeCode::Unspecified,
            0,
            0,
        );
        assert!(jump.jumped);
        assert_eq!(jump.from_code, IdentityScopeCode::SocialContext.code());
        assert_eq!(jump.to_code, IdentityScopeCode::Unspecified.code());
        assert_ne!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED, 0);
        assert_eq!(jump.reason_mask & IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED, 0);
    }

    #[test]
    fn sandbox_configuration_change_is_attributed_in_both_directions() {
        let lost = evaluate_identity_scope_jump(
            IdentityScopeCode::SandboxDomain,
            IdentityScopeCode::Unspecified,
            0,
            0,
        );
        let gained = evaluate_identity_scope_jump(
            IdentityScopeCode::Unspecified,
            IdentityScopeCode::SandboxDomain,
            0,
            0,
        );
        for jump in [lost, gained] {
            assert!(jump.jumped);
            assert_ne!(jump.reason_mask & IDENTITY_SCOPE_SANDBOX_CONFIG_CHANGED, 0);
            assert_eq!(jump.reason_mask & IDENTITY_SCOPE_MIRROR_REBUILD_CLEARED, 0);
        }
    }

    #[test]
    fn suppressed_counts_drive_the_suppression_reason() {
        let suppressed = evaluate_identity_scope_jump(
            IdentityScopeCode::SocialContext,
            IdentityScopeCode::Unspecified,
            2,
            2,
        );
        assert_eq!(suppressed.stable_values, 2);
        assert_eq!(suppressed.suppressed_values, 2);
        assert_ne!(suppressed.reason_mask & IDENTITY_SCOPE_VALUES_SUPPRESSED, 0);

        let none_suppressed = evaluate_identity_scope_jump(
            IdentityScopeCode::SocialContext,
            IdentityScopeCode::SocialContext,
            2,
            0,
        );
        assert!(!none_suppressed.jumped);
        assert_eq!(none_suppressed.stable_values, 2);
        assert_eq!(none_suppressed.suppressed_values, 0);
        assert_eq!(
            none_suppressed.reason_mask & IDENTITY_SCOPE_VALUES_SUPPRESSED,
            0
        );
    }

    #[test]
    fn evaluation_is_pure_and_repeatable() {
        let first = evaluate_identity_scope_jump(
            IdentityScopeCode::SandboxDomain,
            IdentityScopeCode::Unspecified,
            3,
            1,
        );
        let second = evaluate_identity_scope_jump(
            IdentityScopeCode::SandboxDomain,
            IdentityScopeCode::Unspecified,
            3,
            1,
        );
        assert_eq!(first, second);
    }
}
