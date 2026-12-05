//! M46 适配器演练：确定性故障适配器 + 三闸 + 失败隔离的进程内实跑。
//!
//! 用法：
//!   cargo run -p fasti-bench --example adapter_drill
//!
//! 输出：每个场景一行 `scenario=<name> result=ok|fail ...`，末尾一行
//! `ADAPTER_DRILL: passed=<bool> scenarios=<通过数>/<总数>`。
//! 任一场景不符合预期则进程以非零码退出。
//!
//! 口径：这里的一切都是**确定性脚本化适配器**，不接真实硬件、不虚构生理值；
//! 适配器输出只能经 `WorldBoundary::inject` 进入内部，失败时内部零变化。

use std::cell::Cell;
use std::rc::Rc;

use fasti_core::{
    encode_action_permission, ActionGrant, ActionKind, ActionPermission, AdapterError,
    AdapterPercept, AdapterReceipt, DeterministicSandbox, Event, Payload, Runtime, WorldAdapter,
    KIND_ADAPTER_ACTION, KIND_ADAPTER_FAULT, KIND_ADAPTER_PERCEPT, KIND_WORLD_ACTION,
    MODULE_ACTION, MODULE_WORLD,
};

/// 脚本化适配器：感知按预设序列返回，动作按预设回执或错误响应。
struct ScriptedAdapter {
    percepts: Vec<Result<Option<AdapterPercept>, AdapterError>>,
    act: Result<AdapterReceipt, AdapterError>,
    act_calls: Rc<Cell<u64>>,
}

impl ScriptedAdapter {
    fn new(
        percepts: Vec<Result<Option<AdapterPercept>, AdapterError>>,
        act: Result<AdapterReceipt, AdapterError>,
    ) -> (Self, Rc<Cell<u64>>) {
        let act_calls = Rc::new(Cell::new(0));
        (
            Self {
                percepts,
                act,
                act_calls: Rc::clone(&act_calls),
            },
            act_calls,
        )
    }

    fn delivered() -> Result<AdapterReceipt, AdapterError> {
        Ok(AdapterReceipt {
            delivered: true,
            evidence: 7,
        })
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
        self.act_calls.set(self.act_calls.get().saturating_add(1));
        self.act
    }
}

fn world_action(
    candidate_id: u32,
    kind: ActionKind,
    risk: f32,
    reversible: bool,
    permission: ActionPermission,
) -> Event {
    let reversible_bit = if reversible { 1_u64 << 32 } else { 0 };
    Event::new(
        candidate_id,
        0,
        MODULE_ACTION,
        MODULE_WORLD,
        KIND_WORLD_ACTION,
        Payload::new(
            encode_action_permission(candidate_id, permission),
            reversible_bit | u64::from(risk.to_bits()),
            u64::from(kind.code()),
            0,
        ),
    )
}

fn runtime_with_sandbox() -> Runtime {
    Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::new())
}

fn count_kind(runtime: &Runtime, kind: u16) -> usize {
    runtime
        .audit()
        .iter()
        .filter(|event| event.kind == kind)
        .count()
}

/// 场景结果收集器：每个场景只报告一个 ok/fail 与一行说明。
struct Drill {
    passed: usize,
    total: usize,
}

impl Drill {
    fn new() -> Self {
        Self {
            passed: 0,
            total: 0,
        }
    }

    fn scenario(&mut self, name: &str, checks: Vec<(&str, bool)>) {
        self.total += 1;
        let failed: Vec<&str> = checks
            .iter()
            .filter(|(_, ok)| !*ok)
            .map(|(label, _)| *label)
            .collect();
        if failed.is_empty() {
            self.passed += 1;
            println!("scenario={name} result=ok checks={}", checks.len());
        } else {
            println!(
                "scenario={name} result=fail failed_checks={}",
                failed.join(",")
            );
        }
    }
}

