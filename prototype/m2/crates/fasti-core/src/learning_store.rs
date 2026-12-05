//! 学习模块的持久化端口：内存实现与有界文件实现。
//!
//! 文件格式（文本行，UTF-8，LF 结尾）：
//! - 首行 `FASTI-LEARNING-V1`（纯追加日志形态）或
//!   `FASTI-LEARNING-V1,<next_outcome_id>,<last_outcome_id>,<updates_count>`（快照形态）；
//! - `E,<key>,<action>,<goal>,<expected>,<fast>,<slow>,<attempts>,<created>,<updated>`：条目镜像；
//! - `U,<outcome>,<time>,<action>,<goal>,<threat>,<uncertainty>,<energy>,<maintenance>,<reward>,<success>,<expected>,<fast>,<slow>,<attempts>`：追加更新；
//! - `C,<outcome>,<status>,<reason>,<goal_id>,<action>,<goal>,<threat>,<uncertainty>,<energy>,<maintenance>,<reward>,<success>,<key>,<evidence>,<time>`：候选处置记录。
//!
//! 追加按行同步；快照替换 / 压缩走临时文件 + 原子 rename；加载时裁掉未完成的撕裂尾行，
//! 完整但解析失败的行一律报 [`PortError::Corrupted`]。`outcome_id` 单调递增，
//! 重复判定仅看 `id <= last_outcome_id`，不维护全量 ID 集合。追加日志达到
//! [`COMPACT_JOURNAL_LINES`] 阈值后自动压缩为 header + 条目镜像，磁盘历史保持有界。
//!
//! 候选处置（`C` 行，M39.2）：候选更新落盘但目标提交失败时，后续动作会被该候选阻塞。
//! `Prepared` 记录该阻塞；`Aborted` 表示显式中止——重放时跳过该编号的 `U` 行效果、
//! 只把水位推进到该编号，原 `U` 行保留供审计；`ManualRequired` 表示候选已压缩进条目镜像、
//! 效果无法撤销，需显式重写快照。`C` 行跨压缩保留。**新文件对旧二进制 fail-closed**
//! （旧加载器把未知前缀判为 `Corrupted`），与 M43.5 同向，不提供向前兼容升级路径。
//!
//! 压缩可观测与硬上界（M39.3）：压缩失败**不回滚本次追加**（否则重试会重复写 `U` 行
//! 导致回放 `Corrupted`），只累加失败计数、保留高水位并在下次追加再次尝试。失败计数、
//! 连续失败次数与最近失败原因 code 经 [`LearningCompactionHealth`] 只读透出，不写入文件、
//! 不新增行类型，因此**不改变文件格式**、不新增旧二进制不兼容面。journal 行数达到
//! [`MAX_LEARNING_JOURNAL_LINES`] 时先给一次压缩恢复机会，仍达界则**拒绝新追加**
//! （fail-closed，不静默丢弃、不无限增长）；上界按文件实际 `U` 行数判定，重启不能绕过。

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::decision::ActionKind;
use crate::goal::GoalKind;
use crate::learning::{
    pack_key, LearningEntryState, LearningSnapshot, LearningUpdate, BP_MAX,
    DEFAULT_LEARNING_CAPACITY, REWARD_MAX,
};
use crate::ports::PortError;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const LEARNING_HEADER: &str = "FASTI-LEARNING-V1";
const GOAL_NONE_CODE: u16 = 7;
/// 追加日志行数阈值：达到后压缩为条目镜像。
pub const COMPACT_JOURNAL_LINES: usize = 1_024;
/// 未压缩 `U` 行数硬上界：达到后拒绝新追加（fail-closed，不静默丢弃、不无限增长）。
///
/// 取 `4 * COMPACT_JOURNAL_LINES`：正常稳态 journal 不超过阈值，硬上界为瞬时磁盘故障
/// （只读挂载、空间不足、权限抖动）留出 3 072 次连续压缩重试机会，同时把 `learning.fasti`
/// 的追加历史上界钉在约 4 096 行（数百 KB 量级）。触发即拒绝追加并记 fault，而不是
/// 静默丢弃：学习账本是决策依据，静默丢弃会让「可重放」失真。
pub const MAX_LEARNING_JOURNAL_LINES: usize = 4 * COMPACT_JOURNAL_LINES;
/// 候选处置记录条数硬上界：达到后拒绝追加（fail-closed，不静默丢弃审计记录）。
pub const MAX_LEARNING_DISPOSITIONS: usize = 64;

/// 压缩健康度只读视图：全部为纯数值，不含自然语言原文。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LearningCompactionHealth {
    /// 当前未压缩的 `U` 行数（文件内实际行数，重启后按文件重算）。
    pub journal_lines: u64,
    /// 本实例累计压缩失败次数。
    pub compaction_failures: u64,
    /// 连续压缩失败次数；压缩成功后清零。
    pub consecutive_compaction_failures: u64,
    /// 最近一次压缩失败的端口错误 code；0 表示尚未失败。
    pub last_failure_code: u64,
    /// journal 行数是否已达 [`MAX_LEARNING_JOURNAL_LINES`]（达界后拒绝新追加）。
    pub at_hard_bound: bool,
}

/// 一条已落盘 `U` 行的只读投影：只含跨文件水位比对所需的纯数值字段，
/// 不含自然语言原文。M39.4 跨文件水位检测据此判断「学习侧已应用、目标侧无对应迁移」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningJournalRow {
    pub outcome_id: u64,
    pub time_ns: u64,
    pub action_kind: ActionKind,
    pub goal_kind: Option<GoalKind>,
    pub success: bool,
}

/// 候选更新落盘后的处置状态。只保存枚举 code，不含自然语言原文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningDispositionStatus {
    /// 候选已落盘、目标未提交：后续动作被该候选阻塞。
    Prepared = 0,
    /// 候选已显式中止：其学习效果撤销，水位推进，后续动作可继续。
    Aborted = 1,
    /// 候选最终被承认（曾 Prepared 后同编号重试成功）。
    Committed = 2,
    /// 无法自动处置（例如候选已压缩进条目镜像），需显式重写快照。
    ManualRequired = 3,
}

impl LearningDispositionStatus {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Prepared),
            1 => Some(Self::Aborted),
            2 => Some(Self::Committed),
            3 => Some(Self::ManualRequired),
            _ => None,
        }
    }

    /// 终态记录在容量不足时优先淘汰；活跃态（Prepared）必须保留。
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Aborted | Self::Committed | Self::ManualRequired)
    }
}

/// 处置原因 code；纯数值，不含自然语言原文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningDispositionReason {
    Unspecified = 0,
    /// 目标提交失败导致候选滞留。
    GoalCommitFailed = 1,
    /// 后续动作与已落盘候选不一致（候选阻塞）。
    CandidateMismatch = 2,
    /// 绑定目标非 Active。
    GoalNotActive = 3,
    /// 显式中止。
    ExplicitAbort = 4,
    /// 需人工处置。
    ManualIntervention = 5,
}

impl LearningDispositionReason {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Unspecified),
            1 => Some(Self::GoalCommitFailed),
            2 => Some(Self::CandidateMismatch),
            3 => Some(Self::GoalNotActive),
            4 => Some(Self::ExplicitAbort),
            5 => Some(Self::ManualIntervention),
            _ => None,
        }
    }
}

/// 一条候选处置记录：全部字段为纯数值（编号 / 枚举 code / 基点 / 时间戳）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearningDisposition {
    pub outcome_id: u64,
    pub status: LearningDispositionStatus,
    pub reason: LearningDispositionReason,
    /// 绑定目标 ID；0 表示无目标。
    pub goal_id: u64,
    pub action_kind: ActionKind,
    pub goal_kind: Option<GoalKind>,
    pub threat_bp: u16,
    pub uncertainty_bp: u16,
    pub energy_bp: u16,
    pub maintenance_bp: u16,
    pub reward_bp: i32,
    pub success: bool,
    /// 打包后的情境 key，必须与四区水位一致。
    pub key: u32,
    /// 结果证据引用。
    pub evidence: u64,
    pub time_ns: u64,
}

/// 学习持久化端口。
pub trait LearningStorePort {
    /// 读取当前快照；尚无数据时返回 `Ok(None)`。
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError>;

    /// 追加一条学习更新。重复 `outcome_id`（<= last）幂等返回 `Ok(false)`，不重复写入。
    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError>;

    /// 原子整体替换快照（压缩 / 检查点）。
    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError>;

    /// 追加一条候选处置记录（纯数值）。同 `outcome_id` + `status` 已存在时幂等返回
    /// `Ok(false)`；记录条数达到 [`MAX_LEARNING_DISPOSITIONS`] 或 `Aborted` 目标已压缩
    /// 进条目镜像（效果无法撤销）时返回 `Err(PortError::Capacity)`。
    /// 默认实现表示端口不支持处置记录。
    fn append_learning_disposition(
        &mut self,
        record: &LearningDisposition,
    ) -> Result<bool, PortError> {
        let _ = record;
        Ok(false)
    }

