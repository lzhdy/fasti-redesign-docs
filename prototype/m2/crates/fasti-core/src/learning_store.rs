//! 学习模块的持久化端口：内存实现与有界文件实现。
//!
//! 文件格式（文本行，UTF-8，LF 结尾）：
//! - 首行 `FASTI-LEARNING-V1`（纯追加日志形态）或
//!   `FASTI-LEARNING-V1,<next_outcome_id>,<last_outcome_id>,<updates_count>`（快照形态）；
//! - `E,<key>,<action>,<goal>,<expected>,<fast>,<slow>,<attempts>,<created>,<updated>`：条目镜像；
//! - `U,<outcome>,<time>,<action>,<goal>,<threat>,<uncertainty>,<energy>,<maintenance>,<reward>,<success>,<expected>,<fast>,<slow>,<attempts>`：追加更新。
//!
//! 追加按行同步；快照替换 / 压缩走临时文件 + 原子 rename；加载时裁掉未完成的撕裂尾行，
//! 完整但解析失败的行一律报 [`PortError::Corrupted`]。`outcome_id` 单调递增，
//! 重复判定仅看 `id <= last_outcome_id`，不维护全量 ID 集合。追加日志达到
//! [`COMPACT_JOURNAL_LINES`] 阈值后自动压缩为 header + 条目镜像，磁盘历史保持有界。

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

/// 学习持久化端口。
pub trait LearningStorePort {
    /// 读取当前快照；尚无数据时返回 `Ok(None)`。
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError>;

    /// 追加一条学习更新。重复 `outcome_id`（<= last）幂等返回 `Ok(false)`，不重复写入。
    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError>;

    /// 原子整体替换快照（压缩 / 检查点）。
    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError>;
}

/// 纯内存学习存储，用于测试与无持久化部署。
#[derive(Clone, Debug)]
pub struct InMemoryLearningStore {
    snapshot: Option<LearningSnapshot>,
}

impl Default for InMemoryLearningStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryLearningStore {
    pub fn new() -> Self {
        Self { snapshot: None }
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
        if apply_update(snapshot, update)? {
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        validate_snapshot(snapshot)?;
        self.snapshot = Some(snapshot.clone());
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
        let (snapshot, journal_lines) = parse_file(text)?;
        if complete_len != bytes.len() {
            truncate_and_sync(&self.path, complete_len as u64)?;
        }
        self.journal_lines = journal_lines;
        Ok(Some(snapshot))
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
        write_atomic(&self.path, serialize_snapshot(snapshot).as_bytes())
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
        let mut line = String::from("U,");
        append_update_fields(&mut line, update);
        line.push('\n');
        self.append_line(&line)?;
        // 先提交内存状态：U 行已落盘并 sync，后续压缩失败不能回滚本次追加。
        self.snapshot = Some(candidate);
        self.journal_lines += 1;
        if self.journal_lines >= COMPACT_JOURNAL_LINES {
            // Best-effort 压缩：失败时保留高水位 journal_lines，下次追加再次尝试，
            // 不在此处返回 Err（否则重试会重复写 U 行导致回放 Corrupted）。
            if self
                .compact(self.snapshot.as_ref().expect("snapshot just committed"))
                .is_ok()
            {
                self.journal_lines = 0;
            }
        }
        Ok(true)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        validate_snapshot(snapshot)?;
        self.compact(snapshot)?;
        self.snapshot = Some(snapshot.clone());
        self.journal_lines = 0;
        Ok(())
    }
}

/// 把更新应用到候选快照；返回 `false` 表示重复（不写盘、不计数）。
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
    let created_at = snapshot
        .entries
        .iter()
        .find(|entry| entry.key == update.key)
        .map(|entry| entry.created_at_ns)
        .unwrap_or(update.time_ns);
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
        updated_at_ns: update.time_ns,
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

fn serialize_snapshot(snapshot: &LearningSnapshot) -> String {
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
    text
}

/// 返回（快照, 未压缩 U 行数）。
fn parse_file(text: &str) -> Result<(LearningSnapshot, usize), PortError> {
    let mut lines = text.lines();
    let header = lines.next().ok_or(PortError::Corrupted)?;
    let mut snapshot = LearningSnapshot::default();
    let mut journal_lines = 0_usize;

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
                if apply_update(&mut snapshot, &update)? {
                    journal_lines += 1;
                }
            }
            _ => return Err(PortError::Corrupted),
        }
    }

    snapshot.entries.sort_by_key(|entry| entry.key);
    Ok((snapshot, journal_lines))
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
}
