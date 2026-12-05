//! M25 autonomy acceptance driver.
//!
//! The driver is deliberately outside `fasti-core`: it scripts world events,
//! proposes goals through the public Runtime API, samples bounded resources,
//! and restarts from the durable stores. It is an acceptance harness, not an
//! L0/L1 runtime component.

pub mod stable_trace;
pub mod status;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use fasti_core::{
    ActionKind, DeterministicSandbox, FileGoalStore, FileLearningStore, FileMemoryStore, GoalDraft,
    GoalKind, GoalOrigin, GoalStatus, GoalTransitionKind, LearningFeedback, LearningLedger,
    MotivationGoalRequest, PortError, Runtime, RuntimeGoalError, RuntimeStats, SandboxEventKind,
    SandboxZoneKind, COMPACT_JOURNAL_LINES, DEFAULT_GOAL_CAPACITY, DEFAULT_LEARNING_CAPACITY,
    KIND_AUDIT_FAULT, KIND_GOAL_PROPOSED, KIND_GOAL_TRANSITION,
};

const NS_PER_MS: u128 = 1_000_000;
const NS_PER_SEC: u128 = 1_000_000_000;
const DEFAULT_LIVENESS_WINDOW_TICKS: u64 = 50;
const DEFAULT_MAX_PROGRESS_GAP_TICKS: u64 = 500;

/// M39.6 资源上界：进程常驻内存（`VmRSS`）上界，单位 KiB。
///
/// 实测（1800 秒 soak = 18 000 tick，release）峰值 4 580 KiB；取 64 MiB ≈ 14 倍余量。
/// 目的是抓住「无界增长」，不是给分配器抖动设门槛。
pub const MAX_RSS_KB: u64 = 64 * 1_024;
/// M39.6 资源上界：三个状态文件字节总和上界。
///
/// 实测（同一 soak）峰值 250 460 字节；取 4 MiB ≈ 16 倍余量，覆盖 journal 顶到压缩阈值
/// 与目标历史满窗（256）同时发生的最坏组合。
pub const MAX_STATE_BYTES: u64 = 4 * 1_024 * 1_024;

#[derive(Clone, Debug)]
pub struct AutonomyConfig {
    pub duration: Duration,
    pub tick_interval: Duration,
    pub restart_interval: Duration,
    pub decision_interval: Duration,
    pub goal_cooldown: Duration,
    pub progress_interval: Duration,
    pub state_dir: PathBuf,
    pub seed: u64,
    pub bus_capacity: usize,
    pub audit_capacity: usize,
    pub memory_capacity: usize,
    pub require_completion: bool,
    pub liveness_window_ticks: u64,
    pub max_allowed_progress_gap_ticks: u64,
}

impl Default for AutonomyConfig {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(1_800),
            tick_interval: Duration::from_millis(100),
            restart_interval: Duration::from_secs(300),
            decision_interval: Duration::from_secs(1),
            goal_cooldown: Duration::from_secs(45),
            progress_interval: Duration::from_secs(60),
            state_dir: PathBuf::from("fasti-autonomy-state"),
            seed: 42,
            bus_capacity: 256,
            audit_capacity: 8_192,
            memory_capacity: 4_096,
            require_completion: true,
            liveness_window_ticks: DEFAULT_LIVENESS_WINDOW_TICKS,
            max_allowed_progress_gap_ticks: DEFAULT_MAX_PROGRESS_GAP_TICKS,
        }
    }
}

impl AutonomyConfig {
    fn tick_ns(&self) -> u64 {
        (self.tick_interval.as_nanos() / NS_PER_MS * NS_PER_MS) as u64
    }

    fn decision_ns(&self) -> u64 {
        (self.decision_interval.as_nanos() / NS_PER_MS * NS_PER_MS) as u64
    }

    fn restart_ticks(&self) -> u64 {
        if self.restart_interval.is_zero() {
            0
        } else {
            (self.restart_interval.as_nanos() / self.tick_interval.as_nanos().max(1)) as u64
        }
    }

    fn goal_cooldown_ns(&self) -> u64 {
        self.goal_cooldown.as_nanos() as u64
    }
}

/// M45.4：只读状态入口使用的状态文件清单。
/// 命名权留在组合根：`status` 模块本身不出现任何 `.fasti` 字面量
/// （M39.5 静态边界要求状态文件只能由组合根命名）。
pub const STATUS_STATE_FILES: [status::StateFileSpec; 3] = [
    status::StateFileSpec {
        name: "memory.fasti",
        header_prefix: "FASTI-MEMORY-V4,",
        legacy_prefix: Some("FASTI-MEMORY-V"),
        row_prefix: None,
    },
    status::StateFileSpec {
        name: "goals.fasti",
        header_prefix: "FASTI-GOALS-V1",
        legacy_prefix: None,
        row_prefix: None,
    },
    status::StateFileSpec {
        name: "learning.fasti",
        header_prefix: "FASTI-LEARNING-V1",
        legacy_prefix: None,
        row_prefix: Some("U,"),
    },
];

/// M45.3：本次运行实际生效的配置快照，供报告与 manifest 直接核对。
/// 不含 `--ticks`（精确 tick 模式由调用方命令行记录）与 bench 的 `--iterations`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutonomyConfigEcho {
    pub state_dir: String,
    pub duration_ms: u64,
    pub tick_ms: u64,
    pub restart_ms: u64,
    pub decision_ms: u64,
    pub goal_cooldown_ms: u64,
    pub progress_ms: u64,
    pub seed: u64,
    pub bus_capacity: usize,
    pub audit_capacity: usize,
    pub memory_capacity: usize,
    pub require_completion: bool,
    pub liveness_window_ticks: u64,
    pub max_allowed_progress_gap_ticks: u64,
}

impl AutonomyConfigEcho {
    pub fn from_config(config: &AutonomyConfig) -> Self {
        Self {
            state_dir: config.state_dir.display().to_string(),
            duration_ms: config.duration.as_millis() as u64,
            tick_ms: config.tick_interval.as_millis() as u64,
            restart_ms: config.restart_interval.as_millis() as u64,
            decision_ms: config.decision_interval.as_millis() as u64,
            goal_cooldown_ms: config.goal_cooldown.as_millis() as u64,
            progress_ms: config.progress_interval.as_millis() as u64,
            seed: config.seed,
            bus_capacity: config.bus_capacity,
            audit_capacity: config.audit_capacity,
            memory_capacity: config.memory_capacity,
            require_completion: config.require_completion,
            liveness_window_ticks: config.liveness_window_ticks,
            max_allowed_progress_gap_ticks: config.max_allowed_progress_gap_ticks,
        }
    }
}

