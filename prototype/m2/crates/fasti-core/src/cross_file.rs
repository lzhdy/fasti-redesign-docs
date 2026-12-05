//! 跨文件水位只读检测（M39.4）。
//!
//! 三个状态文件由 Runtime 组合根单写者分别写入，**没有跨文件事务**：崩溃可能停在
//! 「学习候选行已落盘、目标未提交」的窗口里。重启后学习账本会承认该候选（at-most-once），
//! 而目标账本永远没有对应迁移——这就是跨文件水位不一致。本模块只做**只读检测**：
//! 不修复、不新增写门、不改文件格式、不发审计事件。
//!
//! 可证明的因果链（均已在代码中核实，不是推测）：
//! - `LogicalClock::now_ns` 是 `const fn` 只读字段，时钟只由 `advance_ns` 推进，
//!   因此同一次动作内学习行与目标迁移的 `time_ns` 必然相等；
//! - `commit_outcome_ledger` 用 `outcome.action_kind.code()` 作为进度/完成迁移的
//!   `reason_code`，并把同一个 `now_ns` 写进迁移；
//! - 成功且绑定目标的动作若 `goal_progress_delta_bp > 0`，必然产生 `Progressed`
//!   （目标达标时再加一条 `Completed`）迁移。
//!
//! 因此「必须存在对应迁移」只覆盖进度必然为正的组合（见 [`expects_goal_transition`]）；
//! 其余组合（例如 `Observe` 作用于非 Exploration 目标，`sandbox.rs` 里
//! `goal_progress_delta_bp` 为 0）**不校验**，宁可少查几行也不误报。
//!
//! 边界：只证明「学习侧已应用而目标侧无对应迁移」这一类不一致可被检出；不证明记忆
//! 可靠性、持久化可靠性或任何脑事实。

use std::collections::BTreeSet;

use crate::decision::ActionKind;
use crate::goal::{GoalKind, GoalLedgerSnapshot, GoalTransition, GoalTransitionKind};
use crate::learning::LearningSnapshot;
use crate::learning_store::{LearningDisposition, LearningDispositionStatus, LearningJournalRow};

/// 跨文件水位只读报告：全部为纯数值与布尔，不含自然语言原文。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrossFileWatermarkReport {
    /// 学习侧已应用的最大 outcome 编号。
    pub learning_last_outcome_id: u64,
    /// 学习侧下一个 outcome 编号。
    pub learning_next_outcome_id: u64,
    /// 学习侧累计成功应用次数。
    pub learning_updates_count: u64,
    /// 本次读到的未压缩 `U` 行数。
    pub learning_journal_rows: u64,
    /// 目标侧下一个目标编号。
    pub goal_next_goal_id: u64,
    /// 目标侧下一个迁移编号。
    pub goal_next_transition_id: u64,
    /// 目标侧当前保留的迁移条数（历史有界，可能被截断）。
    pub goal_transitions_retained: u64,
    /// 保留迁移中的最大时间戳；0 表示无迁移。
    pub goal_newest_transition_time_ns: u64,
    /// 保留迁移中的最小时间戳；0 表示无迁移。
    pub goal_oldest_transition_time_ns: u64,
    /// 纳入校验（必须存在对应迁移）的学习更新行数。
    pub checked_rows: u64,
    /// 目标迁移历史窗口未覆盖、无法判定的行数。
    pub unverifiable_rows: u64,
    /// 因存在 `Aborted` 处置记录而排除的行数（已显式处置，不再校验）。
    pub aborted_rows: u64,
    /// 是否检出「学习侧已应用、目标侧无对应迁移」。
    pub learning_ahead_of_goals: bool,
    /// 首个被检出的孤儿更新编号；0 表示无。
    pub orphaned_outcome_id: u64,
}

/// 该更新是否必然在目标账本留下一条 `Progressed` / `Completed` 迁移。
///
/// 只覆盖 `sandbox.rs` 中「成功 ⇒ `goal_progress_delta_bp > 0`」的组合：
/// - `AdvanceGoal` 成功时固定 2_500；
/// - `Observe` / `MitigateThreat` / `Maintain` 只有作用于各自匹配的目标种类时才推进进度，
///   且实际 delta 为 0 时补 `GOAL_RESOLUTION_BONUS_BP`，因此仍为正。
///
/// 其余组合成功时可能合法地不产生迁移，一律不校验。
pub const fn expects_goal_transition(action_kind: ActionKind, goal_kind: Option<GoalKind>) -> bool {
    match (action_kind, goal_kind) {
        (ActionKind::AdvanceGoal, Some(_)) => true,
        (ActionKind::Observe, Some(GoalKind::Exploration)) => true,
        (ActionKind::MitigateThreat, Some(GoalKind::Safety)) => true,
        (ActionKind::Maintain, Some(GoalKind::Maintenance)) => true,
        _ => false,
    }
}

