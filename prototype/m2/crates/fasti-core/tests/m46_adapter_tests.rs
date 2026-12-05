//! M46 外部适配器验收：动作三闸可归因、适配器失败不污染内部状态、
//! 外部时间戳只进审计、生理值纪律、伪造外部权限被拒、无适配器行为不变。

use std::cell::Cell;
use std::rc::Rc;

use fasti_core::{
    encode_action_permission, ActionGrant, ActionKind, ActionPermission, AdapterError,
    AdapterPercept, AdapterReceipt, DeterministicSandbox, Event, Payload, PortError, Runtime,
    SomaticField, SomaticPort, SomaticState, WorldAdapter, KIND_ADAPTER_ACTION, KIND_ADAPTER_FAULT,
    KIND_ADAPTER_PERCEPT, KIND_WORLD_ACTION, MODULE_ACTION, MODULE_WORLD,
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

fn runtime_with_sandbox() -> Runtime {
    Runtime::new(16, 256, 16).with_sandbox(DeterministicSandbox::new())
}

/// 构造一个世界动作事件。`permission` 决定 `word(0)` 高位是否携带权限码。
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

fn adapter_fault_events(runtime: &Runtime) -> Vec<&Event> {
    runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_ADAPTER_FAULT)
        .collect()
}

#[test]
fn unauthorized_external_action_never_reaches_adapter_or_internal_state() {
    let mut runtime = runtime_with_sandbox();
    let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), ScriptedAdapter::delivered());
    // 不授予任何外部效果。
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
    assert_eq!(runtime.pump(), 1);

    // 适配器一次都没被调用。
    assert_eq!(act_calls.get(), 0);
    let counters = runtime.adapter_counters().expect("adapter attached");
    assert_eq!(counters.actions_denied, 1);
    assert_eq!(counters.actions_forwarded, 0);

    // 内部零变化：不跑沙箱、不写学习、不出世界输出。
    let after = runtime.snapshot();
    let stats_after = runtime.stats();
    assert_eq!(stats_after.sandbox_actions, stats_before.sandbox_actions);
    assert_eq!(stats_after.learning_updates, stats_before.learning_updates);
    assert_eq!(after.sandbox_zones, before.sandbox_zones);
    assert_eq!(after.somatic, before.somatic);
    assert_eq!(after.memory_len, before.memory_len);
    assert_eq!(after.goal_len, before.goal_len);
    assert_eq!(after.learning_entries, before.learning_entries);
    assert_eq!(after.output_len, 0);
    assert_eq!(
        stats_after.sandbox_action_failures,
        stats_before.sandbox_action_failures + 1
    );

    // 拒绝可归因：行动方向 + 三闸拒绝（权限）。
    let faults = adapter_fault_events(&runtime);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].payload.word(0), 2);
    assert_eq!(faults[0].payload.word(1), 2);
}

#[test]
fn granted_external_action_forwards_then_commits_internally() {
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
    assert_eq!(runtime.pump(), 1);

    assert_eq!(act_calls.get(), 1);
    let counters = runtime.adapter_counters().expect("adapter attached");
    assert_eq!(counters.actions_forwarded, 1);
    assert_eq!(counters.actions_denied, 0);

    // 外部成功后内部正常提交。
    let stats_after = runtime.stats();
    assert_eq!(
        stats_after.sandbox_actions,
        stats_before.sandbox_actions + 1
    );
    assert_eq!(runtime.snapshot().output_len, 1);
    assert!(runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_ADAPTER_ACTION));
    assert!(adapter_fault_events(&runtime).is_empty());
}