pub(crate) fn json_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutonomyReport {
    pub ticks: u64,
    pub restarts: u64,
    pub logical_duration_ms: u128,
    pub wall_duration_ms: u128,
    pub tick_overruns: u64,
    pub max_tick_us: u128,
    pub world_events: u64,
    pub decisions: u64,
    pub sandbox_actions: u64,
    pub sandbox_action_failures: u64,
    pub learning_updates: u64,
    pub goal_proposals: u64,
    pub goal_transitions: u64,
    pub goal_store_failures: u64,
    pub learning_store_failures: u64,
    pub memory_write_failures: u64,
    pub attention_sleeps: u64,
    pub decision_safety_denied: u64,
    pub audit_faults: u64,
    pub self_model_faults: u64,
    pub other_model_faults: u64,
    pub social_mirror_faults: u64,
    pub last_progress_tick: u64,
    pub max_progress_gap_ticks: u64,
    pub progress_windows: u64,
    pub stalled_windows: u64,
    pub liveness_window_ticks: u64,
    pub max_allowed_progress_gap_ticks: u64,
    pub accepted_goals: usize,
    pub idle_exploration_goals: usize,
    pub internal_drive_goals: usize,
    pub completed_goals: usize,
    pub abandoned_goals: usize,
    pub completed_transitions: u64,
    pub duplicate_completions: u64,
    pub lost_goals: usize,
    pub max_queue_len: usize,
    pub max_output_len: usize,
    pub max_audit_len: usize,
    pub max_goal_len: usize,
    pub max_memory_len: usize,
    pub max_learning_entries: usize,
    pub max_rss_kb: u64,
    pub max_state_bytes: u64,
    /// M39.6：采样到的最大未压缩学习 journal 行数（跨重启取最大）。
    pub max_learning_journal_lines: u64,
    /// M39.6：单会话内最大累计压缩失败次数（计数不跨重启，取各会话最大值）。
    pub max_compaction_failures: u64,
    /// M39.6：任一会话是否触达学习 journal 硬上界（达界即拒绝追加）。
    pub learning_at_hard_bound: bool,
    /// M39.6：报告自描述的资源上界，供 soak 校验与归档 manifest 直接引用。
    pub bound_queue_len: usize,
    pub bound_output_len: usize,
    pub bound_audit_len: usize,
    pub bound_goal_len: usize,
    pub bound_memory_len: usize,
    pub bound_learning_entries: usize,
    pub bound_rss_kb: u64,
    pub bound_state_bytes: u64,
    pub bound_learning_journal_lines: u64,
    pub trace_hash: u64,
    /// M47（A3）：显式小端 FNV-1a 64 的并行审计链摘要，跨平台可比。
    pub trace_hash_v2: u64,
    /// M47（A3）：`trace_hash_v2` 的算法版本号。
    pub trace_hash_version: u32,
    /// M48.4.0：只链稳定侧语义序列（不含 `id` / `time_ns` / `parents` /
    /// `parent_len`）的摘要。它对结构差异不敏感，但**不等于**跨结构完全可重放。
    pub trace_hash_semantic: u64,
    /// M48.4.0：`trace_hash_semantic` 的算法版本号。
    pub trace_hash_semantic_version: u32,
    /// M48.3：只链出站派生审计事件（封闭集合 {54, 55}）的独立摘要。
    pub trace_hash_outbound: u64,
    /// M48.3：`trace_hash_outbound` 的算法版本号。
    pub trace_hash_outbound_version: u32,
    /// M48.3：被排除出主链的出站派生审计事件条数（默认路径恒为 0）。
    pub outbound_audit_events: u64,
    /// M44.3：跨会话关系恢复重建次数（累积）。
    pub other_recovery_rebuilds: u64,
    /// M44.3：最近一次恢复重建出的身份数（快照）。
    pub other_recovery_restored: u64,
    /// M44.3：最近一次恢复因容量上限未恢复的身份数（快照）。
    pub other_recovery_evicted: u64,
    /// M44.3：最近一次恢复按重建判据无效的关系记忆条数（快照）。
    pub other_recovery_invalid_records: u64,
    /// M44.3：最近一次恢复全部 entry 的封闭原因码并集（快照）。
    pub other_recovery_reason_union: u32,
    /// M44.4：身份 scope 重建边界评估次数（累积）。
    pub identity_scope_boundaries: u64,
    /// M44.4：观察到身份 scope 跳变的边界次数（累积）。
    pub identity_scope_jumps: u64,
    /// M44.4：全部边界的封闭原因码并集（累积按位或）。
    pub identity_scope_reason_union: u32,
    pub final_zones: Option<[u16; 4]>,
    pub passed: bool,
    /// M45.3：本次运行实际生效的配置快照。
    pub config: AutonomyConfigEcho,
}

impl AutonomyReport {
    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\"ticks\":{},\"restarts\":{},\"logical_duration_ms\":{},\"wall_duration_ms\":{},",
                "\"tick_overruns\":{},\"max_tick_us\":{},\"world_events\":{},\"decisions\":{},",
                "\"sandbox_actions\":{},\"sandbox_action_failures\":{},\"learning_updates\":{},",
                "\"goal_proposals\":{},\"goal_transitions\":{},\"goal_store_failures\":{},",
                "\"learning_store_failures\":{},\"memory_write_failures\":{},\"attention_sleeps\":{},",
                "\"decision_safety_denied\":{},\"audit_faults\":{},",
                "\"self_model_faults\":{},\"other_model_faults\":{},\"social_mirror_faults\":{},",
                "\"last_progress_tick\":{},\"max_progress_gap_ticks\":{},",
                "\"progress_windows\":{},\"stalled_windows\":{},",
                "\"liveness_window_ticks\":{},\"max_allowed_progress_gap_ticks\":{},",
                "\"accepted_goals\":{},\"idle_exploration_goals\":{},\"internal_drive_goals\":{},",
                "\"completed_goals\":{},\"abandoned_goals\":{},\"completed_transitions\":{},",
                "\"duplicate_completions\":{},\"lost_goals\":{},\"max_queue_len\":{},",
                "\"max_output_len\":{},\"max_audit_len\":{},\"max_goal_len\":{},\"max_memory_len\":{},",
                "\"max_learning_entries\":{},\"max_rss_kb\":{},\"max_state_bytes\":{},",
                "\"max_learning_journal_lines\":{},\"max_compaction_failures\":{},",
                "\"learning_at_hard_bound\":{},",
                "\"bound_queue_len\":{},\"bound_output_len\":{},\"bound_audit_len\":{},",
                "\"bound_goal_len\":{},\"bound_memory_len\":{},\"bound_learning_entries\":{},",
                "\"bound_rss_kb\":{},\"bound_state_bytes\":{},\"bound_learning_journal_lines\":{},",
                "\"trace_hash\":{},\"trace_hash_v2\":{},\"trace_hash_version\":{},",
                "\"trace_hash_outbound\":{},\"trace_hash_outbound_version\":{},\"outbound_audit_events\":{},",
                "\"trace_hash_semantic\":{},\"trace_hash_semantic_version\":{},",
                "\"other_recovery_rebuilds\":{},\"other_recovery_restored\":{},",
                "\"other_recovery_evicted\":{},\"other_recovery_invalid_records\":{},",
                "\"other_recovery_reason_union\":{},",
                "\"identity_scope_boundaries\":{},\"identity_scope_jumps\":{},",
                "\"identity_scope_reason_union\":{},",
                "\"final_zones\":{},\"passed\":{},",
                "\"config\":{{\"state_dir\":\"{}\",\"duration_ms\":{},\"tick_ms\":{},",
                "\"restart_ms\":{},\"decision_ms\":{},\"goal_cooldown_ms\":{},\"progress_ms\":{},",
                "\"seed\":{},\"bus_capacity\":{},\"audit_capacity\":{},\"memory_capacity\":{},",
                "\"require_completion\":{},\"liveness_window_ticks\":{},",
                "\"max_allowed_progress_gap_ticks\":{}}}}}"
            ),
            self.ticks,
            self.restarts,
            self.logical_duration_ms,
            self.wall_duration_ms,
            self.tick_overruns,
            self.max_tick_us,
            self.world_events,
            self.decisions,
            self.sandbox_actions,
            self.sandbox_action_failures,
            self.learning_updates,
            self.goal_proposals,
            self.goal_transitions,
            self.goal_store_failures,
            self.learning_store_failures,
            self.memory_write_failures,
            self.attention_sleeps,
            self.decision_safety_denied,
            self.audit_faults,
            self.self_model_faults,
            self.other_model_faults,
            self.social_mirror_faults,
            self.last_progress_tick,
            self.max_progress_gap_ticks,
            self.progress_windows,
            self.stalled_windows,
            self.liveness_window_ticks,
            self.max_allowed_progress_gap_ticks,
            self.accepted_goals,
            self.idle_exploration_goals,
            self.internal_drive_goals,
            self.completed_goals,
            self.abandoned_goals,
            self.completed_transitions,
            self.duplicate_completions,
            self.lost_goals,
            self.max_queue_len,
            self.max_output_len,
            self.max_audit_len,
            self.max_goal_len,
            self.max_memory_len,
            self.max_learning_entries,
            self.max_rss_kb,
            self.max_state_bytes,
            self.max_learning_journal_lines,
            self.max_compaction_failures,
            self.learning_at_hard_bound,
            self.bound_queue_len,
            self.bound_output_len,
            self.bound_audit_len,
            self.bound_goal_len,
            self.bound_memory_len,
            self.bound_learning_entries,
            self.bound_rss_kb,
            self.bound_state_bytes,
            self.bound_learning_journal_lines,
            self.trace_hash,
            self.trace_hash_v2,
            self.trace_hash_version,
            self.trace_hash_outbound,
            self.trace_hash_outbound_version,
            self.outbound_audit_events,
            self.trace_hash_semantic,
            self.trace_hash_semantic_version,
            self.other_recovery_rebuilds,
            self.other_recovery_restored,
            self.other_recovery_evicted,
            self.other_recovery_invalid_records,
            self.other_recovery_reason_union,
            self.identity_scope_boundaries,
            self.identity_scope_jumps,
            self.identity_scope_reason_union,
            self.final_zones
                .map(|zones| format!("[{},{},{},{}]", zones[0], zones[1], zones[2], zones[3]))
                .unwrap_or_else(|| "null".to_string()),
            self.passed,
            json_escape(&self.config.state_dir),
            self.config.duration_ms,
            self.config.tick_ms,
            self.config.restart_ms,
            self.config.decision_ms,
            self.config.goal_cooldown_ms,
            self.config.progress_ms,
            self.config.seed,
            self.config.bus_capacity,
            self.config.audit_capacity,
            self.config.memory_capacity,
            self.config.require_completion,
            self.config.liveness_window_ticks,
            self.config.max_allowed_progress_gap_ticks,
        )
    }
}

