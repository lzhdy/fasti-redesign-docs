use crate::action::{ActionCandidate, ActionGate};
use crate::audit::AuditRing;
use crate::endocrine::{
    EndocrineChannel, EndocrineSnapshot, EndocrineState, EndocrineTriggerReport,
};
use crate::event::{Event, Payload};
use crate::motivation::{
    MotivationGoalRequest, MotivationGoalRevision, MotivationOutcomeRequest, MotivationPlanner,
    MotivationProposal, MotivationState,
};
use crate::neural::{NeuralDeliveryReport, NeuralPlane};
use crate::ports::PortError;
use crate::somatic::{SomaticField, SomaticSnapshot, SomaticState};
pub use crate::world_boundary::{WorldAction, WorldInput, WorldOutcome, WorldPort};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeScale {
    L0,
    L1,
    L2,
    L3,
    L4,
    L5,
    L6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortSideEffect {
    ReadOnly,
    RequestChange,
    AppendOnly,
    BoundedEvent,
    ExternalEffect,
    SlowState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortStatus {
    /// 已有真实状态写者、消费者和测试证据。
    Implemented,
    /// 已有部分载体或适配器，语义闭环不完整。
    Partial,
    /// 契约占位/接口位，不进入真实运行路径。
    Placeholder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortContract {
    pub name: &'static str,
    pub version: u16,
    pub owner: &'static str,
    pub inputs: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub time_scale: TimeScale,
    pub side_effects: &'static [PortSideEffect],
    pub failure_semantics: &'static str,
    pub audit_event: &'static str,
    pub status: PortStatus,
}

/// 正本 5.5 端口契约的 M26 基线。占位端口只声明边界，不代表实体模块已完成。
pub fn all_port_contracts() -> &'static [PortContract] {
    &[
        PortContract {
            name: "WorldPort",
            version: 1,
            owner: "WorldBoundary",
            inputs: &["外部感知", "他者行为", "环境事件"],
            outputs: &["世界事件", "动作执行结果"],
            time_scale: TimeScale::L1,
            side_effects: &[PortSideEffect::ExternalEffect, PortSideEffect::BoundedEvent],
            failure_semantics:
                "M27 由 WorldBoundary 校验协议、观察者信封和有界队列；非法载荷在边界拒绝，不写入内部总线。",
            audit_event: "world.event/world.action",
            status: PortStatus::Implemented,
        },
        PortContract {
            name: "SomaticPort",
            version: 1,
            owner: "SomaticState",
            inputs: &["资源遥测", "动作结果", "损伤事件", "恢复事件"],
            outputs: &["内感受快照", "状态变更请求"],
            time_scale: TimeScale::L3,
            side_effects: &[PortSideEffect::ReadOnly, PortSideEffect::RequestChange],
            failure_semantics:
                "M30 能量、完整性、疲劳和睡眠压力均有确定性来源与下游消费者；范围/非有限输入返回 InvalidInput，Thermal 无真实传感器或可验证代理时返回 Unavailable，非权威写者不能直改躯体状态。",
            audit_event: "somatic.changed",
            status: PortStatus::Partial,
        },
        PortContract {
            name: "NeuralPort",
            version: 1,
            owner: "NeuralPlane",
            inputs: &["感知事件", "躯体偏离", "风险事件", "内分泌慢变量"],
            outputs: &["模式广播", "反射动作", "显著性信号"],
            time_scale: TimeScale::L1,
            side_effects: &[PortSideEffect::BoundedEvent],
            failure_semantics:
                "M29 有界订阅邮箱按事件类型隔离；handler 故障或邮箱满只记录 neural fault，不阻断其他订阅者；反射不经高层决策但仍过动作门控。",
            audit_event: "neural.handler_fault/mode/reflex/salience/autonomic",
            status: PortStatus::Implemented,
        },
        PortContract {
            name: "EndocrinePort",
            version: 1,
            owner: "EndocrinePlane",
            inputs: &["世界威胁事件", "WorldBoundary 校验的 Other 信封", "稳态偏离"],
            outputs: &["三通道活动值快照", "慢性基线快照", "触发与推进报告"],
            time_scale: TimeScale::L3,
            side_effects: &[PortSideEffect::SlowState, PortSideEffect::RequestChange],
            failure_semantics:
                "非有限或负强度返回 InvalidInput；外部端口只允许非负 trigger 和时间推进，HPT 内部调节不对外部暴露，EndocrineState 是唯一写者。",
            audit_event: "endocrine.triggered/endocrine.advanced",
            status: PortStatus::Implemented,
        },
        PortContract {
            name: "MemoryPort",
            version: 1,
            owner: "MemoryHistory",
            inputs: &["经历事件", "学习结果", "互动记录"],
            outputs: &["检索结果", "重放事件", "巩固完成事件"],
            time_scale: TimeScale::L4,
            side_effects: &[PortSideEffect::AppendOnly, PortSideEffect::ReadOnly],
            failure_semantics: "复用现有 MemoryStorePort；存储失败隔离为审计事件，不污染热记忆。",
            audit_event: "memory.written/recalled/replayed/consolidated",
            status: PortStatus::Partial,
        },
        PortContract {
            name: "MotivationPort",
            version: 1,
            owner: "Motivation",
            inputs: &["躯体偏离", "记忆", "关系事件", "证据缺口"],
            outputs: &["自我打断候选", "目标变更", "压力释放事件"],
            time_scale: TimeScale::L3,
            side_effects: &[PortSideEffect::RequestChange, PortSideEffect::BoundedEvent],
            failure_semantics:
                "压力、打断和释放有界；目标提议携带四区依据快照，非法 InternalDrive 零依据拒绝；ActionOutcome 只由真实行动反馈触发。",
            audit_event: "motivation.interrupt/pressure.released/goal.proposed/goal.revised",
            status: PortStatus::Implemented,
        },
        PortContract {
            name: "ActionPort",
            version: 1,
            owner: "ActionGate/Sandbox",
            inputs: &["行动候选", "风险", "可逆性", "权限上下文"],
            outputs: &["授权结果", "动作回执"],
            time_scale: TimeScale::L2,
            side_effects: &[
                PortSideEffect::RequestChange,
                PortSideEffect::ExternalEffect,
            ],
            failure_semantics:
                "未授权候选不执行；M26 执行仍由沙箱/运行时负责，端口执行位返回 Unavailable。",
            audit_event: "action.authorization/outcome",
            status: PortStatus::Partial,
        },
        PortContract {
            name: "SelfSocialPort",
            version: 1,
            owner: "BrainRoles",
            inputs: &["经验", "反思", "关系", "矫正事件"],
            outputs: &["自我模型查询", "他者模型查询"],
            time_scale: TimeScale::L5,
            side_effects: &[PortSideEffect::ReadOnly, PortSideEffect::RequestChange],
            failure_semantics: "M26 为无操作内存假实现；自我模型留 M35，他者/关系留 M36。",
            audit_event: "self_social.updated/queried",
            status: PortStatus::Placeholder,
        },
        PortContract {
            name: "ModelPort",
            version: 1,
            owner: "L6ModelPort",
            inputs: &["版本化 owned 只读快照", "逻辑调用预算"],
            outputs: &["结构化候选草稿", "弃权", "立即故障码"],
            time_scale: TimeScale::L6,
            side_effects: &[PortSideEffect::ReadOnly],
            failure_semantics:
                "M40 仅注册进程内占位和脚本测试适配器；候选只进入有界内存队列，超时、不可用和非法响应由逻辑熔断确定性降级，不持有稳定层写句柄。",
            audit_event: "volatile L6 stats only; no stable audit event in M40",
            status: PortStatus::Placeholder,
        },
        PortContract {
            name: "AuditPort",
            version: 1,
            owner: "AuditObserver",
            inputs: &["各模块审计事件"],
            outputs: &["只读查询", "回放", "诊断报告"],
            time_scale: TimeScale::L5,
            side_effects: &[PortSideEffect::AppendOnly, PortSideEffect::ReadOnly],
            failure_semantics: "审计只追加和只读查询，不进入决策链，不写运行时状态。",
            audit_event: "audit.recorded/queried",
            status: PortStatus::Implemented,
        },
    ]
}

#[derive(Debug, Default)]
pub struct InMemoryWorldPort {
    pending: Vec<WorldInput>,
    delivered: u64,
}

impl InMemoryWorldPort {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn queue(&mut self, input: WorldInput) {
        self.pending.push(input);
    }
}

impl WorldPort for InMemoryWorldPort {
    fn perceive(&mut self) -> Result<Option<WorldInput>, PortError> {
        Ok(if self.pending.is_empty() {
            None
        } else {
            Some(self.pending.remove(0))
        })
    }

    fn act(&mut self, _action: WorldAction) -> Result<WorldOutcome, PortError> {
        self.delivered = self.delivered.saturating_add(1);
        Ok(WorldOutcome {
            delivered: true,
            evidence: self.delivered,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralSignal {
    pub source: u16,
    pub kind: u16,
    pub payload: Payload,
}

pub trait NeuralPort {
    fn publish(&mut self, signal: NeuralSignal) -> Result<NeuralDeliveryReport, PortError>;
    fn subscribe(&mut self, kind: u16) -> Result<u32, PortError>;
}

impl NeuralPort for NeuralPlane {
    fn publish(&mut self, signal: NeuralSignal) -> Result<NeuralDeliveryReport, PortError> {
        NeuralPlane::publish(self, signal)
    }

    fn subscribe(&mut self, kind: u16) -> Result<u32, PortError> {
        NeuralPlane::subscribe(self, kind)
    }
}

pub trait SomaticPort {
    fn snapshot(&self) -> SomaticSnapshot;
    fn request_change(&mut self, field: SomaticField, value: f32) -> Result<(), PortError>;
}

impl SomaticPort for SomaticState {
    fn snapshot(&self) -> SomaticSnapshot {
        SomaticState::snapshot(self)
    }

    fn request_change(&mut self, field: SomaticField, value: f32) -> Result<(), PortError> {
        SomaticState::request_change(self, field, value).map_err(|error| match error {
            crate::somatic::SomaticError::UnsupportedField => PortError::Unavailable,
            _ => PortError::InvalidInput,
        })
    }
}

pub trait EndocrinePort {
    fn snapshot(&self) -> EndocrineSnapshot;
    fn trigger(
        &mut self,
        channel: EndocrineChannel,
        intensity: f64,
    ) -> Result<EndocrineTriggerReport, PortError>;
    fn advance(&mut self, ticks: u64);
}

impl EndocrinePort for EndocrineState {
    fn snapshot(&self) -> EndocrineSnapshot {
        EndocrineState::snapshot(self)
    }

    fn trigger(
        &mut self,
        channel: EndocrineChannel,
        intensity: f64,
    ) -> Result<EndocrineTriggerReport, PortError> {
        EndocrineState::trigger(self, channel, intensity).map_err(|_| PortError::InvalidInput)
    }

    fn advance(&mut self, ticks: u64) {
        EndocrineState::advance_ticks(self, ticks);
    }
}

pub trait MotivationPort {
    fn pressure(&self) -> f32;
    fn propose_interrupt(&mut self, urgency: f32) -> Result<bool, PortError>;
    fn release_pressure(&mut self, amount: f32) -> Result<f32, PortError>;

    fn plan_goal(request: MotivationGoalRequest) -> Option<MotivationProposal> {
        MotivationPlanner::plan_goal(request)
    }

    fn revise_goal_from_outcome(request: MotivationOutcomeRequest) -> MotivationGoalRevision {
        MotivationPlanner::revise_goal_from_outcome(request)
    }
}

impl MotivationPort for MotivationState {
    fn pressure(&self) -> f32 {
        MotivationState::pressure(self)
    }

    fn propose_interrupt(&mut self, urgency: f32) -> Result<bool, PortError> {
        MotivationState::propose_interrupt(self, urgency).map_err(|_| PortError::InvalidInput)
    }

    fn release_pressure(&mut self, amount: f32) -> Result<f32, PortError> {
        MotivationState::release_pressure(self, amount).map_err(|_| PortError::InvalidInput)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionOutcome {
    pub executed: bool,
    pub evidence: u64,
}

pub trait ActionPort {
    fn propose(&mut self, candidate: ActionCandidate) -> Result<ActionCandidate, PortError>;
    fn authorize(&self, candidate: &ActionCandidate) -> bool;
    fn execute(&mut self, candidate: &ActionCandidate) -> Result<ActionOutcome, PortError>;
}

impl ActionPort for ActionGate {
    fn propose(&mut self, candidate: ActionCandidate) -> Result<ActionCandidate, PortError> {
        Ok(candidate)
    }

    fn authorize(&self, candidate: &ActionCandidate) -> bool {
        ActionGate::authorize(self, *candidate)
    }

    fn execute(&mut self, _candidate: &ActionCandidate) -> Result<ActionOutcome, PortError> {
        // M26 不把执行语义塞进门控；真实执行仍走沙箱/运行时二次门控。
        Err(PortError::Unavailable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfSocialQuery {
    pub subject: u16,
    pub query: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfSocialSnapshot {
    pub available: bool,
}

pub trait SelfSocialPort {
    fn update(&mut self, query: SelfSocialQuery) -> Result<(), PortError>;
    fn query(&self, query: SelfSocialQuery) -> Result<SelfSocialSnapshot, PortError>;
}

#[derive(Debug, Default)]
pub struct InMemorySelfSocialPort;

impl InMemorySelfSocialPort {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SelfSocialPort for InMemorySelfSocialPort {
    fn update(&mut self, _query: SelfSocialQuery) -> Result<(), PortError> {
        Ok(())
    }

    fn query(&self, _query: SelfSocialQuery) -> Result<SelfSocialSnapshot, PortError> {
        Ok(SelfSocialSnapshot { available: false })
    }
}

pub trait AuditPort {
    fn record(&mut self, event: Event);
    fn query(&self) -> Vec<&Event>;
}

impl AuditPort for AuditRing {
    fn record(&mut self, event: Event) {
        AuditRing::push(self, event);
    }

    fn query(&self) -> Vec<&Event> {
        AuditRing::iter(self).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KIND_WORLD_EVENT, MODULE_BRAIN, MODULE_NEURAL, MODULE_WORLD};

    #[test]
    fn contracts_have_required_fields() {
        for contract in all_port_contracts() {
            assert!(!contract.name.is_empty());
            assert!(contract.version > 0);
            assert!(!contract.owner.is_empty());
            assert!(!contract.inputs.is_empty());
            assert!(!contract.outputs.is_empty());
            assert!(!contract.failure_semantics.is_empty());
            assert!(!contract.audit_event.is_empty());
        }
    }

    #[test]
    fn somatic_port_rejects_invalid_and_reads_snapshot() {
        let mut state = SomaticState::default();
        assert!(SomaticPort::request_change(&mut state, SomaticField::Integrity, 1.2).is_err());
        assert!(SomaticPort::request_change(&mut state, SomaticField::Energy, 80.0).is_ok());
        assert_eq!(state.snapshot().energy, 80.0);
    }

    #[test]
    fn endocrine_port_triggers_and_advances() {
        let mut state = EndocrineState::default();
        let baseline = state.snapshot().hpa;
        let report = EndocrinePort::trigger(&mut state, EndocrineChannel::Hpa, 0.5)
            .expect("valid endocrine trigger");
        assert_eq!(report.channel, EndocrineChannel::Hpa);
        assert_eq!(report.intensity, 0.5);
        assert_eq!(report.before, baseline);
        assert_eq!(report.after, state.snapshot().hpa);
        assert!(report.after > baseline);
        assert!(report.baseline_after > report.baseline_before);
        assert_eq!(
            EndocrinePort::trigger(&mut state, EndocrineChannel::Hpa, -0.1),
            Err(PortError::InvalidInput)
        );

        let peak = state.snapshot().hpa;
        EndocrinePort::advance(&mut state, 10);
        let recovered = state.snapshot().hpa;
        assert!(recovered < peak);
        assert!(recovered > baseline);
    }

    #[test]
    fn motivation_port_is_bounded() {
        let mut state = MotivationState::default();
        assert!(!MotivationPort::propose_interrupt(&mut state, 0.2).unwrap());
        assert!(MotivationPort::propose_interrupt(&mut state, 0.9).unwrap());
        state.add_pressure(0.6).unwrap();
        assert_eq!(
            MotivationPort::release_pressure(&mut state, 0.2).unwrap(),
            0.2
        );
        assert!((state.pressure() - 0.4).abs() < f32::EPSILON);

        let proposal = <MotivationState as MotivationPort>::plan_goal(MotivationGoalRequest {
            now_ns: 0,
            resource_bp: 1_000,
            threat_bp: 0,
            uncertainty_bp: 0,
            maintenance_bp: 0,
            idle_sequence: 0,
        })
        .unwrap();
        assert_eq!(
            proposal.draft.origin,
            crate::goal::GoalOrigin::InternalDrive
        );
        assert_ne!(proposal.draft.evidence, 0);
    }

    #[test]
    fn audit_port_query_is_read_only_view() {
        let mut audit = AuditRing::new(4);
        let event = Event::new(
            1,
            0,
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::default(),
        );
        AuditPort::record(&mut audit, event);
        let queried = AuditPort::query(&audit);
        assert_eq!(queried.len(), 1);
        assert_eq!(queried[0].id, 1);
    }

    #[test]
    fn action_gate_authorizes_but_execution_is_unavailable_in_m26() {
        let mut gate = ActionGate;
        let safe = ActionCandidate::new(1, "observe", 0.3, false);
        let risky = ActionCandidate::new(2, "irreversible", 0.95, false);
        assert!(ActionPort::authorize(&gate, &safe));
        assert!(!ActionPort::authorize(&gate, &risky));
        assert!(ActionPort::execute(&mut gate, &safe).is_err());
    }

    #[test]
    fn placeholder_ports_do_not_expose_real_semantics() {
        let mut world = InMemoryWorldPort::new();
        world.queue(WorldInput {
            source: MODULE_WORLD,
            kind: KIND_WORLD_EVENT,
            payload: Payload::default(),
        });
        assert!(WorldPort::perceive(&mut world).unwrap().is_some());

        let mut neural = NeuralPlane::new();
        assert_eq!(
            NeuralPort::subscribe(&mut neural, KIND_WORLD_EVENT).unwrap(),
            1
        );
        let report = NeuralPort::publish(
            &mut neural,
            NeuralSignal {
                source: MODULE_WORLD,
                kind: KIND_WORLD_EVENT,
                payload: Payload::default(),
            },
        )
        .unwrap();
        assert_eq!(report.delivered_count(), 1);
        assert_eq!(neural.snapshot().signals_published, 1);

        let social = InMemorySelfSocialPort::new();
        let snapshot = SelfSocialPort::query(
            &social,
            SelfSocialQuery {
                subject: MODULE_BRAIN,
                query: 1,
            },
        )
        .unwrap();
        assert!(!snapshot.available);
    }
}
