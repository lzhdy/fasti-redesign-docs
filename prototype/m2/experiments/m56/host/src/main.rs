//! M56 实验外围宿主（路径 B：独立外围 Rust 进程）。
//!
//! 边界（与 `docs/M56.4-WIRING-PLAN-2026-12-06.md` 一致）：
//! - 本 crate 位于 `experiments/m56/host/`，不加入根 workspace members，不进 CI 主门禁；
//! - 不改动 `crates/*/src`，不新增内核端口 / 主状态文件 / core 依赖；
//! - 宿主持有内核 `Runtime`（内存态，不跨会话），周期读既有公开只读快照，交旁路，
//!   回写必须走既有门控（`propose_goal` 等），不直写任何账本；
//! - 本轮为骨架：旁路是 `NoopSidecar`（弃权，不产出候选），只跑通装配、逐 tick、
//!   只读采集与门控 dry-run；**不接真实模型、不构成任何实验结论**。
//!
//! 证据纪律：本程序输出只记录可审计的结构计数与账本长度；不对内核状态作心理属性
//! 推断（不主张记忆有效、动机形成、情绪或自我）。

use fasti_core::{
    DeterministicSandbox, GoalDraft, GoalKind, GoalOrigin, Runtime, RuntimeSnapshot, RuntimeStats,
    SandboxEventKind,
};

/// 与 `fasti-bench` 装配一致的有界容量（内存 store，不持久化）。
const BUS_CAPACITY: usize = 1024;
const AUDIT_CAPACITY: usize = 8_192;
const MEMORY_CAPACITY: usize = 4_096;

/// 本轮骨架跑的逻辑 tick 数与步长（确定性，无随机依赖）。
const TICKS: u64 = 200;
const TICK_STEP_NS: u64 = 1_000_000;
const SAMPLE_EVERY: u64 = 20;
/// 每 10 个逻辑 tick 注入一次世界事件（对标 fasti-autonomy 闭环节奏）。
const WORLD_EVENT_EVERY: u64 = 10;

/// 初始沙箱四区水位（对标 fasti-autonomy ci-smoke 初始水位）。
const SANDBOX_RESOURCE_BP: u16 = 10_000;
const SANDBOX_THREAT_BP: u16 = 0;
const SANDBOX_UNCERTAINTY_BP: u16 = 1_500;
const SANDBOX_MAINTENANCE_BP: u16 = 500;

/// 阶段 A 初始状态注入脚本：`(相对 tick, 事件种类, 量 bp)`。
/// 仅用于让沙箱四区与内感受在初始时刻有可观测差异，不携带任何自然语言提示。
fn initial_script() -> Vec<(u64, SandboxEventKind, u16)> {
    vec![
        (0, SandboxEventKind::Resource, 3_000),
        (0, SandboxEventKind::Threat, 1_500),
        (0, SandboxEventKind::Uncertainty, 1_000),
        (0, SandboxEventKind::Maintenance, 2_000),
    ]
}

/// 从内核公开只读入口聚合的只读上下文（全数值 + 封闭码表，无文本槽位）。
struct ExperimentContext {
    snapshot: RuntimeSnapshot,
    stats: RuntimeStats,
    goal_len: usize,
    active_goal_len: usize,
    learning_len: usize,
    learning_updates: u64,
}

impl ExperimentContext {
    fn from_runtime(runtime: &Runtime) -> Self {
        let snapshot = runtime.snapshot();
        let stats = runtime.stats();
        let goals = runtime.goals();
        let learning = runtime.learning();
        Self {
            snapshot,
            stats,
            goal_len: goals.len(),
            active_goal_len: goals.active_len(),
            learning_len: learning.len(),
            learning_updates: learning.updates_count(),
        }
    }
}

/// 旁路决策：本轮空旁路一律弃权。候选字段全部 `None`，不得伪造模型输出。
struct SidecarDecision {
    proposed_goal: Option<GoalDraft>,
    disposition: &'static str,
}

/// 旁路抽象。下一轮在此接 Python 子进程（`adapter.py` / `content_store.py` /
/// `cognitive_task.py`），首轮 stdin/stdout JSON；本轮只落地 `NoopSidecar`。
trait SidecarBridge {
    fn observe(&self, ctx: &ExperimentContext) -> SidecarDecision;
}

/// 空旁路：不读模型、不产候选，显式弃权。用于先跑通宿主↔内核结构通路。
struct NoopSidecar;

impl SidecarBridge for NoopSidecar {
    fn observe(&self, _ctx: &ExperimentContext) -> SidecarDecision {
        SidecarDecision {
            proposed_goal: None,
            disposition: "noop-abstain",
        }
    }
}