#[derive(Debug)]
pub enum AutonomyError {
    Io(String),
    Port(PortError),
    Goal(String),
    InvalidConfig(&'static str),
}

impl fmt::Display for AutonomyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(f, "autonomy I/O error: {message}"),
            Self::Port(error) => write!(f, "autonomy port error: {error:?}"),
            Self::Goal(message) => write!(f, "autonomy goal error: {message}"),
            Self::InvalidConfig(message) => write!(f, "invalid autonomy config: {message}"),
        }
    }
}

impl Error for AutonomyError {}

impl From<PortError> for AutonomyError {
    fn from(error: PortError) -> Self {
        Self::Port(error)
    }
}

impl From<RuntimeGoalError> for AutonomyError {
    fn from(error: RuntimeGoalError) -> Self {
        Self::Goal(format!("{error:?}"))
    }
}

#[derive(Default)]
struct Totals {
    world_events: u64,
    decisions: u64,
    sandbox_actions: u64,
    sandbox_action_failures: u64,
    learning_updates: u64,
    goal_proposals: u64,
    goal_transitions: u64,
    goal_store_failures: u64,
    learning_store_failures: u64,
    memory_write_failures: u64,
    attention_sleeps: u64,
    decision_safety_denied: u64,
    self_model_faults: u64,
    other_model_faults: u64,
    social_mirror_faults: u64,
    other_recovery_rebuilds: u64,
    other_recovery_restored: u64,
    other_recovery_evicted: u64,
    other_recovery_invalid_records: u64,
    other_recovery_reason_union: u32,
    identity_scope_boundaries: u64,
    identity_scope_jumps: u64,
    identity_scope_reason_union: u32,
}

impl Totals {
    fn absorb(&mut self, stats: RuntimeStats) {
        self.world_events += stats.world_events_injected;
        self.decisions += stats.decisions;
        self.sandbox_actions += stats.sandbox_actions;
        self.sandbox_action_failures += stats.sandbox_action_failures;
        self.learning_updates += stats.learning_updates;
        self.goal_proposals += stats.goal_proposals;
        self.goal_transitions += stats.goal_transitions;
        self.goal_store_failures += stats.goal_store_failures;
        self.learning_store_failures += stats.learning_store_failures;
        self.memory_write_failures += stats.memory_write_failures;
        self.attention_sleeps += stats.attention_sleeps;
        self.decision_safety_denied += stats.decision_safety_denied;
        self.self_model_faults += stats.self_model_faults;
        self.other_model_faults += stats.other_model_faults;
        self.social_mirror_faults += stats.social_mirror_faults;
        // M44.3：重建次数累积；其余四项是「最近一次恢复」快照，最后一个会话覆盖。
        self.other_recovery_rebuilds += stats.other_recovery_rebuilds;
        self.other_recovery_restored = stats.other_recovery_restored;
        self.other_recovery_evicted = stats.other_recovery_evicted;
        self.other_recovery_invalid_records = stats.other_recovery_invalid_records;
        self.other_recovery_reason_union = stats.other_recovery_reason_union;
        // M44.4：边界数与跳变数跨会话累积；原因码并集按位或累积。
        self.identity_scope_boundaries += stats.identity_scope_boundaries;
        self.identity_scope_jumps += stats.identity_scope_jumps;
        self.identity_scope_reason_union |= stats.identity_scope_reason_union;
    }
}

type PersistentRuntime = Runtime<FileMemoryStore, FileGoalStore, FileLearningStore>;

struct Session {
    runtime: PersistentRuntime,
    memory_path: PathBuf,
    goal_path: PathBuf,
    learning_path: PathBuf,
}

impl Session {
    fn new(config: &AutonomyConfig) -> Result<Self, AutonomyError> {
        fs::create_dir_all(&config.state_dir)
            .map_err(|error| AutonomyError::Io(error.to_string()))?;
        let memory_path = config.state_dir.join("memory.fasti");
        let goal_path = config.state_dir.join("goals.fasti");
        let learning_path = config.state_dir.join("learning.fasti");
        let memory_store = FileMemoryStore::new(&memory_path)
            .map_err(|error| AutonomyError::Io(format!("open memory store: {error:?}")))?;
        let goal_store = FileGoalStore::new(&goal_path)
            .map_err(|error| AutonomyError::Io(format!("open goal store: {error:?}")))?;
        let learning_store = FileLearningStore::new(&learning_path)
            .map_err(|error| AutonomyError::Io(format!("open learning store: {error:?}")))?;
        let runtime = Runtime::with_all_stores(
            config.bus_capacity,
            config.audit_capacity,
            config.memory_capacity,
            memory_store,
            goal_store,
            learning_store,
        )
        .with_sandbox(DeterministicSandbox::with_levels(8_000, 0, 1_500, 500));
        let mut session = Self {
            runtime,
            memory_path,
            goal_path,
            learning_path,
        };
        session
            .runtime
            .restore_memory()
            .map_err(|error| AutonomyError::Io(format!("restore memory: {error:?}")))?;
        session
            .runtime
            .restore_goals()
            .map_err(|error| AutonomyError::Io(format!("restore goals: {error:?}")))?;
        session
            .runtime
            .restore_learning()
            .map_err(|error| AutonomyError::Io(format!("restore learning: {error:?}")))?;
        Ok(session)
    }

    fn state_bytes(&self) -> u64 {
        [&self.memory_path, &self.goal_path, &self.learning_path]
            .into_iter()
            .filter_map(|path| fs::metadata(path).ok())
            .map(|metadata| metadata.len())
            .sum()
    }
}

/// M48.3 双轨确定性门禁：这条审计事件应该进哪条链。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AuditChain {
    /// 稳定侧：进 `trace_hash` 与 `trace_hash_v2`。
    Main,
    /// 出站派生：只进 `trace_hash_outbound`。
    Outbound,
}

/// M48.3：按 `fasti_core::is_outbound_derived_audit_kind` 的封闭集合路由。
/// 出站派生事件**永不**进入两条主链；非出站事件**永不**进入出站链。
fn audit_chain_of(kind: u16) -> AuditChain {
    if fasti_core::is_outbound_derived_audit_kind(kind) {
        AuditChain::Outbound
    } else {
        AuditChain::Main
    }
}