    /// 只读：当前已记录的候选处置（按追加顺序）。
    fn learning_dispositions(&self) -> Vec<LearningDisposition> {
        Vec::new()
    }

    /// 只读：压缩健康度（journal 行数、失败计数、连续失败次数、最近失败原因 code、
    /// 是否达硬上界）。默认实现表示端口不维护压缩状态。
    fn learning_compaction_health(&self) -> LearningCompactionHealth {
        LearningCompactionHealth::default()
    }

    /// 只读：当前未压缩 journal 中的 `U` 行（按追加顺序）。默认实现表示端口不保留
    /// journal 明细（内存端口即如此），跨文件水位检测会因此少校验几行而不是误报。
    ///
    /// 实现必须是只读的：不得截断撕裂尾行、不得改写文件。撕裂尾行按「未落盘」处理。
    fn learning_journal_rows(&self) -> Result<Vec<LearningJournalRow>, PortError> {
        Ok(Vec::new())
    }
}

/// 纯内存学习存储，用于测试与无持久化部署。
#[derive(Clone, Debug)]
pub struct InMemoryLearningStore {
    snapshot: Option<LearningSnapshot>,
    /// 未折叠的更新日志：保留原始候选行，中止时按编号跳过其效果。
    journal: Vec<LearningUpdate>,
    /// 已中止的候选编号；重放时跳过其效果，只推进水位。
    aborted: BTreeSet<u64>,
    dispositions: Vec<LearningDisposition>,
}

impl Default for InMemoryLearningStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryLearningStore {
    pub fn new() -> Self {
        Self {
            snapshot: None,
            journal: Vec::new(),
            aborted: BTreeSet::new(),
            dispositions: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Option<&LearningSnapshot> {
        self.snapshot.as_ref()
    }
}

impl LearningStorePort for InMemoryLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        Ok(self.snapshot.clone())
    }

    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError> {
        let snapshot = self.snapshot.get_or_insert_with(LearningSnapshot::default);
        if !apply_update(snapshot, update)? {
            return Ok(false);
        }
        self.journal.push(update.clone());
        if self.journal.len() >= COMPACT_JOURNAL_LINES {
            // 折叠：效果已在快照内，此后中止这些候选将无法撤销。
            self.journal.clear();
            self.aborted.clear();
        }
        Ok(true)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        validate_snapshot(snapshot)?;
        self.snapshot = Some(snapshot.clone());
        self.journal.clear();
        self.aborted.clear();
        Ok(())
    }

    fn append_learning_disposition(
        &mut self,
        record: &LearningDisposition,
    ) -> Result<bool, PortError> {
        validate_disposition(record)?;
        if self.dispositions.iter().any(|existing| {
            existing.outcome_id == record.outcome_id && existing.status == record.status
        }) {
            return Ok(false);
        }
        let aborting = record.status == LearningDispositionStatus::Aborted;
        if aborting {
            // 候选必须仍在未折叠日志内，否则其效果已固化进快照、无法撤销。
            if !self
                .journal
                .iter()
                .any(|update| update.outcome_id == record.outcome_id)
            {
                return Err(PortError::Capacity);
            }
        }
        if self.dispositions.len() >= MAX_LEARNING_DISPOSITIONS {
            return Err(PortError::Capacity);
        }
        self.dispositions.push(*record);
        if aborting {
            self.aborted.insert(record.outcome_id);
            self.rebuild_from_journal()?;
        }
        Ok(true)
    }

    fn learning_dispositions(&self) -> Vec<LearningDisposition> {
        self.dispositions.clone()
    }

    fn learning_compaction_health(&self) -> LearningCompactionHealth {
        // 内存实现的折叠不会失败，journal 长度因此永不超过阈值。
        LearningCompactionHealth {
            journal_lines: self.journal.len() as u64,
            ..LearningCompactionHealth::default()
        }
    }
}

impl InMemoryLearningStore {
    /// 按未折叠日志重放：跳过已中止候选的效果，只把水位推进到该编号。
    fn rebuild_from_journal(&mut self) -> Result<(), PortError> {
        let mut snapshot = LearningSnapshot::default();
        for update in &self.journal {
            if self.aborted.contains(&update.outcome_id) {
                continue;
            }
            let _ = apply_update(&mut snapshot, update)?;
        }
        for outcome_id in &self.aborted {
            advance_watermark(&mut snapshot, *outcome_id)?;
        }
        self.snapshot = Some(snapshot);
        Ok(())
    }
}

/// 文件学习存储：追加日志 + 原子快照替换 + 自动压缩。
#[derive(Clone, Debug)]
pub struct FileLearningStore {
    path: PathBuf,
    snapshot: Option<LearningSnapshot>,
    /// 自上次压缩以来追加的 `U` 行数。
    journal_lines: usize,
    /// 自上次压缩以来追加的 `U` 行编号：中止候选时据此判断效果是否仍可撤销。
    journal_ids: BTreeSet<u64>,
    dispositions: Vec<LearningDisposition>,
    /// 本实例累计压缩失败次数（只读透出，不写入文件）。
    compaction_failures: u64,
    /// 连续压缩失败次数；压缩成功后清零。
    consecutive_compaction_failures: u64,
    /// 最近一次压缩失败的端口错误 code；0 表示尚未失败。
    last_compaction_failure_code: u64,
    #[cfg(test)]
    fail_compact: bool,
}

impl FileLearningStore {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, PortError> {
        let path = path.as_ref().to_path_buf();
        let mut store = Self {
            path,
            snapshot: None,
            journal_lines: 0,
            journal_ids: BTreeSet::new(),
            dispositions: Vec::new(),
            compaction_failures: 0,
            consecutive_compaction_failures: 0,
            last_compaction_failure_code: 0,
            #[cfg(test)]
            fail_compact: false,
        };
        store.snapshot = store.read_snapshot()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn snapshot(&self) -> Option<&LearningSnapshot> {
        self.snapshot.as_ref()
    }

    /// 当前未压缩的追加日志行数。
    pub fn journal_lines(&self) -> usize {
        self.journal_lines
    }

    fn read_snapshot(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        if !self.path.exists() {
            return Ok(None);
        }
        let bytes = std::fs::read(&self.path).map_err(|_| PortError::Io)?;
        let complete_len = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        if complete_len == 0 {
            if !bytes.is_empty() {
                truncate_and_sync(&self.path, 0)?;
            }
            return Ok(None);
        }
        let text = std::str::from_utf8(&bytes[..complete_len]).map_err(|_| PortError::Corrupted)?;
        let parsed = parse_file(text)?;
        if complete_len != bytes.len() {
            truncate_and_sync(&self.path, complete_len as u64)?;
        }
        self.journal_lines = parsed.journal_lines;
        self.journal_ids = parsed.journal_ids;
        self.dispositions = parsed.dispositions;
        Ok(Some(parsed.snapshot))
    }

    fn ensure_file(&self) -> Result<(), PortError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|_| PortError::Io)?;
            }
        }
        if self.path.exists() {
            // read_snapshot 会把“首行 header 撕裂”截断为空文件；空文件必须补回 header，
            // 否则下一条 U 行会变成文件首行并在重开时被判 Corrupted。
            if std::fs::metadata(&self.path)
                .map(|metadata| metadata.len() == 0)
                .map_err(|_| PortError::Io)?
            {
                return write_atomic(&self.path, format!("{LEARNING_HEADER}\n").as_bytes());
            }
            return Ok(());
        }
        // 首行也走原子替换，避免 create_new 后 header 半写导致重试追加出坏文件。
        write_atomic(&self.path, format!("{LEARNING_HEADER}\n").as_bytes())
    }

    fn append_line(&self, line: &str) -> Result<(), PortError> {
        self.ensure_file()?;
        let mut file = OpenOptions::new()
            .append(true)
            .open(&self.path)
            .map_err(|_| PortError::Io)?;
        let original_len = file.metadata().map_err(|_| PortError::Io)?.len();
        if let Err(error) = file
            .write_all(line.as_bytes())
            .and_then(|_| file.sync_data())
        {
            let _ = truncate_and_sync(&self.path, original_len);
            return Err(match error.kind() {
                std::io::ErrorKind::WriteZero => PortError::PartialWrite,
                _ => PortError::Io,
            });
        }
        Ok(())
    }

    fn compact(&self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        #[cfg(test)]
        if self.fail_compact {
            return Err(PortError::Io);
        }
        write_atomic(
            &self.path,
            serialize_snapshot(snapshot, &self.dispositions).as_bytes(),
        )
    }

    /// 达到阈值时尝试压缩为条目镜像。
    ///
    /// 失败**不回滚本次追加**（`U` 行已落盘并 sync，回滚会让重试重复写 `U` 行导致回放
    /// `Corrupted`），只累加失败计数并保留高水位，下次追加再次尝试。成功则清零 journal
    /// 与连续失败计数。
    fn attempt_compaction(&mut self) {
        if self.journal_lines < COMPACT_JOURNAL_LINES {
            return;
        }
        let result = match self.snapshot.as_ref() {
            Some(snapshot) => self.compact(snapshot),
            None => return,
        };
        match result {
            Ok(()) => {
                self.journal_lines = 0;
                self.journal_ids.clear();
                self.consecutive_compaction_failures = 0;
            }
            Err(error) => self.record_compaction_failure(error),
        }
    }

    fn record_compaction_failure(&mut self, error: PortError) {
        self.compaction_failures = self.compaction_failures.saturating_add(1);
        self.consecutive_compaction_failures =
            self.consecutive_compaction_failures.saturating_add(1);
        self.last_compaction_failure_code = error.code();
    }
}