fn main() {
    let mut drill = Drill::new();

    // 1. 合法感知帧：进入内部队列，外部时间戳只进审计 payload。
    {
        let mut runtime = Runtime::new(16, 256, 16);
        let observed_ns = 987_654_321_u64;
        let (adapter, _) = ScriptedAdapter::new(
            vec![Ok(Some(AdapterPercept::environment(0.1, 77, observed_ns)))],
            ScriptedAdapter::delivered(),
        );
        runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());
        let before = runtime.snapshot();
        let report = runtime.pump_adapter();
        let after = runtime.snapshot();
        let audit_event = runtime
            .audit()
            .iter()
            .find(|event| event.kind == KIND_ADAPTER_PERCEPT)
            .copied();
        drill.scenario(
            "percept_happy_path",
            vec![
                ("accepted", report.accepted == 1),
                ("audit_written", audit_event.is_some()),
                (
                    "observed_ns_in_payload",
                    audit_event.map(|e| e.payload.word(0)) == Some(observed_ns),
                ),
                (
                    "internal_time_untouched",
                    audit_event.map(|e| e.time_ns) == Some(0),
                ),
                ("somatic_untouched", after.somatic == before.somatic),
                ("memory_untouched", after.memory_len == before.memory_len),
            ],
        );
    }

    // 2. 协议版本不符：拒绝，内部零变化。
    {
        let mut runtime = Runtime::new(16, 256, 16);
        let mut percept = AdapterPercept::environment(0.2, 1, 10);
        percept.protocol_version = 99;
        let (adapter, _) =
            ScriptedAdapter::new(vec![Ok(Some(percept))], ScriptedAdapter::delivered());
        runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());
        let report = runtime.pump_adapter();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "percept_protocol_mismatch",
            vec![
                ("rejected", report.rejected == 1),
                ("not_accepted", report.accepted == 0),
                ("counter", counters.percepts_rejected == 1),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 1),
                (
                    "no_percept_audit",
                    count_kind(&runtime, KIND_ADAPTER_PERCEPT) == 0,
                ),
            ],
        );
    }

    // 3. 适配器感知故障：只计数 + 故障审计。
    {
        let mut runtime = Runtime::new(16, 256, 16);
        let (adapter, _) = ScriptedAdapter::new(
            vec![Err(AdapterError::Timeout), Err(AdapterError::DirtyData)],
            ScriptedAdapter::delivered(),
        );
        runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());
        let first = runtime.pump_adapter();
        let second = runtime.pump_adapter();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "percept_adapter_faults",
            vec![
                ("fault1", first.faults == 1),
                ("fault2", second.faults == 1),
                ("counter", counters.percept_faults == 2),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 2),
                (
                    "no_percept_audit",
                    count_kind(&runtime, KIND_ADAPTER_PERCEPT) == 0,
                ),
            ],
        );
    }

    // 4. 内部队列已满：边界拒绝计数，不产生世界事件。
    {
        let mut runtime = Runtime::new(1, 64, 8);
        let (adapter, _) = ScriptedAdapter::new(
            vec![
                Ok(Some(AdapterPercept::environment(0.1, 1, 10))),
                Ok(Some(AdapterPercept::environment(0.1, 2, 20))),
            ],
            ScriptedAdapter::delivered(),
        );
        runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());
        let first = runtime.pump_adapter();
        let second = runtime.pump_adapter();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "percept_boundary_full",
            vec![
                ("first_accepted", first.accepted == 1),
                ("second_rejected", second.boundary_rejections == 1),
                ("counter", counters.boundary_rejections == 1),
                ("accepted_counter", counters.percepts_accepted == 1),
            ],
        );
    }

    // 5. 外部动作未授权：适配器不被调用，内部零变化。
    {
        let mut runtime = runtime_with_sandbox();
        let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), ScriptedAdapter::delivered());
        runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());
        let before = runtime.snapshot();
        let stats_before = runtime.stats();
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.1,
                true,
                ActionPermission::External,
            ))
            .expect("publish");
        let handled = runtime.pump();
        let after = runtime.snapshot();
        let stats_after = runtime.stats();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "action_unauthorized_kind",
            vec![
                ("handled", handled == 1),
                ("adapter_not_called", act_calls.get() == 0),
                ("denied", counters.actions_denied == 1),
                ("not_forwarded", counters.actions_forwarded == 0),
                (
                    "sandbox_untouched",
                    stats_after.sandbox_actions == stats_before.sandbox_actions,
                ),
                ("no_output", after.output_len == 0),
                ("somatic_untouched", after.somatic == before.somatic),
                (
                    "learning_untouched",
                    after.learning_entries == before.learning_entries,
                ),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 1),
            ],
        );
    }

    // 6. 外部动作已授权：转发成功后内部正常提交。
    {
        let mut runtime = runtime_with_sandbox();
        let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), ScriptedAdapter::delivered());
        runtime.attach_world_adapter(
            Box::new(adapter),
            ActionGrant::none().allow(ActionKind::Observe.code()),
        );
        let stats_before = runtime.stats();
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.1,
                true,
                ActionPermission::External,
            ))
            .expect("publish");
        runtime.pump();
        let stats_after = runtime.stats();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "action_authorized_kind",
            vec![
                ("adapter_called", act_calls.get() == 1),
                ("forwarded", counters.actions_forwarded == 1),
                (
                    "sandbox_committed",
                    stats_after.sandbox_actions == stats_before.sandbox_actions + 1,
                ),
                ("output", runtime.snapshot().output_len == 1),
                (
                    "action_audit",
                    count_kind(&runtime, KIND_ADAPTER_ACTION) == 1,
                ),
            ],
        );
    }

    // 7. 高风险不可逆（已授权种类）：可逆性闸拒绝。
    {
        let mut runtime = runtime_with_sandbox();
        let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), ScriptedAdapter::delivered());
        runtime.attach_world_adapter(
            Box::new(adapter),
            ActionGrant::none().allow(ActionKind::Observe.code()),
        );
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.95,
                false,
                ActionPermission::External,
            ))
            .expect("publish");
        runtime.pump();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "action_irreversible_high_risk",
            vec![
                ("adapter_not_called", act_calls.get() == 0),
                ("denied", counters.actions_denied == 1),
                ("no_output", runtime.snapshot().output_len == 0),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 1),
            ],
        );
    }

    // 8. 适配器行动故障：内部零变化。
    {
        let mut runtime = runtime_with_sandbox();
        let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), Err(AdapterError::Refused));
        runtime.attach_world_adapter(
            Box::new(adapter),
            ActionGrant::none().allow(ActionKind::Observe.code()),
        );
        let before = runtime.snapshot();
        let stats_before = runtime.stats();
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.1,
                true,
                ActionPermission::External,
            ))
            .expect("publish");
        runtime.pump();
        let after = runtime.snapshot();
        let stats_after = runtime.stats();
        let counters = runtime.adapter_counters().expect("adapter");
        drill.scenario(
            "action_adapter_fault",
            vec![
                ("adapter_called", act_calls.get() == 1),
                ("fault_counted", counters.action_faults == 1),
                (
                    "sandbox_untouched",
                    stats_after.sandbox_actions == stats_before.sandbox_actions,
                ),
                ("no_output", after.output_len == 0),
                ("somatic_untouched", after.somatic == before.somatic),
                (
                    "learning_untouched",
                    after.learning_entries == before.learning_entries,
                ),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 1),
            ],
        );
    }

    // 9. 伪造外部权限（无适配器）：拒绝。
    {
        let mut runtime = runtime_with_sandbox();
        let stats_before = runtime.stats();
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.1,
                true,
                ActionPermission::External,
            ))
            .expect("publish");
        runtime.pump();
        let stats_after = runtime.stats();
        drill.scenario(
            "forged_external_without_adapter",
            vec![
                ("no_adapter", !runtime.has_world_adapter()),
                (
                    "sandbox_untouched",
                    stats_after.sandbox_actions == stats_before.sandbox_actions,
                ),
                (
                    "failure_counted",
                    stats_after.sandbox_action_failures == stats_before.sandbox_action_failures + 1,
                ),
                ("no_output", runtime.snapshot().output_len == 0),
                ("fault_audit", count_kind(&runtime, KIND_ADAPTER_FAULT) == 1),
            ],
        );
    }

    // 10. 默认路径（无适配器）：行为不变，不产生适配器审计。
    {
        let mut runtime = runtime_with_sandbox();
        let stats_before = runtime.stats();
        runtime
            .publisher()
            .publish(world_action(
                1,
                ActionKind::Observe,
                0.1,
                true,
                ActionPermission::Internal,
            ))
            .expect("publish");
        runtime.pump();
        let stats_after = runtime.stats();
        let permission_bits_clear = runtime
            .audit()
            .iter()
            .filter(|event| event.kind == KIND_WORLD_ACTION)
            .all(|event| event.payload.word(0) >> 32 == 0);
        drill.scenario(
            "default_path_unchanged",
            vec![
                (
                    "sandbox_committed",
                    stats_after.sandbox_actions == stats_before.sandbox_actions + 1,
                ),
                ("output", runtime.snapshot().output_len == 1),
                (
                    "no_fault_audit",
                    count_kind(&runtime, KIND_ADAPTER_FAULT) == 0,
                ),
                (
                    "no_percept_audit",
                    count_kind(&runtime, KIND_ADAPTER_PERCEPT) == 0,
                ),
                (
                    "no_action_audit",
                    count_kind(&runtime, KIND_ADAPTER_ACTION) == 0,
                ),
                ("permission_bits_clear", permission_bits_clear),
            ],
        );
    }

    let all_passed = drill.passed == drill.total;
    println!(
        "ADAPTER_DRILL: passed={all_passed} scenarios={}/{}",
        drill.passed, drill.total
    );
    if !all_passed {
        std::process::exit(1);
    }
}