/// M48.3 双轨摘要：主链两条（v1 / v2）与出站派生链一条，互不干扰。
///
/// 三条链的字段顺序完全一致（上一轮摘要 + `restarts` + `id` + `time_ns` +
/// `source` + `target` + `kind` + 4×`payload` + `parents` + `parent_len`），
/// 但每条链只链自己的上一轮摘要，也不共享事件集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TraceChains {
    main: u64,
    main_v2: u64,
    /// M48.4.0 结构无关语义链：只链语义字段，不链 `id` / `time_ns` /
    /// `parents` / `parent_len`。
    semantic: u64,
    outbound: u64,
    outbound_events: u64,
}

impl TraceChains {
    /// 三条链的初值都由 `seed` 派生，口径与 M47 的 `trace_hash_v2` 相同。
    fn seeded(seed: u64) -> Self {
        let mut trace = std::collections::hash_map::DefaultHasher::new();
        seed.hash(&mut trace);
        let mut stable = stable_trace::StableTraceHasher::new();
        stable.write_u64(seed);
        let mut outbound = stable_trace::StableTraceHasher::new();
        outbound.write_u64(seed);
        let mut semantic = stable_trace::StableTraceHasher::new();
        semantic.write_u64(seed);
        Self {
            main: trace.finish(),
            main_v2: stable.finish(),
            semantic: semantic.finish(),
            outbound: outbound.finish(),
            outbound_events: 0,
        }
    }

    /// 把一条观察到的审计事件链进**恰好一条**轨道。
    fn absorb(&mut self, restarts: u64, event: &fasti_core::Event) {
        match audit_chain_of(event.kind) {
            AuditChain::Outbound => {
                let mut outbound = stable_trace::StableTraceHasher::new();
                outbound.write_u64(self.outbound);
                outbound.write_u64(restarts);
                outbound.write_u32(event.id);
                outbound.write_u64(event.time_ns);
                outbound.write_u16(event.source);
                outbound.write_u16(event.target);
                outbound.write_u16(event.kind);
                for word in event.payload.0 {
                    outbound.write_u64(word);
                }
                for parent in event.parents {
                    outbound.write_u32(parent);
                }
                outbound.write_u32(u32::from(event.parent_len));
                self.outbound = outbound.finish();
                self.outbound_events = self.outbound_events.saturating_add(1);
            }
            AuditChain::Main => {
                // Chain every observed audit event into the replay digest.
                // Hashing only the latest event would let an earlier
                // divergence go unseen.
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                self.main.hash(&mut hasher);
                restarts.hash(&mut hasher);
                event.id.hash(&mut hasher);
                event.time_ns.hash(&mut hasher);
                event.source.hash(&mut hasher);
                event.target.hash(&mut hasher);
                event.kind.hash(&mut hasher);
                for word in event.payload.0 {
                    word.hash(&mut hasher);
                }
                for parent in event.parents {
                    parent.hash(&mut hasher);
                }
                event.parent_len.hash(&mut hasher);
                self.main = hasher.finish();
                // M47（A3）：并行维护一条显式小端的稳定链，字段顺序与 v1 相同，
                // 但只链自己的上一轮摘要，不与 v1 互相干扰。
                let mut stable = stable_trace::StableTraceHasher::new();
                stable.write_u64(self.main_v2);
                stable.write_u64(restarts);
                stable.write_u32(event.id);
                stable.write_u64(event.time_ns);
                stable.write_u16(event.source);
                stable.write_u16(event.target);
                stable.write_u16(event.kind);
                for word in event.payload.0 {
                    stable.write_u64(word);
                }
                for parent in event.parents {
                    stable.write_u32(parent);
                }
                stable.write_u32(u32::from(event.parent_len));
                self.main_v2 = stable.finish();
                // M48.4.0 语义链：与 v1 / v2 同路由，但刻意不链 `id` /
                // `time_ns` / `parents` / `parent_len`，因此对 id 空间偏移与
                // 到达时刻差异不敏感。载荷仍进链——载荷内嵌的 id 属于语义。
                let mut semantic = stable_trace::StableTraceHasher::new();
                semantic.write_u64(self.semantic);
                semantic.write_u64(restarts);
                semantic.write_u16(event.source);
                semantic.write_u16(event.target);
                semantic.write_u16(event.kind);
                for word in event.payload.0 {
                    semantic.write_u64(word);
                }
                self.semantic = semantic.finish();
            }
        }
    }
}

struct AutonomyDriver {
    config: AutonomyConfig,
    session: Session,
    logical_now_ns: u64,
    ticks: u64,
    restarts: u64,
    totals: Totals,
    chains: TraceChains,
    last_audit_id: u32,
    accepted_goal_ids: BTreeSet<u64>,
    completed_transitions: u64,
    abandoned_transitions: u64,
    audit_faults: u64,
    max_queue_len: usize,
    max_output_len: usize,
    max_audit_len: usize,
    max_goal_len: usize,
    max_memory_len: usize,
    max_learning_entries: usize,
    max_rss_kb: u64,
    max_state_bytes: u64,
    max_learning_journal_lines: u64,
    max_compaction_failures: u64,
    learning_at_hard_bound: bool,
    max_tick_us: u128,
    tick_overruns: u64,
    last_stats: RuntimeStats,
    last_progress_tick: u64,
    max_progress_gap_ticks: u64,
    current_window_progress: u64,
    progress_windows: u64,
    stalled_windows: u64,
    last_goal_at_ns: Option<u64>,
    content_id: u64,
}

impl AutonomyDriver {
    fn new(config: AutonomyConfig) -> Result<Self, AutonomyError> {
        if config.tick_interval.is_zero() {
            return Err(AutonomyError::InvalidConfig("tick interval must be > 0"));
        }
        if config.decision_interval.is_zero() {
            return Err(AutonomyError::InvalidConfig(
                "decision interval must be > 0",
            ));
        }
        if config.liveness_window_ticks == 0 {
            return Err(AutonomyError::InvalidConfig(
                "liveness window ticks must be > 0",
            ));
        }
        if config.max_allowed_progress_gap_ticks == 0 {
            return Err(AutonomyError::InvalidConfig(
                "max allowed progress gap ticks must be > 0",
            ));
        }
        let session = Session::new(&config)?;
        let chains = TraceChains::seeded(config.seed);
        Ok(Self {
            config,
            session,
            logical_now_ns: 0,
            ticks: 0,
            restarts: 0,
            totals: Totals::default(),
            chains,
            last_audit_id: 0,
            accepted_goal_ids: BTreeSet::new(),
            completed_transitions: 0,
            abandoned_transitions: 0,
            audit_faults: 0,
            max_queue_len: 0,
            max_output_len: 0,
            max_audit_len: 0,
            max_goal_len: 0,
            max_memory_len: 0,
            max_learning_entries: 0,
            max_rss_kb: 0,
            max_state_bytes: 0,
            max_learning_journal_lines: 0,
            max_compaction_failures: 0,
            learning_at_hard_bound: false,
            max_tick_us: 0,
            tick_overruns: 0,
            last_stats: RuntimeStats::default(),
            last_progress_tick: 0,
            max_progress_gap_ticks: 0,
            current_window_progress: 0,
            progress_windows: 0,
            stalled_windows: 0,
            last_goal_at_ns: None,
            content_id: 1,
        })
    }

    fn run_ticks(
        mut self,
        tick_count: u64,
        realtime: bool,
    ) -> Result<AutonomyReport, AutonomyError> {
        let start = Instant::now();
        let restart_ticks = self.config.restart_ticks();
        let progress_ticks = (self.config.progress_interval.as_nanos()
            / self.config.tick_interval.as_nanos().max(1))
        .max(1) as u64;
        for tick in 0..tick_count {
            if restart_ticks > 0 && tick > 0 && tick % restart_ticks == 0 {
                self.restart()?;
            }
            self.tick()?;
            if realtime {
                let target = start + self.config.tick_interval * (tick as u32 + 1);
                let now = Instant::now();
                if now < target {
                    thread::sleep(target - now);
                }
            }
            if progress_ticks > 0 && self.ticks % progress_ticks == 0 {
                self.print_progress();
            }
        }
        self.finish(start)
    }