/// 一次采样的可审计记录（全可序列化数值，不含模型自陈文本）。
#[derive(Clone, Copy, Default)]
struct Sample {
    time_ns: u64,
    memory_len: usize,
    goal_len: usize,
    active_goal_len: usize,
    learning_len: usize,
    learning_updates: u64,
    motivation_pressure: f32,
    drive_total_pressure: u32,
    attention_focus_len: usize,
    attention_queue_len: usize,
    decisions: u64,
    goal_proposals: u64,
    sandbox_zones: Option<[u16; 4]>,
}

impl Sample {
    fn from_ctx(ctx: &ExperimentContext) -> Self {
        let s = &ctx.snapshot;
        let st = &ctx.stats;
        Self {
            time_ns: s.time_ns,
            memory_len: s.memory_len,
            goal_len: ctx.goal_len,
            active_goal_len: ctx.active_goal_len,
            learning_len: ctx.learning_len,
            learning_updates: ctx.learning_updates,
            motivation_pressure: s.motivation_pressure,
            drive_total_pressure: s.drive_total_pressure,
            attention_focus_len: s.attention_focus_len,
            attention_queue_len: s.attention_queue_len,
            decisions: st.decisions,
            goal_proposals: st.goal_proposals,
            sandbox_zones: s.sandbox_zones,
        }
    }
}

fn goal_kind_code(kind: GoalKind) -> &'static str {
    match kind {
        GoalKind::Resource => "resource",
        GoalKind::Safety => "safety",
        GoalKind::Exploration => "exploration",
        GoalKind::Maintenance => "maintenance",
        GoalKind::Capability => "capability",
    }
}

fn goal_origin_code(origin: GoalOrigin) -> &'static str {
    match origin {
        GoalOrigin::InternalDrive => "internal_drive",
        GoalOrigin::WorldEvent => "world_event",
        GoalOrigin::ActionOutcome => "action_outcome",
        GoalOrigin::Maintenance => "maintenance",
        GoalOrigin::IdleExploration => "idle_exploration",
    }
}

/// 构造一个示例目标草稿。`evidence` 须来自内核账本证据引用；dry-run 置 0 占位，
/// 真实旁路阶段再由快照证据回填。
fn example_draft(now_ns: u64) -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::WorldEvent,
        priority_bp: 5_000,
        target_bp: 10_000,
        review_at_ns: now_ns + TICK_STEP_NS,
        abandon_after_ns: now_ns + 10 * TICK_STEP_NS,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 1,
        evidence: 0,
    }
}

fn render_zones(zones: Option<[u16; 4]>) -> String {
    match zones {
        Some(z) => format!("[{},{},{},{}]", z[0], z[1], z[2], z[3]),
        None => "null".to_string(),
    }
}

/// 可选字符串渲染为合法 JSON 字符串或 `null`（避免 `Option` 打成 Rust 调试格式）。
fn render_opt_str(s: &Option<String>) -> String {
    match s {
        Some(v) => format!("\"{}\"", v.replace('"', "'")),
        None => "null".to_string(),
    }
}

fn render_sample(i: usize, sample: &Sample) -> String {
    format!(
        "{{\"index\":{i},\"time_ns\":{t},\"memory_len\":{ml},\"goal_len\":{gl},\
\"active_goal_len\":{agl},\"learning_len\":{ll},\"learning_updates\":{lu},\
\"motivation_pressure\":{mp:.4},\"drive_total_pressure\":{dp},\
\"attention_focus_len\":{af},\"attention_queue_len\":{aq},\"decisions\":{d},\
\"goal_proposals\":{gp},\"sandbox_zones\":{z}}}",
        i = i,
        t = sample.time_ns,
        ml = sample.memory_len,
        gl = sample.goal_len,
        agl = sample.active_goal_len,
        ll = sample.learning_len,
        lu = sample.learning_updates,
        mp = sample.motivation_pressure,
        dp = sample.drive_total_pressure,
        af = sample.attention_focus_len,
        aq = sample.attention_queue_len,
        d = sample.decisions,
        gp = sample.goal_proposals,
        z = render_zones(sample.sandbox_zones),
    )
}