impl LearningStorePort for FileLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        Ok(self.snapshot.clone())
    }

    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError> {
        let duplicate = self
            .snapshot
            .as_ref()
            .map(|snapshot| update.outcome_id <= snapshot.last_outcome_id)
            .unwrap_or(false);
        if duplicate {
            return Ok(false);
        }
        let mut candidate = self.snapshot.clone().unwrap_or_default();
        if !apply_update(&mut candidate, update)? {
            return Ok(false);
        }
        // 硬上界：先给一次压缩恢复机会（磁盘可能已恢复），仍达界则拒绝追加。
        // 幂等回放（重复编号）不受上界影响：它不写任何行。
        if self.journal_lines >= MAX_LEARNING_JOURNAL_LINES {
            self.attempt_compaction();
            if self.journal_lines >= MAX_LEARNING_JOURNAL_LINES {
                return Err(PortError::Capacity);
            }
        }
        let mut line = String::from("U,");
        append_update_fields(&mut line, update);
        line.push('\n');
        self.append_line(&line)?;
        // 先提交内存状态：U 行已落盘并 sync，后续压缩失败不能回滚本次追加。
        self.snapshot = Some(candidate);
        self.journal_lines += 1;
        self.journal_ids.insert(update.outcome_id);
        self.attempt_compaction();
        Ok(true)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        validate_snapshot(snapshot)?;
        if let Err(error) = self.compact(snapshot) {
            self.record_compaction_failure(error);
            return Err(error);
        }
        self.snapshot = Some(snapshot.clone());
        self.journal_lines = 0;
        self.journal_ids.clear();
        self.consecutive_compaction_failures = 0;
        Ok(())
    }

    fn append_learning_disposition(
        &mut self,
        record: &LearningDisposition,
    ) -> Result<bool, PortError> {
        validate_disposition(record)?;
        if self.dispositions.iter().any(|existing| {
            existing.outcome_id == record.outcome_id && existing.status == record.status
        }) {
            return Ok(false);
        }
        let aborting = record.status == LearningDispositionStatus::Aborted;
        if aborting && !self.journal_ids.contains(&record.outcome_id) {
            // 候选已压缩进条目镜像：效果固化，无法撤销，需显式重写快照。
            return Err(PortError::Capacity);
        }
        if self.dispositions.len() >= MAX_LEARNING_DISPOSITIONS {
            return Err(PortError::Capacity);
        }
        let mut line = String::from("C,");
        append_disposition_fields(&mut line, record);
        line.push('\n');
        self.append_line(&line)?;
        // 追加后重新解析整个文件：让内存快照与重放语义（中止候选跳过效果、只推进水位）
        // 保持一致，避免同进程内盘上/热状态分叉。
        self.snapshot = self.read_snapshot()?;
        Ok(true)
    }

    fn learning_dispositions(&self) -> Vec<LearningDisposition> {
        self.dispositions.clone()
    }

    fn learning_compaction_health(&self) -> LearningCompactionHealth {
        LearningCompactionHealth {
            journal_lines: self.journal_lines as u64,
            compaction_failures: self.compaction_failures,
            consecutive_compaction_failures: self.consecutive_compaction_failures,
            last_failure_code: self.last_compaction_failure_code,
            at_hard_bound: self.journal_lines >= MAX_LEARNING_JOURNAL_LINES,
        }
    }

    /// 只读重读文件：只取到最后一个 `\n` 为止的完整行前缀，**不截断、不改写**。
    /// 撕裂尾行按「未落盘」处理，与加载器的截断修复语义一致但不产生写操作。
    fn learning_journal_rows(&self) -> Result<Vec<LearningJournalRow>, PortError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let bytes = std::fs::read(&self.path).map_err(|_| PortError::Io)?;
        let complete_len = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        if complete_len == 0 {
            return Ok(Vec::new());
        }
        let text = std::str::from_utf8(&bytes[..complete_len]).map_err(|_| PortError::Corrupted)?;
        let mut lines = text.lines();
        let header = lines.next().ok_or(PortError::Corrupted)?;
        if !header.starts_with(LEARNING_HEADER) {
            return Err(PortError::Corrupted);
        }
        let mut rows = Vec::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split(',').collect();
            if fields.first().copied() != Some("U") {
                continue;
            }
            let update = parse_update(&fields[1..])?;
            rows.push(LearningJournalRow {
                outcome_id: update.outcome_id,
                time_ns: update.time_ns,
                action_kind: update.action_kind,
                goal_kind: update.goal_kind,
                success: update.success,
            });
        }
        Ok(rows)
    }
}
fn apply_update(
    snapshot: &mut LearningSnapshot,
    update: &LearningUpdate,
) -> Result<bool, PortError> {
    if update.outcome_id == 0 {
        return Err(PortError::InvalidTask);
    }
    if update.outcome_id == u64::MAX {
        return Err(PortError::Corrupted);
    }
    if update.outcome_id <= snapshot.last_outcome_id {
        return Ok(false);
    }
    validate_update(update)?;
    let is_new = !snapshot.entries.iter().any(|entry| entry.key == update.key);
    if is_new {
        evict_entries(&mut snapshot.entries, DEFAULT_LEARNING_CAPACITY);
    }
    // M45.5：条目时间单调。真实进程重启后逻辑时钟会从 0 重新开始，若直接用回退的
    // `time_ns` 覆盖 `updated_at_ns`，会写出 `created_at_ns > updated_at_ns` 的条目；
    // 下一次加载时 `validate_entry` 判 `CorruptedSnapshot`，状态即不可恢复。
    // 因此 `updated_at_ns` 取「本次观测时间与既有高水位」的较大者；行内 `time_ns`
    // 保持原值，跨文件水位与审计仍按原始观测时间比对。
    let (created_at, updated_at) = match snapshot
        .entries
        .iter()
        .find(|entry| entry.key == update.key)
    {
        Some(entry) => (entry.created_at_ns, entry.updated_at_ns.max(update.time_ns)),
        None => (update.time_ns, update.time_ns),
    };
    snapshot.entries.retain(|entry| entry.key != update.key);
    snapshot.entries.push(LearningEntryState {
        key: update.key,
        action_kind: update.action_kind,
        goal_kind: update.goal_kind,
        expected_reward_bp: update.expected_reward_bp,
        fast_error_bp: update.fast_error_bp,
        slow_error_bp: update.slow_error_bp,
        attempts: update.attempts,
        created_at_ns: created_at,
        updated_at_ns: updated_at,
    });
    snapshot.updates_count = snapshot.updates_count.saturating_add(1);
    snapshot.last_outcome_id = update.outcome_id;
    snapshot.next_outcome_id = update
        .outcome_id
        .checked_add(1)
        .ok_or(PortError::Corrupted)?;
    snapshot.entries.sort_by_key(|entry| entry.key);
    Ok(true)
}

/// 有界淘汰：attempts 最少 → updated_at_ns 最旧 → key 最小，与 [`LearningLedger`] 一致。
fn evict_entries(entries: &mut Vec<LearningEntryState>, capacity: usize) {
    if capacity == 0 || entries.len() < capacity {
        return;
    }
    let victim = entries
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.attempts
                .cmp(&b.attempts)
                .then_with(|| a.updated_at_ns.cmp(&b.updated_at_ns))
                .then_with(|| a.key.cmp(&b.key))
        })
        .map(|(index, _)| index);
    if let Some(index) = victim {
        entries.remove(index);
    }
}

/// 校验 key 的 action / goal 位段与结构化字段一致。
fn key_matches(key: u32, action: ActionKind, goal: Option<GoalKind>) -> bool {
    if key >> 15 != 0 || ActionKind::from_code((key & 0x0F) as u16) != Some(action) {
        return false;
    }
    let goal_code = ((key >> 4) & 0x07) as u16;
    match goal {
        None => goal_code == GOAL_NONE_CODE,
        Some(kind) => GoalKind::from_code(goal_code) == Some(kind),
    }
}

fn validate_update(update: &LearningUpdate) -> Result<(), PortError> {
    let expected_key = pack_key(
        update.action_kind,
        update.goal_kind,
        update.threat_bp,
        update.uncertainty_bp,
        update.energy_bp,
        update.maintenance_bp,
    );
    if update.threat_bp > BP_MAX
        || update.uncertainty_bp > BP_MAX
        || update.energy_bp > BP_MAX
        || update.maintenance_bp > BP_MAX
        || update.fast_error_bp > BP_MAX
        || update.slow_error_bp > BP_MAX
        || update.expected_reward_bp < -REWARD_MAX
        || update.expected_reward_bp > REWARD_MAX
        || update.reward_bp < -REWARD_MAX
        || update.reward_bp > REWARD_MAX
        || update.attempts == 0
        || update.key != expected_key
    {
        return Err(PortError::Corrupted);
    }
    Ok(())
}