    fn tick(&mut self) -> Result<(), AutonomyError> {
        let tick_start = Instant::now();
        let tick_ns = self.config.tick_ns();
        self.logical_now_ns = self.logical_now_ns.saturating_add(tick_ns);
        let now_ns = self.logical_now_ns;
        let runtime_now = self.session.runtime.clock().now_ns();
        if runtime_now < now_ns {
            self.session.runtime.advance_ns(now_ns - runtime_now);
        }

        self.script_environment(now_ns);
        self.ensure_goal(now_ns)?;
        self.session.runtime.tick(now_ns);
        self.session.runtime.pump();
        if self.config.decision_ns() > 0 && now_ns % self.config.decision_ns() == 0 {
            self.session.runtime.decide_now();
            self.session.runtime.pump();
        }
        for _ in self.session.runtime.drain_outputs() {}
        self.collect_audit();
        self.sample();

        self.ticks += 1;
        self.observe_liveness();
        let elapsed = tick_start.elapsed();
        self.max_tick_us = self.max_tick_us.max(elapsed.as_micros());
        if elapsed > self.config.tick_interval {
            self.tick_overruns += 1;
        }
        Ok(())
    }

    fn observe_liveness(&mut self) {
        let current = self.session.runtime.stats();
        let effective_actions = current
            .sandbox_actions
            .saturating_sub(self.last_stats.sandbox_actions)
            .saturating_sub(
                current
                    .sandbox_action_failures
                    .saturating_sub(self.last_stats.sandbox_action_failures),
            );
        let learning_updates = current
            .learning_updates
            .saturating_sub(self.last_stats.learning_updates);
        let goal_transitions = current
            .goal_transitions
            .saturating_sub(self.last_stats.goal_transitions);
        let progress = effective_actions
            .saturating_add(learning_updates)
            .saturating_add(goal_transitions);

        if progress > 0 {
            self.last_progress_tick = self.ticks;
        }
        let gap = if self.last_progress_tick == 0 {
            self.ticks
        } else {
            self.ticks.saturating_sub(self.last_progress_tick)
        };
        self.max_progress_gap_ticks = self.max_progress_gap_ticks.max(gap);
        self.current_window_progress = self.current_window_progress.saturating_add(progress);
        if self.ticks % self.config.liveness_window_ticks == 0 {
            if self.current_window_progress > 0 {
                self.progress_windows += 1;
            } else {
                self.stalled_windows += 1;
            }
            self.current_window_progress = 0;
        }
        self.last_stats = current;
    }

    fn script_environment(&mut self, now_ns: u64) {
        let sec = NS_PER_SEC as u64;
        // M33: the default soak no longer injects Resource or calls the external
        // energy slow path every five seconds. Internal Sleep recovery keeps the
        // loop alive; events below remain environmental inputs rather than fuel.
        if now_ns % (7 * sec) == 0 {
            self.session
                .runtime
                .inject_world_event(0.0, self.content_id);
            self.content_id += 1;
        }
        if now_ns % (19 * sec) == 0 {
            self.session
                .runtime
                .inject_world_event(0.65, self.content_id);
            self.content_id += 1;
        }
        if now_ns % (31 * sec) == 0 {
            self.session
                .runtime
                .inject_sandbox_event(SandboxEventKind::Maintenance, 4_000);
        }
    }

    fn ensure_goal(&mut self, now_ns: u64) -> Result<(), AutonomyError> {
        if self
            .session
            .runtime
            .goals()
            .goals()
            .any(|goal| goal.status == GoalStatus::Active)
        {
            return Ok(());
        }
        if self
            .last_goal_at_ns
            .is_some_and(|last| now_ns.saturating_sub(last) < self.config.goal_cooldown_ns())
        {
            return Ok(());
        }

        let sandbox = self
            .session
            .runtime
            .sandbox()
            .expect("autonomy driver configures a sandbox");
        let request = MotivationGoalRequest {
            now_ns,
            resource_bp: sandbox.zone(SandboxZoneKind::Resource).level_bp,
            threat_bp: sandbox.zone(SandboxZoneKind::Threat).level_bp,
            uncertainty_bp: sandbox.zone(SandboxZoneKind::Uncertainty).level_bp,
            maintenance_bp: sandbox.zone(SandboxZoneKind::Maintenance).level_bp,
            idle_sequence: self.accepted_goal_ids.len(),
        };
        if self
            .session
            .runtime
            .propose_motivation_goal(request)?
            .is_some()
        {
            self.last_goal_at_ns = Some(now_ns);
        }
        Ok(())
    }

    fn restart(&mut self) -> Result<(), AutonomyError> {
        self.collect_audit();
        self.totals.absorb(self.session.runtime.stats());
        let now_ns = self.logical_now_ns;
        self.session = Session::new(&self.config)?;
        self.session.runtime.advance_ns(now_ns);
        self.last_stats = self.session.runtime.stats();
        self.last_audit_id = 0;
        self.restarts += 1;
        Ok(())
    }

    fn collect_audit(&mut self) {
        let mut new_events = Vec::new();
        for event in self.session.runtime.audit().iter() {
            if event.id > self.last_audit_id {
                new_events.push(*event);
            }
        }
        for event in new_events {
            self.last_audit_id = self.last_audit_id.max(event.id);
            match event.kind {
                KIND_GOAL_PROPOSED => {
                    self.accepted_goal_ids.insert(event.payload.word(0));
                }
                KIND_GOAL_TRANSITION => match event.payload.word(2) as u16 {
                    code if code == GoalTransitionKind::Completed as u16 => {
                        self.completed_transitions += 1;
                    }
                    code if code == GoalTransitionKind::Abandoned as u16 => {
                        self.abandoned_transitions += 1;
                    }
                    _ => {}
                },
                KIND_AUDIT_FAULT => self.audit_faults += 1,
                _ => {}
            }
            // M48.3 双轨确定性门禁：出站派生事件（封闭集合 {54, 55}）只进
            // `trace_hash_outbound`，不碰两条主链；其它事件只进主链。
            self.chains.absorb(self.restarts, &event);
        }
    }

    fn sample(&mut self) {
        let snapshot = self.session.runtime.snapshot();
        self.max_queue_len = self.max_queue_len.max(self.session.runtime.queue_len());
        self.max_output_len = self.max_output_len.max(snapshot.output_len);
        self.max_audit_len = self.max_audit_len.max(snapshot.audit_len);
        self.max_goal_len = self.max_goal_len.max(snapshot.goal_len);
        self.max_memory_len = self.max_memory_len.max(snapshot.memory_len);
        self.max_learning_entries = self.max_learning_entries.max(snapshot.learning_entries);
        self.max_rss_kb = self.max_rss_kb.max(read_rss_kb());
        self.max_state_bytes = self.max_state_bytes.max(self.session.state_bytes());
        // M39.6：学习 journal 水位与压缩健康只读采样，不写状态、不发审计事件。
        let health = self.session.runtime.learning_compaction_health();
        self.max_learning_journal_lines = self.max_learning_journal_lines.max(health.journal_lines);
        self.max_compaction_failures = self.max_compaction_failures.max(health.compaction_failures);
        self.learning_at_hard_bound |= health.at_hard_bound;
    }

    fn print_progress(&self) {
        eprintln!(
            "autonomy progress: ticks={} restarts={} logical_s={} actions={} learning={} goals={} completed={} last_progress_tick={} max_gap={} queue={} rss_kb={}",
            self.ticks,
            self.restarts,
            self.logical_now_ns / NS_PER_SEC as u64,
            self.totals.sandbox_actions + self.session.runtime.stats().sandbox_actions,
            self.totals.learning_updates + self.session.runtime.stats().learning_updates,
            self.accepted_goal_ids.len(),
            self.completed_transitions,
            self.last_progress_tick,
            self.max_progress_gap_ticks,
            self.session.runtime.queue_len(),
            read_rss_kb(),
        );
    }

