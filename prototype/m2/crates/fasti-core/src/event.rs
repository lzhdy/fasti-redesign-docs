use std::fmt;

pub const MODULE_WORLD: u16 = 1;
pub const MODULE_NEURAL: u16 = 2;
pub const MODULE_BRAIN: u16 = 3;
pub const MODULE_SOMATIC: u16 = 4;
pub const MODULE_ENDOCRINE: u16 = 5;
pub const MODULE_MEMORY: u16 = 6;
pub const MODULE_MOTIVATION: u16 = 7;
pub const MODULE_ACTION: u16 = 8;
pub const MODULE_AUDIT: u16 = 9;
pub const MODULE_GOAL: u16 = 10;
pub const MODULE_ATTENTION: u16 = 11;
pub const MODULE_DECISION: u16 = 12;
pub const MODULE_SANDBOX: u16 = 13;
pub const MODULE_LEARNING: u16 = 14;
pub const MODULE_SELF: u16 = 15;
pub const MODULE_OTHER: u16 = 16;
pub const MODULE_LANGUAGE: u16 = 17;

pub const KIND_WORLD_EVENT: u16 = 1;
pub const KIND_NEURAL_EVENT: u16 = 2;
pub const KIND_SOMATIC_CHANGED: u16 = 3;
pub const KIND_ENDOCRINE_TRIGGERED: u16 = 4;
pub const KIND_MEMORY_WRITTEN: u16 = 5;
pub const KIND_MOTIVATION_INTERRUPT: u16 = 6;
pub const KIND_ACTION_AUTHORIZATION: u16 = 7;
pub const KIND_WORLD_ACTION: u16 = 8;
pub const KIND_AUDIT_FAULT: u16 = 9;
pub const KIND_MEMORY_RECALLED: u16 = 10;
pub const KIND_MEMORY_REPLAYED: u16 = 11;
pub const KIND_MEMORY_RESTORED: u16 = 12;
pub const KIND_MEMORY_CONSOLIDATED: u16 = 13;
pub const KIND_GOAL_PROPOSED: u16 = 14;
pub const KIND_GOAL_TRANSITION: u16 = 15;
pub const KIND_DRIVE_CHANGED: u16 = 16;
pub const KIND_GOAL_RESTORED: u16 = 17;
pub const KIND_ATTENTION_DECISION: u16 = 18;
pub const KIND_PROGRESS_WITNESS: u16 = 19;
pub const KIND_ATTENTION_SLEEP: u16 = 20;
pub const KIND_DECISION_MADE: u16 = 21;
pub const KIND_VALUE_CONFLICT: u16 = 22;
pub const KIND_DECISION_DENIED: u16 = 23;
pub const KIND_PLAN_TRUNCATED: u16 = 24;
pub const KIND_EXPLORATION: u16 = 25;
pub const KIND_CLARIFICATION_REQUESTED: u16 = 26;
pub const KIND_COMMITMENT_SWITCH: u16 = 27;
pub const KIND_PLAN_SELECTED: u16 = 28;
pub const KIND_PLAN_STEP: u16 = 29;
pub const KIND_ACTION_OUTCOME: u16 = 30;
pub const KIND_LEARNING_UPDATED: u16 = 31;
pub const KIND_SANDBOX_EVENT: u16 = 32;
pub const KIND_MOTIVATION_PRESSURE_RELEASED: u16 = 33;
pub const KIND_NEURAL_HANDLER_FAULT: u16 = 34;
pub const KIND_NEURAL_MODE_BROADCAST: u16 = 35;
pub const KIND_NEURAL_REFLEX: u16 = 36;
pub const KIND_NEURAL_SALIENCE: u16 = 37;
pub const KIND_NEURAL_AUTONOMIC_CHANGED: u16 = 38;
pub const KIND_ENDOCRINE_ADVANCED: u16 = 39;
pub const KIND_MEMORY_EVIDENCE_RECALLED: u16 = 40;
pub const KIND_MEMORY_RELATION_RECALLED: u16 = 41;
pub const KIND_SELF_MODEL_UPDATED: u16 = 42;
pub const KIND_SELF_MODEL_QUERIED: u16 = 43;
pub const KIND_OTHER_MODEL_UPDATED: u16 = 44;
pub const KIND_OTHER_MODEL_QUERIED: u16 = 45;
pub const KIND_SELF_MIRROR_UPDATED: u16 = 46;
pub const KIND_SELF_MIRROR_QUERIED: u16 = 47;
pub const KIND_LANGUAGE_CONTROL_DISPOSITION: u16 = 48;
pub const KIND_MEMORY_PROMOTION_DISPOSITION: u16 = 49;
pub const KIND_LEARNING_CANDIDATE_DISPOSITION: u16 = 50;
/// M46 外部适配器感知帧通过校验并注入内部队列（payload 含外部观测时间戳）。
pub const KIND_ADAPTER_PERCEPT: u16 = 51;
/// M46 外部适配器故障或边界拒绝（感知与行动两个方向共用）。
pub const KIND_ADAPTER_FAULT: u16 = 52;
/// M46 外部动作通过三闸并转发给适配器。
pub const KIND_ADAPTER_ACTION: u16 = 53;
/// M48.2 进程外候选被提升时的双指纹证据（envelope_id / request_id /
/// 签发快照指纹 / 提升时刻状态指纹）。只在进程外路径产生。
pub const KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT: u16 = 54;
/// M48.3 进程外候选的处置事件（载荷与 `KIND_MEMORY_PROMOTION_DISPOSITION`
/// 完全一致：envelope_id / disposition / reason / target_id）。与 49 的唯一
/// 区别是来源：出站信封一律发 55，同步信封一律发 49。
pub const KIND_OUTBOUND_PROMOTION_DISPOSITION: u16 = 55;

/// M48.3 双轨确定性门禁：这条审计事件是否由进程外（out-of-process）通道派生。
///
/// 封闭集合，只有两个种类：双指纹证据（54）与出站处置（55）。稳定侧的
/// 确定性链可以据此把出站派生事件整体排除，而不需要猜来源。
pub const fn is_outbound_derived_audit_kind(kind: u16) -> bool {
    kind == KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT || kind == KIND_OUTBOUND_PROMOTION_DISPOSITION
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Payload(pub [u64; 4]);

impl Payload {
    pub const fn new(a: u64, b: u64, c: u64, d: u64) -> Self {
        Self([a, b, c, d])
    }

    pub const fn word(&self, index: usize) -> u64 {
        self.0[index]
    }

    pub fn f64_at(&self, index: usize) -> f64 {
        f64::from_bits(self.0[index])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: u32,
    pub time_ns: u64,
    pub source: u16,
    pub target: u16,
    pub kind: u16,
    pub payload: Payload,
    pub parents: [u32; 2],
    pub parent_len: u8,
}

impl Event {
    pub const fn new(
        id: u32,
        time_ns: u64,
        source: u16,
        target: u16,
        kind: u16,
        payload: Payload,
    ) -> Self {
        Self {
            id,
            time_ns,
            source,
            target,
            kind,
            payload,
            parents: [0; 2],
            parent_len: 0,
        }
    }

    pub const fn with_parent(mut self, parent: u32) -> Self {
        if self.parent_len < 2 {
            self.parents[self.parent_len as usize] = parent;
            self.parent_len += 1;
        }
        self
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Event(id={}, t={}ns, {}->{}, kind={})",
            self.id, self.time_ns, self.source, self.target, self.kind
        )
    }
}