#[test]
fn grant_mask_limits_which_kinds_reach_the_adapter() {
    let mut runtime = runtime_with_sandbox();
    let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), ScriptedAdapter::delivered());
    runtime.attach_world_adapter(
        Box::new(adapter),
        ActionGrant::none().allow(ActionKind::Observe.code()),
    );

    // 未授权种类：权限闸拒绝，适配器不被调用。
    runtime
        .publisher()
        .publish(world_action(
            1,
            ActionKind::Maintain,
            0.1,
            true,
            ActionPermission::External,
        ))
        .expect("publish");
    assert_eq!(runtime.pump(), 1);
    assert_eq!(act_calls.get(), 0);
    assert_eq!(runtime.snapshot().output_len, 0);

    // 高风险不可逆（已授权种类）：可逆性闸拒绝，适配器仍不被调用。
    runtime
        .publisher()
        .publish(world_action(
            2,
            ActionKind::Observe,
            0.95,
            false,
            ActionPermission::External,
        ))
        .expect("publish");
    assert_eq!(runtime.pump(), 1);
    assert_eq!(act_calls.get(), 0);
    assert_eq!(runtime.snapshot().output_len, 0);

    let counters = runtime.adapter_counters().expect("adapter attached");
    assert_eq!(counters.actions_denied, 2);
    assert_eq!(counters.actions_forwarded, 0);
    let faults = adapter_fault_events(&runtime);
    assert_eq!(faults.len(), 2);
    // 第一条是权限拒绝（细分码 1），第二条是三闸的可逆性拒绝（细分码 3）。
    assert_eq!(faults[0].payload.word(2) >> 32, 1);
    assert_eq!(faults[1].payload.word(2) >> 32, 3);
}

#[test]
fn adapter_action_faults_leave_internal_state_untouched() {
    for error in [
        AdapterError::Timeout,
        AdapterError::Unavailable,
        AdapterError::DirtyData,
        AdapterError::Refused,
    ] {
        let mut runtime = runtime_with_sandbox();
        let (adapter, act_calls) = ScriptedAdapter::new(Vec::new(), Err(error));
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
        assert_eq!(runtime.pump(), 1);

        assert_eq!(
            act_calls.get(),
            1,
            "adapter must be attempted for {error:?}"
        );
        let counters = runtime.adapter_counters().expect("adapter attached");
        assert_eq!(counters.action_faults, 1);
        assert_eq!(counters.actions_forwarded, 0);

        let after = runtime.snapshot();
        let stats_after = runtime.stats();
        assert_eq!(stats_after.sandbox_actions, stats_before.sandbox_actions);
        assert_eq!(stats_after.learning_updates, stats_before.learning_updates);
        assert_eq!(after.sandbox_zones, before.sandbox_zones);
        assert_eq!(after.somatic, before.somatic);
        assert_eq!(after.memory_len, before.memory_len);
        assert_eq!(after.goal_len, before.goal_len);
        assert_eq!(after.learning_entries, before.learning_entries);
        assert_eq!(after.output_len, 0);

        let faults = adapter_fault_events(&runtime);
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].payload.word(0), 2);
        assert_eq!(faults[0].payload.word(1), 3);
        assert_eq!(faults[0].payload.word(2) >> 32, u64::from(error.code()));
    }
}