    fn finish(mut self, start: Instant) -> Result<AutonomyReport, AutonomyError> {
        self.collect_audit();
        self.totals.absorb(self.session.runtime.stats());
        let final_goals: Vec<_> = self.session.runtime.goals().goals().collect();
        let completed_goals = final_goals
            .iter()
            .filter(|goal| goal.status == GoalStatus::Completed)
            .count();
        let abandoned_goals = final_goals
            .iter()
            .filter(|goal| goal.status == GoalStatus::Abandoned)
            .count();
        let idle_exploration_goals = final_goals
            .iter()
            .filter(|goal| goal.origin == GoalOrigin::IdleExploration)
            .count();
        let internal_drive_goals = final_goals
            .iter()
            .filter(|goal| goal.origin == GoalOrigin::InternalDrive)
            .count();
        let lost_goals = self
            .accepted_goal_ids
            .iter()
            .filter(|goal_id| self.session.runtime.goals().goal(**goal_id).is_none())
            .count();
        let duplicate_completions = self
            .completed_transitions
            .saturating_sub(completed_goals as u64);
        let mut report = AutonomyReport {
            ticks: self.ticks,
            restarts: self.restarts,
            logical_duration_ms: (self.logical_now_ns / NS_PER_MS as u64) as u128,
            wall_duration_ms: start.elapsed().as_millis(),
            tick_overruns: self.tick_overruns,
            max_tick_us: self.max_tick_us,
            world_events: self.totals.world_events,
            decisions: self.totals.decisions,
            sandbox_actions: self.totals.sandbox_actions,
            sandbox_action_failures: self.totals.sandbox_action_failures,
            learning_updates: self.totals.learning_updates,
            goal_proposals: self.totals.goal_proposals,
            goal_transitions: self.totals.goal_transitions,
            goal_store_failures: self.totals.goal_store_failures,
            learning_store_failures: self.totals.learning_store_failures,
            memory_write_failures: self.totals.memory_write_failures,
            attention_sleeps: self.totals.attention_sleeps,
            decision_safety_denied: self.totals.decision_safety_denied,
            audit_faults: self.audit_faults,
            self_model_faults: self.totals.self_model_faults,
            other_model_faults: self.totals.other_model_faults,
            social_mirror_faults: self.totals.social_mirror_faults,
            last_progress_tick: self.last_progress_tick,
            max_progress_gap_ticks: self.max_progress_gap_ticks,
            progress_windows: self.progress_windows,
            stalled_windows: self.stalled_windows,
            liveness_window_ticks: self.config.liveness_window_ticks,
            max_allowed_progress_gap_ticks: self.config.max_allowed_progress_gap_ticks,
            accepted_goals: self.accepted_goal_ids.len(),
            idle_exploration_goals,
            internal_drive_goals,
            completed_goals,
            abandoned_goals,
            completed_transitions: self.completed_transitions,
            duplicate_completions,
            lost_goals,
            max_queue_len: self.max_queue_len,
            max_output_len: self.max_output_len,
            max_audit_len: self.max_audit_len,
            max_goal_len: self.max_goal_len,
            max_memory_len: self.max_memory_len,
            max_learning_entries: self.max_learning_entries,
            max_rss_kb: self.max_rss_kb,
            max_state_bytes: self.max_state_bytes,
            max_learning_journal_lines: self.max_learning_journal_lines,
            max_compaction_failures: self.max_compaction_failures,
            learning_at_hard_bound: self.learning_at_hard_bound,
            bound_queue_len: self.config.bus_capacity,
            bound_output_len: self.config.bus_capacity,
            bound_audit_len: self.config.audit_capacity,
            bound_goal_len: DEFAULT_GOAL_CAPACITY,
            bound_memory_len: self.config.memory_capacity,
            bound_learning_entries: DEFAULT_LEARNING_CAPACITY,
            bound_rss_kb: MAX_RSS_KB,
            bound_state_bytes: MAX_STATE_BYTES,
            bound_learning_journal_lines: COMPACT_JOURNAL_LINES as u64,
            trace_hash: self.chains.main,
            trace_hash_v2: self.chains.main_v2,
            trace_hash_version: stable_trace::TRACE_HASH_VERSION,
            trace_hash_semantic: self.chains.semantic,
            trace_hash_semantic_version: stable_trace::TRACE_HASH_SEMANTIC_VERSION,
            trace_hash_outbound: self.chains.outbound,
            trace_hash_outbound_version: stable_trace::TRACE_HASH_OUTBOUND_VERSION,
            outbound_audit_events: self.chains.outbound_events,
            other_recovery_rebuilds: self.totals.other_recovery_rebuilds,
            other_recovery_restored: self.totals.other_recovery_restored,
            other_recovery_evicted: self.totals.other_recovery_evicted,
            other_recovery_invalid_records: self.totals.other_recovery_invalid_records,
            other_recovery_reason_union: self.totals.other_recovery_reason_union,
            identity_scope_boundaries: self.totals.identity_scope_boundaries,
            identity_scope_jumps: self.totals.identity_scope_jumps,
            identity_scope_reason_union: self.totals.identity_scope_reason_union,
            final_zones: self
                .session
                .runtime
                .sandbox()
                .map(|sandbox| sandbox.zones().map(|zone| zone.level_bp)),
            passed: false,
            config: AutonomyConfigEcho::from_config(&self.config),
        };
        report.passed = report.lost_goals == 0
            && report.duplicate_completions == 0
            && report.sandbox_actions > 0
            && report.learning_updates > 0
            && report.audit_faults == 0
            && report.self_model_faults == 0
            && report.other_model_faults == 0
            && report.social_mirror_faults == 0
            && report.last_progress_tick > 0
            && report.max_progress_gap_ticks <= report.max_allowed_progress_gap_ticks
            && report.sandbox_action_failures == 0
            && report.goal_store_failures == 0
            && report.learning_store_failures == 0
            && report.memory_write_failures == 0
            && report.max_queue_len <= self.config.bus_capacity
            && report.max_output_len <= self.config.bus_capacity
            && report.max_audit_len <= self.config.audit_capacity
            && report.max_goal_len <= DEFAULT_GOAL_CAPACITY
            && report.max_memory_len <= self.config.memory_capacity
            && report.max_learning_entries <= DEFAULT_LEARNING_CAPACITY
            // M39.6 资源上界：RSS、状态文件字节、学习 journal 水位与压缩健康。
            && report.max_rss_kb <= MAX_RSS_KB
            && report.max_state_bytes <= MAX_STATE_BYTES
            && report.max_learning_journal_lines <= COMPACT_JOURNAL_LINES as u64
            && report.max_compaction_failures == 0
            && !report.learning_at_hard_bound
            && (!self.config.require_completion || report.completed_goals > 0);
        Ok(report)
    }
}

/// Runs an exact number of deterministic ticks without wall-clock sleeping.
pub fn run_ticks(config: &AutonomyConfig, ticks: u64) -> Result<AutonomyReport, AutonomyError> {
    AutonomyDriver::new(config.clone())?.run_ticks(ticks, false)
}

/// Runs the configured wall-clock soak using an exact deterministic tick count.
pub fn run(config: &AutonomyConfig) -> Result<AutonomyReport, AutonomyError> {
    let ticks = (config.duration.as_nanos() / config.tick_interval.as_nanos().max(1)) as u64;
    AutonomyDriver::new(config.clone())?.run_ticks(ticks, true)
}