fn validate_entry_state(entry: &LearningEntryState) -> Result<(), PortError> {
    if entry.expected_reward_bp < -REWARD_MAX
        || entry.expected_reward_bp > REWARD_MAX
        || entry.fast_error_bp > BP_MAX
        || entry.slow_error_bp > BP_MAX
        || entry.attempts == 0
        || entry.created_at_ns > entry.updated_at_ns
        || !key_matches(entry.key, entry.action_kind, entry.goal_kind)
    {
        return Err(PortError::Corrupted);
    }
    Ok(())
}

fn validate_snapshot(snapshot: &LearningSnapshot) -> Result<(), PortError> {
    let expected_next = snapshot
        .last_outcome_id
        .checked_add(1)
        .ok_or(PortError::Corrupted)?;
    if snapshot.next_outcome_id != expected_next {
        return Err(PortError::Corrupted);
    }
    if snapshot.entries.len() > DEFAULT_LEARNING_CAPACITY {
        return Err(PortError::Corrupted);
    }
    let mut previous_key: Option<u32> = None;
    for entry in &snapshot.entries {
        validate_entry_state(entry)?;
        if let Some(previous) = previous_key {
            if entry.key <= previous {
                return Err(PortError::Corrupted);
            }
        }
        previous_key = Some(entry.key);
    }
    Ok(())
}

fn serialize_snapshot(snapshot: &LearningSnapshot, dispositions: &[LearningDisposition]) -> String {
    let mut text = String::new();
    text.push_str(LEARNING_HEADER);
    text.push(',');
    text.push_str(&snapshot.next_outcome_id.to_string());
    text.push(',');
    text.push_str(&snapshot.last_outcome_id.to_string());
    text.push(',');
    text.push_str(&snapshot.updates_count.to_string());
    text.push('\n');
    for entry in &snapshot.entries {
        text.push_str("E,");
        append_entry_fields(&mut text, entry);
        text.push('\n');
    }
    // 处置记录跨压缩保留：压缩只折叠 U 行，不抹掉“哪些候选被中止过”的审计痕迹。
    for record in dispositions {
        text.push_str("C,");
        append_disposition_fields(&mut text, record);
        text.push('\n');
    }
    text
}

/// 文件解析产出：快照、未压缩 `U` 行数、未压缩 `U` 行编号、处置记录。
struct ParsedFile {
    snapshot: LearningSnapshot,
    journal_lines: usize,
    journal_ids: BTreeSet<u64>,
    dispositions: Vec<LearningDisposition>,
}

/// 解析整个文件。两遍扫描：第一遍收集处置记录与已中止编号，第二遍按顺序重放
/// `E` / `U` 行（已中止候选跳过效果、只推进水位），保证追加顺序无关。
fn parse_file(text: &str) -> Result<ParsedFile, PortError> {
    let mut lines = text.lines();
    let header = lines.next().ok_or(PortError::Corrupted)?;
    let mut snapshot = LearningSnapshot::default();
    let mut journal_lines = 0_usize;
    let mut journal_ids = BTreeSet::new();

    let Some(rest) = header.strip_prefix(LEARNING_HEADER) else {
        return Err(PortError::Corrupted);
    };
    if !rest.is_empty() {
        let fields: Vec<&str> = rest.split(',').collect();
        if fields.len() != 4 || fields[0] != "" {
            return Err(PortError::Corrupted);
        }
        snapshot.next_outcome_id = parse_u64(fields[1])?;
        snapshot.last_outcome_id = parse_u64(fields[2])?;
        snapshot.updates_count = parse_u64(fields[3])?;
        let expected_next = snapshot
            .last_outcome_id
            .checked_add(1)
            .ok_or(PortError::Corrupted)?;
        if snapshot.next_outcome_id != expected_next {
            return Err(PortError::Corrupted);
        }
    }

    // 第一遍：只解析处置记录，建立已中止集合。
    let mut dispositions = Vec::new();
    let mut aborted: BTreeSet<u64> = BTreeSet::new();
    for line in text.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.first().copied() != Some("C") {
            continue;
        }
        let record = parse_disposition(&fields[1..])?;
        if record.status == LearningDispositionStatus::Aborted {
            aborted.insert(record.outcome_id);
        }
        dispositions.push(record);
    }
    // 有界化：保留最近 MAX_LEARNING_DISPOSITIONS 条，与条目淘汰同向。
    if dispositions.len() > MAX_LEARNING_DISPOSITIONS {
        let overflow = dispositions.len() - MAX_LEARNING_DISPOSITIONS;
        dispositions.drain(..overflow);
    }

    // 第二遍：按文件顺序重放条目镜像与追加更新。
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        match fields.first().copied() {
            Some("E") => {
                let entry = parse_entry(&fields[1..])?;
                if snapshot
                    .entries
                    .iter()
                    .any(|existing| existing.key == entry.key)
                {
                    return Err(PortError::Corrupted);
                }
                snapshot.entries.push(entry);
            }
            Some("U") => {
                let update = parse_update(&fields[1..])?;
                journal_lines += 1;
                journal_ids.insert(update.outcome_id);
                if aborted.contains(&update.outcome_id) {
                    // 已中止候选：原行保留供审计，效果不应用，只把水位推进到该编号。
                    advance_watermark(&mut snapshot, update.outcome_id)?;
                } else if apply_update(&mut snapshot, &update)? {
                    // 计入未压缩行数。
                }
            }
            Some("C") => {
                // 已在第一遍解析并校验。
            }
            _ => return Err(PortError::Corrupted),
        }
    }

    // 处置记录只能引用已落盘候选；引用未来编号视为损坏（fail-closed）。
    for record in &dispositions {
        if record.outcome_id > snapshot.last_outcome_id {
            return Err(PortError::Corrupted);
        }
    }

    snapshot.entries.sort_by_key(|entry| entry.key);
    Ok(ParsedFile {
        snapshot,
        journal_lines,
        journal_ids,
        dispositions,
    })
}

/// 只推进编号水位，不改条目与计数：用于已中止候选（效果撤销、编号不复用）。
fn advance_watermark(snapshot: &mut LearningSnapshot, outcome_id: u64) -> Result<(), PortError> {
    if outcome_id == 0 || outcome_id == u64::MAX {
        return Err(PortError::Corrupted);
    }
    if outcome_id <= snapshot.last_outcome_id {
        return Ok(());
    }
    snapshot.last_outcome_id = outcome_id;
    snapshot.next_outcome_id = outcome_id.checked_add(1).ok_or(PortError::Corrupted)?;
    Ok(())
}

fn validate_disposition(record: &LearningDisposition) -> Result<(), PortError> {
    if record.outcome_id == 0 {
        return Err(PortError::InvalidTask);
    }
    if record.outcome_id == u64::MAX {
        return Err(PortError::Corrupted);
    }
    let expected_key = pack_key(
        record.action_kind,
        record.goal_kind,
        record.threat_bp,
        record.uncertainty_bp,
        record.energy_bp,
        record.maintenance_bp,
    );
    if record.threat_bp > BP_MAX
        || record.uncertainty_bp > BP_MAX
        || record.energy_bp > BP_MAX
        || record.maintenance_bp > BP_MAX
        || record.reward_bp < -REWARD_MAX
        || record.reward_bp > REWARD_MAX
        || record.key != expected_key
    {
        return Err(PortError::Corrupted);
    }
    Ok(())
}

fn parse_disposition(fields: &[&str]) -> Result<LearningDisposition, PortError> {
    if fields.len() != 15 {
        return Err(PortError::Corrupted);
    }
    let outcome_id = parse_u64(fields[0])?;
    let status =
        LearningDispositionStatus::from_code(parse_u16(fields[1])?).ok_or(PortError::Corrupted)?;
    let reason =
        LearningDispositionReason::from_code(parse_u16(fields[2])?).ok_or(PortError::Corrupted)?;
    let goal_id = parse_u64(fields[3])?;
    let action_kind = ActionKind::from_code(parse_u16(fields[4])?).ok_or(PortError::Corrupted)?;
    let goal_kind = parse_goal(fields[5])?;
    let threat_bp = parse_u16(fields[6])?;
    let uncertainty_bp = parse_u16(fields[7])?;
    let energy_bp = parse_u16(fields[8])?;
    let maintenance_bp = parse_u16(fields[9])?;
    let reward_bp = parse_i32(fields[10])?;
    let success = match fields[11] {
        "1" => true,
        "0" => false,
        _ => return Err(PortError::Corrupted),
    };
    let key = parse_u32(fields[12])?;
    let evidence = parse_u64(fields[13])?;
    let time_ns = parse_u64(fields[14])?;
    let record = LearningDisposition {
        outcome_id,
        status,
        reason,
        goal_id,
        action_kind,
        goal_kind,
        threat_bp,
        uncertainty_bp,
        energy_bp,
        maintenance_bp,
        reward_bp,
        success,
        key,
        evidence,
        time_ns,
    };
    validate_disposition(&record)?;
    Ok(record)
}