#[test]
fn invalid_percepts_and_adapter_faults_never_enter_internal_state() {
    let mut runtime = Runtime::new(16, 256, 16);
    let mut protocol = AdapterPercept::environment(0.2, 1, 10);
    protocol.protocol_version = 99;
    let mut nan_threat = AdapterPercept::environment(0.2, 2, 20);
    nan_threat.threat = f64::NAN;
    let mut zero_observer = AdapterPercept::environment(0.2, 3, 30);
    zero_observer.observer_id = 0;
    let mut bad_role = AdapterPercept::environment(0.2, 4, 40);
    bad_role.observer_role = 42;

    let (adapter, _act_calls) = ScriptedAdapter::new(
        vec![
            Err(AdapterError::Timeout),
            Ok(Some(protocol)),
            Ok(Some(nan_threat)),
            Ok(Some(zero_observer)),
            Ok(Some(bad_role)),
            Ok(Some(AdapterPercept::environment(0.2, 5, 50))),
        ],
        ScriptedAdapter::delivered(),
    );
    runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());

    let before = runtime.snapshot();
    let stats_before = runtime.stats();

    assert_eq!(runtime.pump_adapter().faults, 1);
    for _ in 0..4 {
        let report = runtime.pump_adapter();
        assert_eq!(report.rejected, 1);
        assert_eq!(report.accepted, 0);
    }
    // 唯一合法帧：注入内部队列。
    let accepted = runtime.pump_adapter();
    assert_eq!(accepted.accepted, 1);

    let counters = runtime.adapter_counters().expect("adapter attached");
    assert_eq!(counters.percept_faults, 1);
    assert_eq!(counters.percepts_rejected, 4);
    assert_eq!(counters.percepts_accepted, 1);

    // 只有一帧进入内部：审计里恰好一条适配器感知事件。被拒绝的帧不创建任何
    // 世界输入事件，它们只各写一条故障审计（故障审计本身消耗逻辑时钟 ID），
    // 因此合法帧的世界事件 ID 紧跟在 5 条故障审计之后。
    let fault_events = adapter_fault_events(&runtime);
    assert_eq!(fault_events.len(), 5);
    let percept_events: Vec<&Event> = runtime
        .audit()
        .iter()
        .filter(|event| event.kind == KIND_ADAPTER_PERCEPT)
        .collect();
    assert_eq!(percept_events.len(), 1);
    assert_eq!(
        percept_events[0].payload.word(2),
        fault_events.len() as u64 + 1
    );
    // 审计总量 = 5 条故障 + 1 条感知（世界事件本身在输入队列里，不进审计）；
    // 没有为被拒绝的帧生成任何世界事件。
    assert_eq!(runtime.snapshot().audit_len, 6);

    // 内部账本零变化。
    let after = runtime.snapshot();
    let stats_after = runtime.stats();
    assert_eq!(after.somatic, before.somatic);
    assert_eq!(after.memory_len, before.memory_len);
    assert_eq!(after.goal_len, before.goal_len);
    assert_eq!(after.learning_entries, before.learning_entries);
    assert_eq!(stats_after.learning_updates, stats_before.learning_updates);
    assert_eq!(stats_after.sandbox_actions, stats_before.sandbox_actions);
}

#[test]
fn external_timestamps_stay_in_audit_payload_only() {
    let mut runtime = Runtime::new(16, 256, 16);
    let observed_ns = 987_654_321_u64;
    let (adapter, _act_calls) = ScriptedAdapter::new(
        vec![Ok(Some(AdapterPercept::environment(0.1, 77, observed_ns)))],
        ScriptedAdapter::delivered(),
    );
    runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());

    assert_eq!(runtime.pump_adapter().accepted, 1);

    let percept_event = runtime
        .audit()
        .iter()
        .find(|event| event.kind == KIND_ADAPTER_PERCEPT)
        .expect("adapter percept audit event");
    // 外部时间戳只出现在 payload 里；事件自身时间仍是内部逻辑时钟。
    assert_eq!(percept_event.payload.word(0), observed_ns);
    assert_eq!(percept_event.payload.word(1), 77);
    assert_ne!(percept_event.time_ns, observed_ns);
    assert_eq!(percept_event.time_ns, 0);
}

#[test]
fn physiological_channels_stay_unavailable_and_somatic_is_untouched() {
    // 无真实传感器来源时不得虚构体温、心跳、呼吸：Thermal 通道继续不可用。
    let mut somatic = SomaticState::default();
    assert_eq!(
        SomaticPort::request_change(&mut somatic, SomaticField::Thermal, 36.5),
        Err(PortError::Unavailable)
    );

    let mut runtime = Runtime::new(16, 256, 16);
    let (adapter, _act_calls) = ScriptedAdapter::new(
        vec![
            Ok(Some(AdapterPercept::environment(0.9, 1, 1))),
            Ok(Some(AdapterPercept::environment(0.0, 2, 2))),
        ],
        ScriptedAdapter::delivered(),
    );
    runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());

    let before = runtime.snapshot().somatic;
    assert_eq!(runtime.pump_adapter().accepted, 1);
    assert_eq!(runtime.pump_adapter().accepted, 1);
    let after = runtime.snapshot().somatic;
    assert_eq!(after.energy, before.energy);
    assert_eq!(after.integrity, before.integrity);
    assert_eq!(after.fatigue, before.fatigue);
    assert_eq!(after.sleep_pressure, before.sleep_pressure);
}