fn read_rss_kb() -> u64 {
    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("VmRSS:") {
            let value = value
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            return value;
        }
    }
    0
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BenchStats {
    pub count: usize,
    pub p50_ns: u128,
    pub p95_ns: u128,
    pub p99_ns: u128,
    pub p999_ns: u128,
    pub max_ns: u128,
    pub ops_per_sec: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BenchmarkReport {
    pub cognitive_tick: BenchStats,
    pub regulation_tick: BenchStats,
}

fn summarize(mut samples: Vec<u128>, elapsed_ns: u128) -> BenchStats {
    samples.sort_unstable();
    let count = samples.len();
    let percentile = |numerator: usize, denominator: usize| -> u128 {
        if count == 0 {
            return 0;
        }
        let index = ((count.saturating_sub(1)) * numerator / denominator).min(count - 1);
        samples[index]
    };
    BenchStats {
        count,
        p50_ns: percentile(50, 100),
        p95_ns: percentile(95, 100),
        p99_ns: percentile(99, 100),
        p999_ns: percentile(999, 1_000),
        max_ns: samples.last().copied().unwrap_or(0),
        ops_per_sec: if elapsed_ns == 0 {
            0.0
        } else {
            count as f64 * 1_000_000_000.0 / elapsed_ns as f64
        },
    }
}

/// Runs L2 cognitive and L3 regulation microbenchmarks.
pub fn run_benchmarks(
    iterations: usize,
    state_dir: &Path,
) -> Result<BenchmarkReport, AutonomyError> {
    if iterations == 0 {
        return Err(AutonomyError::InvalidConfig(
            "benchmark iterations must be > 0",
        ));
    }
    fs::create_dir_all(state_dir).map_err(|error| AutonomyError::Io(error.to_string()))?;
    let bench_dir = state_dir.join(format!("autonomy-bench-{}", std::process::id()));
    fs::create_dir_all(&bench_dir).map_err(|error| AutonomyError::Io(error.to_string()))?;

    let mut cognitive = Runtime::new(256, 1_024, 1_024)
        .with_sandbox(DeterministicSandbox::with_levels(8_000, 0, 1_500, 500));
    let proposed = cognitive.propose_goal(GoalDraft {
        kind: GoalKind::Exploration,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 7_000,
        target_bp: 10_000,
        review_at_ns: 5_000_000_000,
        abandon_after_ns: 120_000_000_000,
        cost_budget_bp: 20_000,
        parent_goal_id: None,
        reason_code: 1,
        evidence: 1,
    })?;
    cognitive.activate_goal(proposed.goal_id, 2, 1)?;
    let mut cognitive_samples = Vec::with_capacity(iterations);
    let cognitive_start = Instant::now();
    for index in 0..iterations {
        let now_ns = (index as u64 + 1) * 50_000_000;
        cognitive.advance_ns(50_000_000);
        if index % 10 == 0 {
            cognitive.inject_world_event(0.2, index as u64 + 1);
        }
        let tick = Instant::now();
        cognitive.tick(now_ns);
        cognitive.pump();
        for _ in cognitive.drain_outputs() {}
        cognitive_samples.push(tick.elapsed().as_nanos());
    }
    let cognitive_stats = summarize(cognitive_samples, cognitive_start.elapsed().as_nanos());

    let memory_path = bench_dir.join("bench-memory.fasti");
    let goal_path = bench_dir.join("bench-goals.fasti");
    let learning_path = bench_dir.join("bench-learning.fasti");
    let mut regulation = Runtime::with_all_stores(
        256,
        1_024,
        1_024,
        FileMemoryStore::new(&memory_path)?,
        FileGoalStore::new(&goal_path)?,
        FileLearningStore::new(&learning_path)?,
    )
    .with_sandbox(DeterministicSandbox::with_levels(8_000, 0, 1_500, 500));
    regulation.restore_memory()?;
    regulation.restore_goals()?;
    regulation.restore_learning()?;
    let mut regulation_samples = Vec::with_capacity(iterations);
    let regulation_start = Instant::now();
    for index in 0..iterations {
        regulation.advance_ns(100_000_000);
        let tick = Instant::now();
        regulation.decay_drives(1)?;
        regulation.consolidate_memory(index as u64 + 1)?;
        regulation_samples.push(tick.elapsed().as_nanos());
    }
    let regulation_stats = summarize(regulation_samples, regulation_start.elapsed().as_nanos());
    let _ = fs::remove_dir_all(&bench_dir);
    Ok(BenchmarkReport {
        cognitive_tick: cognitive_stats,
        regulation_tick: regulation_stats,
    })
}

/// Measures prediction-error reduction for a repeated fixed context.
pub fn learning_effectiveness(samples: usize) -> (u128, u128) {
    if samples == 0 {
        return (0, 0);
    }
    let mut ledger = LearningLedger::new();
    let mut early = Vec::new();
    let mut late = Vec::new();
    for outcome_id in 1..=samples as u64 {
        let feedback = LearningFeedback {
            outcome_id,
            time_ns: outcome_id * 1_000_000,
            action_kind: ActionKind::AdvanceGoal,
            goal_kind: Some(GoalKind::Exploration),
            threat_bp: 0,
            uncertainty_bp: 0,
            energy_bp: 8_000,
            maintenance_bp: 0,
            reward_bp: 800,
            success: true,
        };
        let applied = ledger.apply(&feedback).expect("valid feedback");
        let error = applied.update.expect("new outcome").fast_error_bp as u128;
        if outcome_id <= 10 {
            early.push(error);
        } else if outcome_id > samples as u64 - 10 {
            late.push(error);
        }
    }
    let mean = |values: &[u128]| {
        if values.is_empty() {
            0
        } else {
            values.iter().sum::<u128>() / values.len() as u128
        }
    };
    (mean(&early), mean(&late))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbound_derived_events_are_routed_to_the_outbound_chain_only() {
        assert_eq!(
            audit_chain_of(fasti_core::KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT),
            AuditChain::Outbound
        );
        assert_eq!(
            audit_chain_of(fasti_core::KIND_OUTBOUND_PROMOTION_DISPOSITION),
            AuditChain::Outbound
        );
        // 同步处置事件与其它任何种类都必须留在主链。
        for kind in [
            fasti_core::KIND_MEMORY_PROMOTION_DISPOSITION,
            fasti_core::KIND_ADAPTER_ACTION,
            fasti_core::KIND_GOAL_PROPOSED,
            0,
            255,
        ] {
            assert_eq!(audit_chain_of(kind), AuditChain::Main, "kind {kind}");
        }
    }

    fn audit_event(kind: u16, id: u32) -> fasti_core::Event {
        fasti_core::Event {
            id,
            time_ns: 100 * u64::from(id),
            source: 7,
            target: 9,
            kind,
            payload: fasti_core::Payload::new(11, 22, 33, 44),
            parents: [3, 5],
            parent_len: 2,
        }
    }

    #[test]
    fn an_outbound_derived_event_never_touches_the_main_chains() {
        let seed = 0x5EED;
        let mut with_outbound = TraceChains::seeded(seed);
        let mut without_outbound = TraceChains::seeded(seed);
        assert_eq!(with_outbound, without_outbound);

        let main_event = audit_event(fasti_core::KIND_MEMORY_PROMOTION_DISPOSITION, 1);
        let outbound_event = audit_event(fasti_core::KIND_OUTBOUND_PROMOTION_DISPOSITION, 2);

        // A main event moves both main chains and leaves the outbound chain alone.
        with_outbound.absorb(0, &main_event);
        without_outbound.absorb(0, &main_event);
        assert_eq!(with_outbound.outbound, without_outbound.outbound);
        assert_eq!(with_outbound.outbound_events, 0);
        assert_ne!(with_outbound.main, TraceChains::seeded(seed).main);
        assert_ne!(with_outbound.main_v2, TraceChains::seeded(seed).main_v2);

        // An outbound-derived event moves only the outbound chain.
        let main_before = with_outbound.main;
        let main_v2_before = with_outbound.main_v2;
        with_outbound.absorb(0, &outbound_event);
        assert_eq!(with_outbound.main, main_before);
        assert_eq!(with_outbound.main_v2, main_v2_before);
        assert_ne!(with_outbound.outbound, without_outbound.outbound);
        assert_eq!(with_outbound.outbound_events, 1);
        assert_eq!(without_outbound.outbound_events, 0);
        assert_eq!(with_outbound.main, without_outbound.main);
        assert_eq!(with_outbound.main_v2, without_outbound.main_v2);

        // The dual-fingerprint evidence kind behaves the same way.
        let dual = audit_event(fasti_core::KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT, 3);
        with_outbound.absorb(0, &dual);
        assert_eq!(with_outbound.main, main_before);
        assert_eq!(with_outbound.main_v2, main_v2_before);
        assert_eq!(with_outbound.outbound_events, 2);
    }

    #[test]
    fn the_four_chains_start_from_the_same_seed_derivation() {
        let chains = TraceChains::seeded(42);
        assert_ne!(chains.main, 0);
        assert_ne!(chains.main_v2, 0);
        assert_ne!(chains.semantic, 0);
        assert_ne!(chains.outbound, 0);
        assert_eq!(chains.outbound_events, 0);
        // The outbound chain and the semantic chain both use the v2
        // accumulator, so they start equal to v2 and diverge only once an event
        // is absorbed.
        assert_eq!(chains.outbound, chains.main_v2);
        assert_eq!(chains.semantic, chains.main_v2);
        assert_eq!(TraceChains::seeded(42), chains);
        assert_ne!(TraceChains::seeded(43), chains);
    }

    /// One audit event with every structural field under test control.
    fn structural_event(
        id: u32,
        time_ns: u64,
        parents: [u32; 2],
        parent_len: u8,
    ) -> fasti_core::Event {
        fasti_core::Event {
            id,
            time_ns,
            source: 7,
            target: 9,
            kind: fasti_core::KIND_MEMORY_PROMOTION_DISPOSITION,
            payload: fasti_core::Payload::new(11, 22, 33, 44),
            parents,
            parent_len,
        }
    }

    #[test]
    fn the_semantic_chain_ignores_ids_time_and_parents() {
        let seed = 0x5EED;
        let mut first = TraceChains::seeded(seed);
        let mut second = TraceChains::seeded(seed);

        // Same semantic sequence, completely different structure: other ids,
        // other timestamps, other parents and another parent count.
        first.absorb(0, &structural_event(1, 100, [3, 5], 2));
        second.absorb(0, &structural_event(900, 987_654_321, [41, 0], 1));
        first.absorb(0, &structural_event(2, 200, [1, 0], 1));
        second.absorb(0, &structural_event(901, 1_000_000, [900, 77], 2));

        assert_eq!(
            first.semantic, second.semantic,
            "the semantic chain must not depend on id, time_ns, parents or parent_len"
        );
        assert_ne!(first.main, second.main, "the v1 chain keeps the structure");
        assert_ne!(
            first.main_v2, second.main_v2,
            "the v2 chain keeps the structure"
        );
    }

    #[test]
    fn the_semantic_chain_still_sees_payload_content_and_event_count() {
        let seed = 0x5EED;
        let mut base = TraceChains::seeded(seed);
        base.absorb(0, &structural_event(1, 100, [3, 5], 2));

        // A different payload word is a different semantic.
        let mut other_payload = TraceChains::seeded(seed);
        let mut event = structural_event(1, 100, [3, 5], 2);
        event.payload = fasti_core::Payload::new(11, 22, 33, 45);
        other_payload.absorb(0, &event);
        assert_ne!(base.semantic, other_payload.semantic);

        // A different source, target or kind is a different semantic.
        for mutate in [
            |event: &mut fasti_core::Event| event.source = 8,
            |event: &mut fasti_core::Event| event.target = 10,
            |event: &mut fasti_core::Event| event.kind = fasti_core::KIND_GOAL_PROPOSED,
        ] {
            let mut other = TraceChains::seeded(seed);
            let mut event = structural_event(1, 100, [3, 5], 2);
            mutate(&mut event);
            other.absorb(0, &event);
            assert_ne!(base.semantic, other.semantic);
        }

        // One more event with identical structure is still a different chain:
        // the event count is part of the semantic sequence and no digest can
        // hide that.
        let mut longer = TraceChains::seeded(seed);
        longer.absorb(0, &structural_event(1, 100, [3, 5], 2));
        longer.absorb(0, &structural_event(2, 200, [1, 0], 1));
        assert_ne!(base.semantic, longer.semantic);

        // The restart counter is part of the semantic chain as well.
        let mut restarted = TraceChains::seeded(seed);
        restarted.absorb(1, &structural_event(1, 100, [3, 5], 2));
        assert_ne!(base.semantic, restarted.semantic);
    }

    #[test]
    fn the_semantic_chain_routes_outbound_derived_events_like_the_main_chains() {
        let seed = 0x5EED;
        let mut with_outbound = TraceChains::seeded(seed);
        let mut without_outbound = TraceChains::seeded(seed);

        let main_event = audit_event(fasti_core::KIND_MEMORY_PROMOTION_DISPOSITION, 1);
        with_outbound.absorb(0, &main_event);
        without_outbound.absorb(0, &main_event);
        assert_ne!(with_outbound.semantic, TraceChains::seeded(seed).semantic);

        let semantic_before = with_outbound.semantic;
        for kind in [
            fasti_core::KIND_OUTBOUND_PROMOTION_DISPOSITION,
            fasti_core::KIND_OUTBOUND_PROMOTION_DUAL_FINGERPRINT,
        ] {
            with_outbound.absorb(0, &audit_event(kind, 2));
        }
        assert_eq!(
            with_outbound.semantic, semantic_before,
            "an outbound-derived event must never enter the semantic chain"
        );
        assert_eq!(with_outbound.semantic, without_outbound.semantic);
        assert_eq!(with_outbound.outbound_events, 2);
    }

    #[test]
    fn the_main_chain_field_order_is_unchanged_and_the_semantic_chain_drops_it() {
        let source = include_str!("lib.rs");
        let absorb = source
            .split("fn absorb(&mut self, restarts: u64, event: &fasti_core::Event) {")
            .nth(1)
            .expect("absorb body")
            .split("\n    }")
            .next()
            .expect("absorb body");
        // v1 / v2 keep id, time_ns, parents and parent_len, in that order.
        for expected in [
            "write_u32(event.id)",
            "write_u64(event.time_ns)",
            "write_u16(event.source)",
            "write_u16(event.target)",
            "write_u16(event.kind)",
            "write_u32(parent)",
            "write_u32(u32::from(event.parent_len))",
        ] {
            assert!(absorb.contains(expected), "v1/v2 must keep {expected}");
        }
        // The semantic chain writes neither id, nor time_ns, nor parents, nor
        // parent_len.
        let semantic = absorb
            .split("let mut semantic = stable_trace::StableTraceHasher::new();")
            .nth(1)
            .expect("semantic block")
            .split("self.semantic = semantic.finish();")
            .next()
            .expect("semantic block");
        assert!(semantic.contains("write_u64(self.semantic)"));
        assert!(semantic.contains("write_u64(restarts)"));
        assert!(semantic.contains("write_u16(event.source)"));
        assert!(semantic.contains("write_u16(event.target)"));
        assert!(semantic.contains("write_u16(event.kind)"));
        assert!(semantic.contains("write_u64(word)"));
        assert!(!semantic.contains("event.id"));
        assert!(!semantic.contains("event.time_ns"));
        assert!(!semantic.contains("event.parents"));
        assert!(!semantic.contains("event.parent_len"));
    }

    #[test]
    fn totals_accumulate_model_faults_across_restart_sessions() {
        let mut totals = Totals::default();
        let first_session = RuntimeStats {
            self_model_faults: 2,
            other_model_faults: 3,
            social_mirror_faults: 5,
            ..RuntimeStats::default()
        };
        let second_session = RuntimeStats {
            self_model_faults: 7,
            other_model_faults: 11,
            social_mirror_faults: 13,
            ..RuntimeStats::default()
        };

        totals.absorb(first_session);
        totals.absorb(second_session);

        assert_eq!(totals.self_model_faults, 9);
        assert_eq!(totals.other_model_faults, 14);
        assert_eq!(totals.social_mirror_faults, 18);
    }
}