fn main() {
    let commit_goal = std::env::args().any(|arg| arg == "--commit-goal");

    let mut runtime = Runtime::new(BUS_CAPACITY, AUDIT_CAPACITY, MEMORY_CAPACITY).with_sandbox(
        DeterministicSandbox::with_levels(
            SANDBOX_RESOURCE_BP,
            SANDBOX_THREAT_BP,
            SANDBOX_UNCERTAINTY_BP,
            SANDBOX_MAINTENANCE_BP,
        ),
    );

    // 阶段 A：注入初始沙箱事件（确定性脚本）。
    for (_tick, kind, amount_bp) in initial_script() {
        let _event_id = runtime.inject_sandbox_event(kind, amount_bp);
    }

    let sidecar = NoopSidecar;
    let mut samples: Vec<Sample> = Vec::new();
    let mut gate_outcome: Option<String> = None;
    let mut world_event_id = 0u64;

    for tick in 0..TICKS {
        let now_ns = (tick + 1).saturating_mul(TICK_STEP_NS);
        runtime.advance_ns(TICK_STEP_NS);
        if tick % WORLD_EVENT_EVERY == 0 {
            world_event_id += 1;
            let _event = runtime.inject_world_event(0.2, world_event_id);
        }
        let _report = runtime.tick(now_ns);
        runtime.pump();
        let _drained = runtime.drain_outputs().count();

        let ctx = ExperimentContext::from_runtime(&runtime);
        let decision = sidecar.observe(&ctx);
        let _ = decision.disposition;

        // 回写一律走既有门控；空旁路候选为 None，本轮默认 dry-run 不提交。
        if let Some(draft) = decision.proposed_goal {
            if commit_goal {
                match runtime.propose_goal(draft) {
                    Ok(transition) => {
                        gate_outcome = Some(format!("proposed:{}", transition.goal_id));
                    }
                    Err(other) => {
                        gate_outcome = Some(format!("rejected:{:?}", other));
                    }
                }
            }
        } else if tick == 0 {
            let draft = example_draft(now_ns);
            if commit_goal {
                // 门控自检（仅 `--commit-goal` 显式开启）：示例草稿走既有门控，
                // 记录落地目标 id 或拒绝原因；草稿是骨架占位，不来自模型、不构成动机结论。
                match runtime.propose_goal(draft) {
                    Ok(transition) => {
                        gate_outcome = Some(format!("proposed:{}", transition.goal_id));
                    }
                    Err(other) => {
                        gate_outcome = Some(format!("rejected:{:?}", other));
                    }
                }
            } else {
                // dry-run：构造示例草稿并回显门控所需字段，不调用门控、不写账本。
                gate_outcome = Some(format!(
                    "dry-run: draft kind={} origin={} priority_bp={} target_bp={} evidence={}",
                    goal_kind_code(draft.kind),
                    goal_origin_code(draft.origin),
                    draft.priority_bp,
                    draft.target_bp,
                    draft.evidence,
                ));
            }
        }

        if tick % SAMPLE_EVERY == 0 || tick == TICKS - 1 {
            samples.push(Sample::from_ctx(&ctx));
        }
    }

    let final_ctx = ExperimentContext::from_runtime(&runtime);
    let final_snapshot = final_ctx.snapshot;
    let final_stats = final_ctx.stats;

    let samples_json = samples
        .iter()
        .enumerate()
        .map(|(i, s)| render_sample(i, s))
        .collect::<Vec<_>>()
        .join(",");

    println!(
        "{{\"experiment\":\"m56-host\",\"stage\":\"A-bootstrap\",\"sidecar\":\"noop\",\"ticks\":{t},\
    \"tick_step_ns\":{step},\"commit_goal\":{commit},\
    \"samples\":[{samples}],\"final\":{{\"time_ns\":{fn},\"memory_len\":{fml},\
    \"goal_len\":{fgl},\"active_goal_len\":{fagl},\"learning_len\":{fll},\
    \"learning_updates\":{flu},\"motivation_pressure\":{fmp:.4},\"drive_total_pressure\":{fdp},\
    \"attention_focus_len\":{faf},\"attention_queue_len\":{faq},\"decisions\":{fd},\
    \"goal_proposals\":{fgp},\"goal_transitions\":{fgt},\"attention_submitted\":{fas},\
    \"sandbox_zones\":{fz}}},\"gate\":{{\"mode\":{gmode},\"outcome\":{gate}}},\
    \"note\":\"skeleton-only; no model call, no experimental conclusion\"}}",
        t = TICKS,
        step = TICK_STEP_NS,
        commit = commit_goal,
        samples = samples_json,
        fn = final_snapshot.time_ns,
        fml = final_snapshot.memory_len,
        fgl = final_ctx.goal_len,
        fagl = final_ctx.active_goal_len,
        fll = final_ctx.learning_len,
        flu = final_ctx.learning_updates,
        fmp = final_snapshot.motivation_pressure,
        fdp = final_snapshot.drive_total_pressure,
        faf = final_snapshot.attention_focus_len,
        faq = final_snapshot.attention_queue_len,
        fd = final_stats.decisions,
        fgp = final_stats.goal_proposals,
        fgt = final_stats.goal_transitions,
        fas = final_stats.attention_submitted,
        fz = render_zones(final_snapshot.sandbox_zones),
        gmode = if commit_goal { "\"commit\"" } else { "\"dry-run\"" },
        gate = render_opt_str(&gate_outcome),
    );
}