/// 纯函数：按上述因果链比对学习 journal 与目标迁移历史。不做任何 I/O。
pub fn evaluate_cross_file_watermarks(
    learning: Option<&LearningSnapshot>,
    rows: &[LearningJournalRow],
    dispositions: &[LearningDisposition],
    goals: Option<&GoalLedgerSnapshot>,
) -> CrossFileWatermarkReport {
    let mut report = CrossFileWatermarkReport::default();
    if let Some(snapshot) = learning {
        report.learning_last_outcome_id = snapshot.last_outcome_id;
        report.learning_next_outcome_id = snapshot.next_outcome_id;
        report.learning_updates_count = snapshot.updates_count;
    }
    report.learning_journal_rows = rows.len() as u64;

    let transitions: &[GoalTransition] = goals
        .map(|snapshot| snapshot.transitions.as_slice())
        .unwrap_or(&[]);
    if let Some(snapshot) = goals {
        report.goal_next_goal_id = snapshot.next_goal_id;
        report.goal_next_transition_id = snapshot.next_transition_id;
    }
    report.goal_transitions_retained = transitions.len() as u64;
    report.goal_newest_transition_time_ns = transitions
        .iter()
        .map(|item| item.time_ns)
        .max()
        .unwrap_or(0);
    report.goal_oldest_transition_time_ns = transitions
        .iter()
        .map(|item| item.time_ns)
        .min()
        .unwrap_or(0);
    // 历史被截断：已分配过的迁移编号多于当前保留条数。
    let history_truncated = report.goal_next_transition_id > 1 + report.goal_transitions_retained;

    let aborted: BTreeSet<u64> = dispositions
        .iter()
        .filter(|record| record.status == LearningDispositionStatus::Aborted)
        .map(|record| record.outcome_id)
        .collect();

    for row in rows {
        if aborted.contains(&row.outcome_id) {
            report.aborted_rows += 1;
            continue;
        }
        if !row.success || !expects_goal_transition(row.action_kind, row.goal_kind) {
            continue;
        }
        report.checked_rows += 1;
        if transitions.is_empty() {
            // 目标侧一条迁移都没有：若历史未被截断，则「绑定目标的成功动作」不可能发生，
            // 属可证明的孤儿；若历史被截断则无法判定。
            if history_truncated {
                report.unverifiable_rows += 1;
            } else {
                flag_orphan(&mut report, row.outcome_id);
            }
            continue;
        }
        if row.time_ns < report.goal_oldest_transition_time_ns {
            report.unverifiable_rows += 1;
            continue;
        }
        let matched = transitions.iter().any(|transition| {
            matches!(
                transition.kind,
                GoalTransitionKind::Progressed | GoalTransitionKind::Completed
            ) && transition.reason_code == row.action_kind.code()
                && transition.time_ns == row.time_ns
        });
        if !matched {
            flag_orphan(&mut report, row.outcome_id);
        }
    }
    report
}