fn append_disposition_fields(out: &mut String, record: &LearningDisposition) {
    out.push_str(&record.outcome_id.to_string());
    push_field(out, record.status.code());
    push_field(out, record.reason.code());
    push_field(out, record.goal_id);
    push_field(out, record.action_kind.code());
    push_field(
        out,
        record
            .goal_kind
            .map(GoalKind::code)
            .unwrap_or(GOAL_NONE_CODE),
    );
    push_field(out, record.threat_bp);
    push_field(out, record.uncertainty_bp);
    push_field(out, record.energy_bp);
    push_field(out, record.maintenance_bp);
    push_field(out, record.reward_bp);
    push_field(out, u16::from(record.success));
    push_field(out, record.key);
    push_field(out, record.evidence);
    push_field(out, record.time_ns);
}

fn parse_entry(fields: &[&str]) -> Result<LearningEntryState, PortError> {
    if fields.len() != 9 {
        return Err(PortError::Corrupted);
    }
    let key = parse_u32(fields[0])?;
    let action_kind = ActionKind::from_code(parse_u16(fields[1])?).ok_or(PortError::Corrupted)?;
    let goal_kind = parse_goal(fields[2])?;
    let expected_reward_bp = parse_i32(fields[3])?;
    let fast_error_bp = parse_u16(fields[4])?;
    let slow_error_bp = parse_u16(fields[5])?;
    let attempts = parse_u32(fields[6])?;
    let created_at_ns = parse_u64(fields[7])?;
    let updated_at_ns = parse_u64(fields[8])?;
    if expected_reward_bp < -REWARD_MAX
        || expected_reward_bp > REWARD_MAX
        || fast_error_bp > BP_MAX
        || slow_error_bp > BP_MAX
        || attempts == 0
    {
        return Err(PortError::Corrupted);
    }
    Ok(LearningEntryState {
        key,
        action_kind,
        goal_kind,
        expected_reward_bp,
        fast_error_bp,
        slow_error_bp,
        attempts,
        created_at_ns,
        updated_at_ns,
    })
}

fn parse_update(fields: &[&str]) -> Result<LearningUpdate, PortError> {
    if fields.len() != 15 {
        return Err(PortError::Corrupted);
    }
    let outcome_id = parse_u64(fields[0])?;
    let time_ns = parse_u64(fields[1])?;
    let action_kind = ActionKind::from_code(parse_u16(fields[2])?).ok_or(PortError::Corrupted)?;
    let goal_kind = parse_goal(fields[3])?;
    let threat_bp = parse_u16(fields[4])?;
    let uncertainty_bp = parse_u16(fields[5])?;
    let energy_bp = parse_u16(fields[6])?;
    let maintenance_bp = parse_u16(fields[7])?;
    let reward_bp = parse_i32(fields[8])?;
    let success = match fields[9] {
        "1" => true,
        "0" => false,
        _ => return Err(PortError::Corrupted),
    };
    let expected_reward_bp = parse_i32(fields[10])?;
    let fast_error_bp = parse_u16(fields[11])?;
    let slow_error_bp = parse_u16(fields[12])?;
    let attempts = parse_u32(fields[13])?;
    let key = parse_u32(fields[14])?;
    let update = LearningUpdate {
        outcome_id,
        time_ns,
        action_kind,
        goal_kind,
        threat_bp,
        uncertainty_bp,
        energy_bp,
        maintenance_bp,
        reward_bp,
        success,
        key,
        expected_reward_bp,
        fast_error_bp,
        slow_error_bp,
        attempts,
    };
    validate_update(&update)?;
    Ok(update)
}

fn parse_goal(code: &str) -> Result<Option<GoalKind>, PortError> {
    let code = parse_u16(code)?;
    match code {
        GOAL_NONE_CODE => Ok(None),
        _ => GoalKind::from_code(code)
            .map(Some)
            .ok_or(PortError::Corrupted),
    }
}

fn append_entry_fields(out: &mut String, entry: &LearningEntryState) {
    out.push_str(&entry.key.to_string());
    push_field(out, entry.action_kind.code());
    push_field(
        out,
        entry
            .goal_kind
            .map(GoalKind::code)
            .unwrap_or(GOAL_NONE_CODE),
    );
    push_field(out, entry.expected_reward_bp);
    push_field(out, entry.fast_error_bp);
    push_field(out, entry.slow_error_bp);
    push_field(out, entry.attempts);
    push_field(out, entry.created_at_ns);
    push_field(out, entry.updated_at_ns);
}

fn append_update_fields(out: &mut String, update: &LearningUpdate) {
    out.push_str(&update.outcome_id.to_string());
    push_field(out, update.time_ns);
    push_field(out, update.action_kind.code());
    push_field(
        out,
        update
            .goal_kind
            .map(GoalKind::code)
            .unwrap_or(GOAL_NONE_CODE),
    );
    push_field(out, update.threat_bp);
    push_field(out, update.uncertainty_bp);
    push_field(out, update.energy_bp);
    push_field(out, update.maintenance_bp);
    push_field(out, update.reward_bp);
    push_field(out, u16::from(update.success));
    push_field(out, update.expected_reward_bp);
    push_field(out, update.fast_error_bp);
    push_field(out, update.slow_error_bp);
    push_field(out, update.attempts);
    push_field(out, update.key);
}

fn push_field<T: std::fmt::Display>(out: &mut String, value: T) {
    out.push(',');
    out.push_str(&value.to_string());
}

fn parse_u16(value: &str) -> Result<u16, PortError> {
    value.parse().map_err(|_| PortError::Corrupted)
}

fn parse_u32(value: &str) -> Result<u32, PortError> {
    value.parse().map_err(|_| PortError::Corrupted)
}

fn parse_u64(value: &str) -> Result<u64, PortError> {
    value.parse().map_err(|_| PortError::Corrupted)
}

fn parse_i32(value: &str) -> Result<i32, PortError> {
    value.parse().map_err(|_| PortError::Corrupted)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PortError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|_| PortError::Io)?;
        }
    }
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut temp_name = path.as_os_str().to_os_string();
    temp_name.push(format!(".tmp-{}-{counter}", std::process::id()));
    let temp_path = PathBuf::from(temp_name);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp_path)
        .map_err(|_| PortError::Io)?;
    file.write_all(bytes).map_err(|_| PortError::Io)?;
    file.sync_all().map_err(|_| PortError::Io)?;
    drop(file);
    // rename 跨平台均具备目标替换语义（Windows 走 MoveFileEx 替换标志），
    // 先删目标会在删除与 rename 之间留出非原子窗口，故不前置 remove。
    if std::fs::rename(&temp_path, path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(PortError::Io);
    }
    Ok(())
}