#[test]
fn forged_external_permission_is_rejected_without_adapter() {
    let mut runtime = runtime_with_sandbox();
    assert!(!runtime.has_world_adapter());
    assert!(runtime.adapter_counters().is_none());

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
    assert_eq!(runtime.pump(), 1);

    let stats_after = runtime.stats();
    assert_eq!(stats_after.sandbox_actions, stats_before.sandbox_actions);
    assert_eq!(
        stats_after.sandbox_action_failures,
        stats_before.sandbox_action_failures + 1
    );
    assert_eq!(runtime.snapshot().output_len, 0);
    let faults = adapter_fault_events(&runtime);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].payload.word(0), 2);
    // 无适配器：拒绝码 2（声明外部效果但没有适配器）。
    assert_eq!(faults[0].payload.word(1), 2);

    // 非法权限码同样按伪造拒绝。
    let mut forged = world_action(
        2,
        ActionKind::Observe,
        0.1,
        true,
        ActionPermission::Internal,
    );
    forged.payload = Payload::new(2 | (7_u64 << 32), forged.payload.word(1), 0, 0);
    runtime.publisher().publish(forged).expect("publish");
    assert_eq!(runtime.pump(), 1);
    let faults = adapter_fault_events(&runtime);
    assert_eq!(faults.len(), 2);
    assert_eq!(faults[1].payload.word(1), 1);
    assert_eq!(runtime.snapshot().output_len, 0);
}

#[test]
fn default_path_is_unchanged_without_adapter() {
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
    assert_eq!(runtime.pump(), 1);

    let stats_after = runtime.stats();
    assert_eq!(
        stats_after.sandbox_actions,
        stats_before.sandbox_actions + 1
    );
    assert_eq!(runtime.snapshot().output_len, 1);

    // 无适配器：不产生任何适配器审计事件。
    assert!(adapter_fault_events(&runtime).is_empty());
    assert!(!runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_ADAPTER_PERCEPT || event.kind == KIND_ADAPTER_ACTION));

    // 内部动作的 word(0) 不携带权限位。
    for event in runtime.audit().iter() {
        if event.kind == KIND_WORLD_ACTION {
            assert_eq!(event.payload.word(0) >> 32, 0);
        }
    }
}

#[test]
fn boundary_rejection_is_counted_when_internal_queue_is_full() {
    // 总线容量 1：世界输入队列只能放一帧，且本测试不泵总线。
    let mut runtime = Runtime::new(1, 64, 8);
    let (adapter, _act_calls) = ScriptedAdapter::new(
        vec![
            Ok(Some(AdapterPercept::environment(0.1, 1, 10))),
            Ok(Some(AdapterPercept::environment(0.1, 2, 20))),
        ],
        ScriptedAdapter::delivered(),
    );
    runtime.attach_world_adapter(Box::new(adapter), ActionGrant::none());

    // 第一帧占满内部队列。
    assert_eq!(runtime.pump_adapter().accepted, 1);
    // 第二帧被内部边界拒绝：只计数 + 故障审计，不产生世界事件。
    let report = runtime.pump_adapter();
    assert_eq!(report.boundary_rejections, 1);
    assert_eq!(report.accepted, 0);

    let counters = runtime.adapter_counters().expect("adapter attached");
    assert_eq!(counters.boundary_rejections, 1);
    assert_eq!(counters.percepts_accepted, 1);
    assert_eq!(counters.percepts_rejected, 0);

    let faults = adapter_fault_events(&runtime);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].payload.word(0), 1);
    // 内部边界容量拒绝：故障码 101。
    assert_eq!(faults[0].payload.word(1), 101);
}