fn flag_orphan(report: &mut CrossFileWatermarkReport, outcome_id: u64) {
    report.learning_ahead_of_goals = true;
    if report.orphaned_outcome_id == 0 {
        report.orphaned_outcome_id = outcome_id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::DriveState;
    use crate::goal::GoalStatus;
    use crate::learning_store::LearningDispositionReason;

    fn row(
        outcome_id: u64,
        time_ns: u64,
        action_kind: ActionKind,
        goal_kind: Option<GoalKind>,
        success: bool,
    ) -> LearningJournalRow {
        LearningJournalRow {
            outcome_id,
            time_ns,
            action_kind,
            goal_kind,
            success,
        }
    }

    fn transition(
        id: u64,
        kind: GoalTransitionKind,
        reason_code: u16,
        time_ns: u64,
    ) -> GoalTransition {
        GoalTransition {
            id,
            goal_id: 1,
            kind,
            from_status: GoalStatus::Active,
            to_status: GoalStatus::Active,
            reason_code,
            evidence: 0,
            time_ns,
            goal_version: 1,
        }
    }

    fn goals(transitions: Vec<GoalTransition>, next_transition_id: u64) -> GoalLedgerSnapshot {
        GoalLedgerSnapshot {
            drives: DriveState::new(),
            goals: Vec::new(),
            transitions,
            next_goal_id: 2,
            next_transition_id,
        }
    }

    fn aborted(outcome_id: u64) -> LearningDisposition {
        LearningDisposition {
            outcome_id,
            status: LearningDispositionStatus::Aborted,
            reason: LearningDispositionReason::ExplicitAbort,
            goal_id: 1,
            action_kind: ActionKind::AdvanceGoal,
            goal_kind: Some(GoalKind::Resource),
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp: 0,
            maintenance_bp: 0,
            reward_bp: 0,
            success: true,
            key: 0,
            evidence: 0,
            time_ns: 0,
        }
    }

    #[test]
    fn a_matched_action_pair_reports_no_inconsistency() {
        let rows = vec![row(
            1,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(
            vec![
                transition(1, GoalTransitionKind::Activated, 22, 50),
                transition(
                    2,
                    GoalTransitionKind::Progressed,
                    ActionKind::AdvanceGoal.code(),
                    100,
                ),
            ],
            3,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert_eq!(report.checked_rows, 1);
        assert_eq!(report.unverifiable_rows, 0);
        assert_eq!(report.aborted_rows, 0);
        assert!(!report.learning_ahead_of_goals);
        assert_eq!(report.orphaned_outcome_id, 0);
        assert_eq!(report.goal_newest_transition_time_ns, 100);
        assert_eq!(report.goal_oldest_transition_time_ns, 50);
    }

    #[test]
    fn a_learning_row_without_a_goal_transition_is_flagged() {
        let rows = vec![row(
            7,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(
            vec![
                transition(1, GoalTransitionKind::Proposed, 21, 40),
                transition(2, GoalTransitionKind::Activated, 22, 50),
            ],
            3,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert_eq!(report.checked_rows, 1);
        assert!(report.learning_ahead_of_goals);
        assert_eq!(report.orphaned_outcome_id, 7);
    }

    #[test]
    fn a_transition_at_a_different_time_does_not_match() {
        let rows = vec![row(
            1,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(
            vec![transition(
                1,
                GoalTransitionKind::Progressed,
                ActionKind::AdvanceGoal.code(),
                90,
            )],
            2,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert!(report.learning_ahead_of_goals);
        assert_eq!(report.orphaned_outcome_id, 1);
    }

    #[test]
    fn an_aborted_candidate_is_excluded_from_the_check() {
        let rows = vec![row(
            3,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(
            vec![transition(1, GoalTransitionKind::Activated, 22, 50)],
            2,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[aborted(3)], Some(&snapshot));
        assert_eq!(report.aborted_rows, 1);
        assert_eq!(report.checked_rows, 0);
        assert!(!report.learning_ahead_of_goals);
    }

    #[test]
    fn a_row_older_than_the_retained_history_is_unverifiable() {
        let rows = vec![row(
            1,
            10,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(
            vec![transition(9, GoalTransitionKind::Progressed, 1, 500)],
            10,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert_eq!(report.checked_rows, 1);
        assert_eq!(report.unverifiable_rows, 1);
        assert!(!report.learning_ahead_of_goals);
    }

    #[test]
    fn an_empty_goal_history_without_truncation_flags_the_row() {
        let rows = vec![row(
            1,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(Vec::new(), 1);
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert!(report.learning_ahead_of_goals);
        assert_eq!(report.orphaned_outcome_id, 1);
    }

    #[test]
    fn an_empty_goal_history_with_truncation_is_unverifiable() {
        let rows = vec![row(
            1,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let snapshot = goals(Vec::new(), 9);
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert_eq!(report.unverifiable_rows, 1);
        assert!(!report.learning_ahead_of_goals);
    }

    #[test]
    fn a_missing_goal_file_flags_the_row() {
        let rows = vec![row(
            1,
            100,
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            true,
        )];
        let report = evaluate_cross_file_watermarks(None, &rows, &[], None);
        assert!(report.learning_ahead_of_goals);
        assert_eq!(report.orphaned_outcome_id, 1);
        assert_eq!(report.goal_transitions_retained, 0);
    }

    #[test]
    fn kinds_that_may_skip_progress_are_not_checked() {
        let rows = vec![
            row(1, 100, ActionKind::Observe, Some(GoalKind::Resource), true),
            row(
                2,
                100,
                ActionKind::MitigateThreat,
                Some(GoalKind::Resource),
                true,
            ),
            row(3, 100, ActionKind::Maintain, Some(GoalKind::Safety), true),
            row(4, 100, ActionKind::Observe, None, true),
            row(
                5,
                100,
                ActionKind::AdvanceGoal,
                Some(GoalKind::Resource),
                false,
            ),
        ];
        let snapshot = goals(
            vec![transition(1, GoalTransitionKind::Activated, 22, 50)],
            2,
        );
        let report = evaluate_cross_file_watermarks(None, &rows, &[], Some(&snapshot));
        assert_eq!(report.checked_rows, 0, "零进度或失败组合不校验，避免误报");
        assert!(!report.learning_ahead_of_goals);
    }

    #[test]
    fn matching_goal_kinds_are_checked() {
        assert!(expects_goal_transition(
            ActionKind::Observe,
            Some(GoalKind::Exploration)
        ));
        assert!(expects_goal_transition(
            ActionKind::MitigateThreat,
            Some(GoalKind::Safety)
        ));
        assert!(expects_goal_transition(
            ActionKind::Maintain,
            Some(GoalKind::Maintenance)
        ));
        assert!(expects_goal_transition(
            ActionKind::AdvanceGoal,
            Some(GoalKind::Capability)
        ));
        assert!(!expects_goal_transition(ActionKind::AdvanceGoal, None));
    }

    #[test]
    fn learning_watermarks_are_reported_verbatim() {
        let snapshot = LearningSnapshot {
            next_outcome_id: 4,
            last_outcome_id: 3,
            updates_count: 3,
            entries: Vec::new(),
        };
        let report = evaluate_cross_file_watermarks(Some(&snapshot), &[], &[], None);
        assert_eq!(report.learning_last_outcome_id, 3);
        assert_eq!(report.learning_next_outcome_id, 4);
        assert_eq!(report.learning_updates_count, 3);
        assert_eq!(report.learning_journal_rows, 0);
    }
}