fn truncate_and_sync(path: &Path, len: u64) -> Result<(), PortError> {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|_| PortError::Io)?;
    file.set_len(len).map_err(|_| PortError::Io)?;
    file.sync_data().map_err(|_| PortError::Io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision::ActionKind;
    use crate::goal::GoalKind;
    use crate::learning::{pack_key, LearningFeedback, LearningLedger, DEFAULT_LEARNING_CAPACITY};

    fn build_update(outcome_id: u64) -> LearningUpdate {
        let mut ledger = LearningLedger::with_capacity(8).unwrap();
        let feedback = LearningFeedback {
            outcome_id,
            time_ns: outcome_id * 10,
            action_kind: ActionKind::AdvanceGoal,
            goal_kind: Some(GoalKind::Resource),
            threat_bp: 1_000,
            uncertainty_bp: 2_000,
            energy_bp: 3_000,
            maintenance_bp: 4_000,
            reward_bp: 6_000,
            success: true,
        };
        let applied = ledger.apply(&feedback).unwrap();
        applied.update.expect("applied update")
    }

    /// 手工构造合法且 key 互不相同的更新，用于容量有界性测试。
    fn manual_update(outcome_id: u64, index: usize) -> LearningUpdate {
        let action = ActionKind::from_code((index % 8) as u16).expect("action code");
        let goal_code = ((index / 8) % 6) as u16;
        let goal_kind = match goal_code {
            5 => None,
            code => Some(GoalKind::from_code(code).expect("goal code")),
        };
        let threat_bp = (((index / 48) % 4) * 2_500) as u16;
        let uncertainty_bp = (((index / 192) % 4) * 2_500) as u16;
        let energy_bp = 0;
        let maintenance_bp = 0;
        let key = pack_key(
            action,
            goal_kind,
            threat_bp,
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
        );
        LearningUpdate {
            outcome_id,
            time_ns: outcome_id * 10,
            action_kind: action,
            goal_kind,
            threat_bp,
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
            reward_bp: 0,
            success: true,
            key,
            expected_reward_bp: 0,
            fast_error_bp: 5_000,
            slow_error_bp: 5_000,
            attempts: 1,
        }
    }

    #[test]
    fn in_memory_round_trip_is_idempotent() {
        let mut store = InMemoryLearningStore::new();
        let update = build_update(1);
        assert!(store.append_learning_update(&update).unwrap());
        assert!(!store.append_learning_update(&update).unwrap());
        let snapshot = store.load_learning().unwrap().unwrap();
        assert_eq!(snapshot.updates_count, 1);
        assert_eq!(snapshot.last_outcome_id, 1);
        assert_eq!(snapshot.next_outcome_id, 2);
        assert_eq!(snapshot.entries.len(), 1);
    }

    #[test]
    fn file_store_reopens_and_replays_updates() {
        let path = temp_path("learning");
        {
            let mut store = FileLearningStore::new(&path).unwrap();
            store.append_learning_update(&build_update(1)).unwrap();
            store.append_learning_update(&build_update(2)).unwrap();
        }
        let reopened = FileLearningStore::new(&path).unwrap();
        let snapshot = reopened.snapshot().unwrap();
        assert_eq!(snapshot.updates_count, 2);
        assert_eq!(snapshot.last_outcome_id, 2);
        assert_eq!(snapshot.next_outcome_id, 3);
        assert_eq!(snapshot.entries.len(), 1);

        // 幂等回放：旧编号返回 false，不增计数。
        let mut mut_store = reopened;
        assert!(!mut_store.append_learning_update(&build_update(1)).unwrap());
        assert_eq!(mut_store.snapshot().unwrap().updates_count, 2);
        assert_eq!(mut_store.snapshot().unwrap().last_outcome_id, 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn journal_compacts_after_threshold_and_stays_bounded() {
        let path = temp_path("learning-compact");
        let mut store = FileLearningStore::new(&path).unwrap();
        for id in 1..=COMPACT_JOURNAL_LINES {
            store
                .append_learning_update(&build_update(id as u64))
                .unwrap();
        }
        assert!(store.journal_lines() <= COMPACT_JOURNAL_LINES);
        let raw = std::fs::read_to_string(&path).unwrap();
        let u_lines = raw.lines().filter(|line| line.starts_with("U,")).count();
        let e_lines = raw.lines().filter(|line| line.starts_with("E,")).count();
        assert_eq!(u_lines, 0, "compact 后不应残留 U 行");
        assert_eq!(e_lines, 1, "单一情境条目镜像");
        assert!(raw.starts_with(LEARNING_HEADER));

        let snapshot = store.snapshot().unwrap();
        assert_eq!(snapshot.updates_count, COMPACT_JOURNAL_LINES as u64);
        assert_eq!(snapshot.last_outcome_id, COMPACT_JOURNAL_LINES as u64);
        assert_eq!(snapshot.next_outcome_id, COMPACT_JOURNAL_LINES as u64 + 1);
        drop(store);

        // 重启后编号水位与计数正确恢复。
        let reopened = FileLearningStore::new(&path).unwrap();
        let snapshot = reopened.snapshot().unwrap();
        assert_eq!(snapshot.last_outcome_id, COMPACT_JOURNAL_LINES as u64);
        assert_eq!(snapshot.next_outcome_id, COMPACT_JOURNAL_LINES as u64 + 1);
        assert_eq!(snapshot.updates_count, COMPACT_JOURNAL_LINES as u64);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn compact_failure_is_retained_and_retried_on_next_append() {
        let path = temp_path("learning-compact-fail");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.fail_compact = true;
        for id in 1..=COMPACT_JOURNAL_LINES + 1 {
            assert!(store
                .append_learning_update(&build_update(id as u64))
                .unwrap());
        }
        // 内存已提交；压缩失败保留 U 行与高水位日志计数。
        assert_eq!(
            store.snapshot().unwrap().last_outcome_id,
            COMPACT_JOURNAL_LINES as u64 + 1
        );
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.lines().filter(|line| line.starts_with("U,")).count() >= COMPACT_JOURNAL_LINES);
        assert!(store.journal_lines() >= COMPACT_JOURNAL_LINES);

        // 恢复压缩能力后，下一次追加触发成功压缩，U 行被清理。
        store.fail_compact = false;
        store
            .append_learning_update(&build_update(COMPACT_JOURNAL_LINES as u64 + 2))
            .unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().filter(|line| line.starts_with("U,")).count(), 0);
        assert_eq!(store.journal_lines(), 0);
        drop(store);

        let reopened = FileLearningStore::new(&path).unwrap();
        assert_eq!(
            reopened.snapshot().unwrap().last_outcome_id,
            COMPACT_JOURNAL_LINES as u64 + 2
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn snapshot_replace_is_atomic_and_reloads() {
        let path = temp_path("learning-snap");
        let mut ledger = LearningLedger::with_capacity(8).unwrap();
        ledger
            .apply(&LearningFeedback {
                outcome_id: 1,
                time_ns: 10,
                action_kind: ActionKind::Observe,
                goal_kind: Some(GoalKind::Safety),
                threat_bp: 500,
                uncertainty_bp: 500,
                energy_bp: 500,
                maintenance_bp: 500,
                reward_bp: -2_000,
                success: false,
            })
            .unwrap();
        let snapshot = ledger.snapshot();

        {
            let mut store = FileLearningStore::new(&path).unwrap();
            store.replace_learning_snapshot(&snapshot).unwrap();
        }
        let reopened = FileLearningStore::new(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap(), &snapshot);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn torn_tail_is_truncated_while_bad_line_is_corrupted() {
        let path = temp_path("learning-torn");
        {
            let mut store = FileLearningStore::new(&path).unwrap();
            store.append_learning_update(&build_update(1)).unwrap();
        }
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"U,999,incomplete").unwrap();
        drop(file);
        let reopened = FileLearningStore::new(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap().updates_count, 1);
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .ends_with("incomplete"));
        drop(reopened);

        std::fs::write(&path, "FASTI-LEARNING-V1\nU,1,not,a,valid,line\n").unwrap();
        assert_eq!(
            FileLearningStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn torn_first_header_is_reinitialized_before_append() {
        let path = temp_path("learning-torn-header");
        std::fs::write(&path, b"FASTI-LEAR").unwrap();
        {
            let mut store = FileLearningStore::new(&path).unwrap();
            assert!(store.snapshot().is_none());
            assert!(store.append_learning_update(&build_update(1)).unwrap());
        }
        let reopened = FileLearningStore::new(&path).unwrap();
        let snapshot = reopened.snapshot().unwrap();
        assert_eq!(snapshot.last_outcome_id, 1);
        assert_eq!(snapshot.next_outcome_id, 2);
        assert_eq!(snapshot.updates_count, 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn header_with_max_last_outcome_is_corrupted() {
        let path = temp_path("learning-max-header");
        let max = u64::MAX;
        std::fs::write(&path, format!("{LEARNING_HEADER},{max},{max},0\n")).unwrap();
        assert_eq!(
            FileLearningStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zero_outcome_is_rejected() {
        let mut store = InMemoryLearningStore::new();
        let mut update = build_update(1);
        update.outcome_id = 0;
        assert_eq!(
            store.append_learning_update(&update),
            Err(PortError::InvalidTask)
        );
    }

    #[test]
    fn entries_are_bounded_when_many_distinct_keys_arrive() {
        let mut store = InMemoryLearningStore::new();
        let total = DEFAULT_LEARNING_CAPACITY + 1;
        for index in 0..total {
            store
                .append_learning_update(&manual_update(index as u64 + 1, index))
                .unwrap();
        }
        let snapshot = store.load_learning().unwrap().unwrap();
        assert_eq!(snapshot.entries.len(), DEFAULT_LEARNING_CAPACITY);
        assert_eq!(snapshot.updates_count, total as u64);

        // 文件存储同样有界。
        let path = temp_path("learning-bound");
        let mut file_store = FileLearningStore::new(&path).unwrap();
        for index in 0..total {
            file_store
                .append_learning_update(&manual_update(index as u64 + 1, index))
                .unwrap();
        }
        let file_snapshot = file_store.snapshot().unwrap();
        assert_eq!(file_snapshot.entries.len(), DEFAULT_LEARNING_CAPACITY);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn loaded_snapshot_restores_into_ledger_without_reorder() {
        let mut store = InMemoryLearningStore::new();
        for index in 0..5 {
            store
                .append_learning_update(&manual_update(index as u64 + 1, index))
                .unwrap();
        }
        let snapshot = store.load_learning().unwrap().unwrap();
        let mut ledger = LearningLedger::with_capacity(DEFAULT_LEARNING_CAPACITY).unwrap();
        assert_eq!(ledger.restore(snapshot).unwrap(), 5);

        // 文件存储经重启后同样可直接 restore。
        let path = temp_path("learning-restore");
        {
            let mut file_store = FileLearningStore::new(&path).unwrap();
            for index in 0..5 {
                file_store
                    .append_learning_update(&manual_update(index as u64 + 1, index))
                    .unwrap();
            }
        }
        let reopened = FileLearningStore::new(&path).unwrap();
        let file_snapshot = reopened.snapshot().unwrap().clone();
        let mut ledger2 = LearningLedger::with_capacity(DEFAULT_LEARNING_CAPACITY).unwrap();
        assert_eq!(ledger2.restore(file_snapshot).unwrap(), 5);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn replace_rejects_snapshot_with_out_of_range_entry() {
        let mut store = InMemoryLearningStore::new();
        let mut snapshot = LearningSnapshot::default();
        snapshot.entries.push(LearningEntryState {
            key: pack_key(ActionKind::Observe, None, 0, 0, 0, 0),
            action_kind: ActionKind::Observe,
            goal_kind: None,
            expected_reward_bp: 99_999,
            fast_error_bp: 5_000,
            slow_error_bp: 5_000,
            attempts: 1,
            created_at_ns: 1,
            updated_at_ns: 1,
        });
        assert_eq!(
            store.replace_learning_snapshot(&snapshot),
            Err(PortError::Corrupted)
        );
        assert!(store.snapshot().is_none());

        snapshot.entries[0].expected_reward_bp = 0;
        snapshot.entries[0].key |= 1 << 15;
        assert_eq!(
            store.replace_learning_snapshot(&snapshot),
            Err(PortError::Corrupted)
        );
        assert!(store.snapshot().is_none());
    }

    fn temp_path(tag: &str) -> PathBuf {
        PathBuf::from(std::env::temp_dir()).join(format!(
            "fasti-{}-{}-{}.jsonl",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    /// 手工拼一条旧格式 `U` 行（key 由四区水位推导，保证 `validate_update` 通过）。
    fn legacy_update_line(outcome_id: u64) -> String {
        let key = pack_key(
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            1_000,
            2_000,
            3_000,
            4_000,
        );
        format!(
            "U,{outcome_id},{},1,0,1000,2000,3000,4000,6000,1,0,5000,5000,1,{key}",
            outcome_id * 10
        )
    }

    /// 与 `build_update` 同一情境的处置记录（key 由四区水位推导）。
    fn disposition(outcome_id: u64, status: LearningDispositionStatus) -> LearningDisposition {
        let action_kind = ActionKind::AdvanceGoal;
        let goal_kind = Some(GoalKind::Resource);
        let (threat_bp, uncertainty_bp, energy_bp, maintenance_bp) = (1_000, 2_000, 3_000, 4_000);
        LearningDisposition {
            outcome_id,
            status,
            reason: LearningDispositionReason::CandidateMismatch,
            goal_id: 1,
            action_kind,
            goal_kind,
            threat_bp,
            uncertainty_bp,
            energy_bp,
            maintenance_bp,
            reward_bp: 6_000,
            success: true,
            key: pack_key(
                action_kind,
                goal_kind,
                threat_bp,
                uncertainty_bp,
                energy_bp,
                maintenance_bp,
            ),
            evidence: 42,
            time_ns: outcome_id * 10,
        }
    }

    #[test]
    fn aborted_candidate_keeps_its_line_but_drops_effect_and_advances_watermark() {
        let path = temp_path("learning-abort");
        let mut store = FileLearningStore::new(&path).unwrap();
        assert!(store.append_learning_update(&build_update(1)).unwrap());
        assert!(store.append_learning_update(&build_update(2)).unwrap());
        let before = store.snapshot().unwrap().clone();
        assert_eq!(before.updates_count, 2);

        // 中止候选 2：效果撤销、水位仍推进到 2、计数回落到 1。
        assert!(store
            .append_learning_disposition(&disposition(2, LearningDispositionStatus::Aborted))
            .unwrap());
        let after = store.snapshot().unwrap().clone();
        assert_eq!(after.last_outcome_id, 2, "水位推进到被中止编号");
        assert_eq!(after.next_outcome_id, 3, "编号不复用");
        assert_eq!(after.updates_count, 1, "被中止候选不计入成功应用次数");
        let mut reference = InMemoryLearningStore::new();
        reference.append_learning_update(&build_update(1)).unwrap();
        assert_eq!(
            after.entries,
            reference.snapshot().unwrap().entries,
            "中止后条目等于只应用候选 1：被中止候选的效果已撤销"
        );

        // 原候选行仍在文件里（审计可见），处置行已追加。
        let raw = std::fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().filter(|line| line.starts_with("U,")).count(), 2);
        assert_eq!(raw.lines().filter(|line| line.starts_with("C,")).count(), 1);

        // 后续更新使用新编号，不再撞上被中止候选。
        assert!(store.append_learning_update(&build_update(3)).unwrap());
        assert_eq!(store.snapshot().unwrap().last_outcome_id, 3);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn aborted_candidate_replays_identically_after_reopen() {
        let path = temp_path("learning-abort-reopen");
        let expected = {
            let mut store = FileLearningStore::new(&path).unwrap();
            store.append_learning_update(&build_update(1)).unwrap();
            store.append_learning_update(&build_update(2)).unwrap();
            store
                .append_learning_disposition(&disposition(2, LearningDispositionStatus::Aborted))
                .unwrap();
            store.append_learning_update(&build_update(3)).unwrap();
            store.snapshot().unwrap().clone()
        };

        let reopened = FileLearningStore::new(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap(), &expected, "重放语义一致");
        let records = reopened.learning_dispositions();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].outcome_id, 2);
        assert_eq!(records[0].status, LearningDispositionStatus::Aborted);
        assert_eq!(
            records[0].key,
            disposition(2, LearningDispositionStatus::Aborted).key
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn in_memory_abort_matches_file_semantics() {
        let mut store = InMemoryLearningStore::new();
        store.append_learning_update(&build_update(1)).unwrap();
        store.append_learning_update(&build_update(2)).unwrap();
        store
            .append_learning_disposition(&disposition(2, LearningDispositionStatus::Aborted))
            .unwrap();
        let snapshot = store.snapshot().unwrap().clone();
        assert_eq!(snapshot.last_outcome_id, 2);
        assert_eq!(snapshot.next_outcome_id, 3);
        assert_eq!(snapshot.updates_count, 1);
        assert_eq!(store.learning_dispositions().len(), 1);
    }

    #[test]
    fn aborting_a_compacted_candidate_is_rejected() {
        let path = temp_path("learning-abort-compacted");
        let mut store = FileLearningStore::new(&path).unwrap();
        for id in 1..=COMPACT_JOURNAL_LINES {
            store
                .append_learning_update(&build_update(id as u64))
                .unwrap();
        }
        // 压缩后 U 行已折叠进条目镜像：候选效果固化，无法撤销。
        assert_eq!(
            store.append_learning_disposition(&disposition(1, LearningDispositionStatus::Aborted)),
            Err(PortError::Capacity)
        );
        assert!(store.learning_dispositions().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn dispositions_are_idempotent_and_bounded() {
        let mut store = InMemoryLearningStore::new();
        store.append_learning_update(&build_update(1)).unwrap();
        let prepared = disposition(1, LearningDispositionStatus::Prepared);
        assert!(store.append_learning_disposition(&prepared).unwrap());
        assert!(
            !store.append_learning_disposition(&prepared).unwrap(),
            "同编号同状态幂等"
        );
        for id in 2..=MAX_LEARNING_DISPOSITIONS as u64 {
            store
                .append_learning_disposition(&disposition(id, LearningDispositionStatus::Prepared))
                .unwrap();
        }
        assert_eq!(
            store.append_learning_disposition(&disposition(
                MAX_LEARNING_DISPOSITIONS as u64 + 1,
                LearningDispositionStatus::Prepared
            )),
            Err(PortError::Capacity),
            "达到硬上界后拒绝追加，不静默丢弃"
        );
    }

    #[test]
    fn malformed_disposition_line_is_corrupted() {
        let path = temp_path("learning-bad-disposition");
        std::fs::write(
            &path,
            format!("{LEARNING_HEADER}\n{}\nC,1,0\n", legacy_update_line(1)),
        )
        .unwrap();
        assert_eq!(
            FileLearningStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn disposition_referencing_future_outcome_is_corrupted() {
        let path = temp_path("learning-future-disposition");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.append_learning_update(&build_update(1)).unwrap();
        drop(store);
        let mut raw = std::fs::read_to_string(&path).unwrap();
        let key = pack_key(
            ActionKind::AdvanceGoal,
            Some(GoalKind::Resource),
            1_000,
            2_000,
            3_000,
            4_000,
        );
        raw.push_str(&format!(
            "C,9,0,2,1,1,0,1000,2000,3000,4000,6000,1,{key},42,90\n"
        ));
        std::fs::write(&path, raw).unwrap();
        assert_eq!(
            FileLearningStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn legacy_file_without_dispositions_loads_unchanged() {
        // 旧文件（无 C 行）→ 新二进制：行为完全不变。
        let path = temp_path("learning-legacy");
        std::fs::write(
            &path,
            format!("{LEARNING_HEADER}\n{}\n", legacy_update_line(1)),
        )
        .unwrap();
        let store = FileLearningStore::new(&path).unwrap();
        let snapshot = store.snapshot().unwrap();
        assert_eq!(snapshot.last_outcome_id, 1);
        assert_eq!(snapshot.next_outcome_id, 2);
        assert_eq!(snapshot.updates_count, 1);
        assert!(store.learning_dispositions().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unknown_prefix_still_fails_closed() {
        // 兼容方向断言：新行类型对旧加载器 fail-closed（同一条未知前缀分支）。
        let path = temp_path("learning-unknown-prefix");
        std::fs::write(&path, format!("{LEARNING_HEADER}\nX,1,2,3\n")).unwrap();
        assert_eq!(
            FileLearningStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sustained_compaction_failure_counts_up_and_stops_at_the_hard_bound() {
        let path = temp_path("learning-hard-bound");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.fail_compact = true;
        for id in 1..=MAX_LEARNING_JOURNAL_LINES as u64 {
            assert!(store.append_learning_update(&build_update(id)).unwrap());
        }
        // 每个超阈值追加都重试一次压缩并失败：计数递增、原因 code 只读可见。
        let expected_failures = (MAX_LEARNING_JOURNAL_LINES - COMPACT_JOURNAL_LINES + 1) as u64;
        let health = store.learning_compaction_health();
        assert_eq!(health.journal_lines, MAX_LEARNING_JOURNAL_LINES as u64);
        assert!(health.at_hard_bound);
        assert_eq!(health.compaction_failures, expected_failures);
        assert_eq!(health.consecutive_compaction_failures, expected_failures);
        assert_eq!(health.last_failure_code, PortError::Io.code());

        // 达界后拒绝追加：fail-closed，不写第二个 U 行、不推进水位。
        let next = MAX_LEARNING_JOURNAL_LINES as u64 + 1;
        assert_eq!(
            store.append_learning_update(&build_update(next)).err(),
            Some(PortError::Capacity)
        );
        let raw = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            raw.lines().filter(|line| line.starts_with("U,")).count(),
            MAX_LEARNING_JOURNAL_LINES,
            "拒绝路径不得写出第二个 U 行"
        );
        assert_eq!(
            store.snapshot().unwrap().last_outcome_id,
            MAX_LEARNING_JOURNAL_LINES as u64
        );
        // 恢复机会已用掉一次：计数继续递增，journal 仍被上界钉住。
        let health = store.learning_compaction_health();
        assert_eq!(health.compaction_failures, expected_failures + 1);
        assert_eq!(health.journal_lines, MAX_LEARNING_JOURNAL_LINES as u64);

        // 幂等回放不受上界影响：重复编号不写任何行。
        assert!(!store.append_learning_update(&build_update(1)).unwrap());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn hard_bound_recovers_on_the_next_append_after_the_disk_heals() {
        let path = temp_path("learning-hard-bound-heal");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.fail_compact = true;
        for id in 1..=MAX_LEARNING_JOURNAL_LINES as u64 {
            assert!(store.append_learning_update(&build_update(id)).unwrap());
        }
        assert!(store.learning_compaction_health().at_hard_bound);

        // 磁盘恢复：达界时先给一次压缩机会，压缩成功后追加照常进行（上界不是死锁）。
        store.fail_compact = false;
        let next = MAX_LEARNING_JOURNAL_LINES as u64 + 1;
        assert!(store.append_learning_update(&build_update(next)).unwrap());
        let health = store.learning_compaction_health();
        assert_eq!(health.journal_lines, 1, "压缩成功清空 journal");
        assert!(!health.at_hard_bound);
        assert_eq!(health.consecutive_compaction_failures, 0, "连续失败清零");
        assert!(health.compaction_failures > 0, "历史失败计数保留");
        let raw = std::fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().filter(|line| line.starts_with("U,")).count(), 1);
        assert_eq!(store.snapshot().unwrap().last_outcome_id, next);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_hard_bound_survives_a_reopen() {
        let path = temp_path("learning-hard-bound-reopen");
        {
            let mut store = FileLearningStore::new(&path).unwrap();
            store.fail_compact = true;
            for id in 1..=MAX_LEARNING_JOURNAL_LINES as u64 {
                assert!(store.append_learning_update(&build_update(id)).unwrap());
            }
        }
        // 重启后按文件实际 U 行数重算：磁盘仍坏时上界不能靠重启绕过。
        let mut reopened = FileLearningStore::new(&path).unwrap();
        let health = reopened.learning_compaction_health();
        assert_eq!(health.journal_lines, MAX_LEARNING_JOURNAL_LINES as u64);
        assert!(health.at_hard_bound);
        assert_eq!(
            health.compaction_failures, 0,
            "失败计数是本实例的，不跨重启"
        );
        reopened.fail_compact = true;
        assert_eq!(
            reopened
                .append_learning_update(&build_update(MAX_LEARNING_JOURNAL_LINES as u64 + 1))
                .err(),
            Some(PortError::Capacity)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn snapshot_replace_failure_is_counted_and_cleared_on_success() {
        let path = temp_path("learning-replace-fail");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.append_learning_update(&build_update(1)).unwrap();
        let snapshot = store.snapshot().unwrap().clone();

        store.fail_compact = true;
        assert_eq!(
            store.replace_learning_snapshot(&snapshot).err(),
            Some(PortError::Io)
        );
        let health = store.learning_compaction_health();
        assert_eq!(health.compaction_failures, 1);
        assert_eq!(health.consecutive_compaction_failures, 1);
        assert_eq!(health.last_failure_code, PortError::Io.code());
        assert_eq!(health.journal_lines, 1, "替换失败不丢已追加的 journal 计数");

        store.fail_compact = false;
        store.replace_learning_snapshot(&snapshot).unwrap();
        let health = store.learning_compaction_health();
        assert_eq!(health.compaction_failures, 1, "累计计数不清零");
        assert_eq!(health.consecutive_compaction_failures, 0, "连续失败清零");
        assert_eq!(health.journal_lines, 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn in_memory_health_reports_the_journal_without_failures() {
        let mut store = InMemoryLearningStore::new();
        store.append_learning_update(&build_update(1)).unwrap();
        store.append_learning_update(&build_update(2)).unwrap();
        let health = store.learning_compaction_health();
        assert_eq!(health.journal_lines, 2);
        assert_eq!(health.compaction_failures, 0);
        assert_eq!(health.consecutive_compaction_failures, 0);
        assert_eq!(health.last_failure_code, 0);
        assert!(!health.at_hard_bound);
    }

    #[test]
    fn compaction_health_adds_no_line_type_to_the_file() {
        // 可观测性只走只读健康度与计数，不新增行类型：文件格式与旧二进制兼容面不变。
        let path = temp_path("learning-health-format");
        let mut store = FileLearningStore::new(&path).unwrap();
        store.fail_compact = true;
        for id in 1..=COMPACT_JOURNAL_LINES as u64 + 1 {
            assert!(store.append_learning_update(&build_update(id)).unwrap());
        }
        assert!(store.learning_compaction_health().compaction_failures > 0);
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.lines().next().unwrap().starts_with(LEARNING_HEADER));
        for line in raw.lines().skip(1) {
            let prefix = line.split(',').next().unwrap();
            assert!(
                matches!(prefix, "E" | "U" | "C"),
                "压缩健康度不得引入新行类型：{prefix}"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    /// M45.5：真实进程重启后逻辑时钟从 0 重新开始，同 key 的后续观测时间可能小于既有
    /// `created_at_ns`。重放不得产出 `created_at_ns > updated_at_ns` 的条目，否则下次
    /// 加载会被 `validate_entry` 判 `CorruptedSnapshot`，状态不可恢复。
    #[test]
    fn regressed_clock_updates_stay_restorable() {
        let path = temp_path("regressed-clock");
        let mut first = manual_update(1, 0);
        first.time_ns = 1_000_000_000;
        let mut second = manual_update(2, 0);
        second.time_ns = 40_000_000;
        assert_eq!(first.key, second.key, "两次观测必须落在同一个情境 key");

        let mut store = FileLearningStore::new(&path).unwrap();
        assert!(store.append_learning_update(&first).unwrap());
        assert!(store.append_learning_update(&second).unwrap());
        drop(store);

        let reopened = FileLearningStore::new(&path).unwrap();
        let snapshot = reopened
            .snapshot()
            .cloned()
            .expect("reopened store keeps a snapshot");
        assert_eq!(snapshot.entries.len(), 1);
        let entry = &snapshot.entries[0];
        assert!(entry.created_at_ns <= entry.updated_at_ns);
        assert_eq!(entry.created_at_ns, 1_000_000_000);
        assert_eq!(entry.updated_at_ns, 1_000_000_000);

        let mut ledger = LearningLedger::new();
        assert!(
            ledger.restore(snapshot).is_ok(),
            "回退时钟写出的 journal 必须仍可恢复"
        );
        let _ = std::fs::remove_file(&path);
    }
}
