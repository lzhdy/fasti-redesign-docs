use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::memory::{MemoryKind, MemoryRecord};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortError {
    Unavailable,
    Corrupted,
    Capacity,
    Io,
    /// Logical timeout injection; returns immediately without blocking.
    Timeout,
    /// The store accepted only part of a record and cannot complete the write.
    PartialWrite,
    /// Maintenance task IDs must be non-zero.
    InvalidTask,
    /// Port request failed contract validation.
    InvalidInput,
}

impl PortError {
    pub const fn code(self) -> u64 {
        match self {
            Self::Unavailable => 1,
            Self::Corrupted => 2,
            Self::Capacity => 3,
            Self::Io => 4,
            Self::Timeout => 5,
            Self::PartialWrite => 6,
            Self::InvalidTask => 7,
            Self::InvalidInput => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultMode {
    None,
    Unavailable,
    Corrupted,
    /// Returns a logical timeout immediately; it does not sleep or block.
    Timeout,
    /// Requests a partial-write failure; the file adapter leaves an incomplete record.
    PartialWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceOutcome {
    pub task_id: u64,
    pub duplicate: bool,
    pub records: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintenanceResumeOutcome {
    pub outcomes: Vec<MaintenanceOutcome>,
    /// The memory effects were committed, but the completion journal could not be confirmed.
    /// Retrying is safe because task IDs are idempotent.
    pub journal_error: Option<PortError>,
}

impl Default for MaintenanceResumeOutcome {
    fn default() -> Self {
        Self {
            outcomes: Vec::new(),
            journal_error: None,
        }
    }
}

const MAX_STRENGTH_BP: u16 = 10_000;
const CONSOLIDATION_STEP_BP: u16 = 1_000;
const MAINTENANCE_JOURNAL_HEADER: &str = "FASTI-MAINTENANCE-V1";
const MAINTENANCE_JOURNAL_HEADER_V2: &str = "FASTI-MAINTENANCE-V2";
const MAINTENANCE_JOURNAL_COMPACT_THRESHOLD: usize = 1_024;

fn consolidate_strength(strength_bp: u16, steps: usize) -> u16 {
    let increment = (steps.min(10) as u16) * CONSOLIDATION_STEP_BP;
    strength_bp.saturating_add(increment).min(MAX_STRENGTH_BP)
}

fn validate_new_record(record: &MemoryRecord) -> Result<(), PortError> {
    if record.id == 0
        || record.strength_bp > MAX_STRENGTH_BP
        || record.evidence_id == 0
        || record.parent_event_id == 0
    {
        return Err(PortError::InvalidInput);
    }
    let relation_valid = match record.kind {
        MemoryKind::Relational => record.relation_key != 0,
        _ => record.relation_key == 0,
    };
    if !relation_valid {
        return Err(PortError::InvalidInput);
    }
    Ok(())
}

fn index_record(
    kind_index: &mut BTreeMap<(u16, u64, u32), ()>,
    evidence_index: &mut BTreeMap<(u64, u32), u64>,
    relation_index: &mut BTreeMap<(u64, u64, u32), ()>,
    record: &MemoryRecord,
) {
    kind_index.insert((record.kind.code(), record.time_ns, record.id), ());
    evidence_index.insert((record.evidence_id, record.id), record.time_ns);
    if record.relation_key != 0 {
        relation_index.insert((record.relation_key, record.time_ns, record.id), ());
    }
}

fn remove_record_indexes(
    kind_index: &mut BTreeMap<(u16, u64, u32), ()>,
    evidence_index: &mut BTreeMap<(u64, u32), u64>,
    relation_index: &mut BTreeMap<(u64, u64, u32), ()>,
    record: &MemoryRecord,
) {
    kind_index.remove(&(record.kind.code(), record.time_ns, record.id));
    evidence_index.remove(&(record.evidence_id, record.id));
    if record.relation_key != 0 {
        relation_index.remove(&(record.relation_key, record.time_ns, record.id));
    }
}

pub trait MemoryStorePort {
    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError>;
    fn recall(
        &self,
        kind: MemoryKind,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError>;
    fn recall_by_evidence(
        &self,
        evidence_id: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        let _ = (evidence_id, limit);
        Ok(Vec::new())
    }
    fn recall_relation(
        &self,
        relation_key: u64,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        let _ = (relation_key, since_ns, limit);
        Ok(Vec::new())
    }
    fn replay(&self, since_ns: u64) -> Result<Vec<MemoryRecord>, PortError>;
    fn consolidate(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError>;
    fn consolidate_batch(
        &mut self,
        task_ids: &[u64],
    ) -> Result<Vec<MaintenanceOutcome>, PortError> {
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        task_ids
            .iter()
            .map(|task_id| self.consolidate(*task_id))
            .collect()
    }
    /// Persistently accepts maintenance task IDs when the store supports crash recovery.
    /// Non-persistent stores validate the IDs and otherwise treat acceptance as a no-op.
    fn accept_maintenance_batch(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        Ok(())
    }
    fn pending_maintenance_tasks(&self) -> Vec<u64> {
        Vec::new()
    }
    fn resume_maintenance_batch(&mut self) -> Result<MaintenanceResumeOutcome, PortError> {
        let pending = self.pending_maintenance_tasks();
        if pending.is_empty() {
            return Ok(MaintenanceResumeOutcome::default());
        }
        let outcomes = self.consolidate_batch(&pending)?;
        Ok(MaintenanceResumeOutcome {
            outcomes,
            journal_error: None,
        })
    }
    /// Atomically compacts completed maintenance journal entries when supported.
    /// Returns `true` only when the on-disk journal was rewritten.
    fn compact_maintenance_journal(&mut self) -> Result<bool, PortError> {
        Ok(false)
    }
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone)]
pub struct InMemoryStore {
    capacity: usize,
    records: BTreeMap<(u64, u32), MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), ()>,
    evidence_index: BTreeMap<(u64, u32), u64>,
    relation_index: BTreeMap<(u64, u64, u32), ()>,
    last_task_id: u64,
}

impl InMemoryStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            records: BTreeMap::new(),
            kind_index: BTreeMap::new(),
            evidence_index: BTreeMap::new(),
            relation_index: BTreeMap::new(),
            last_task_id: 0,
        }
    }
}

impl MemoryStorePort for InMemoryStore {
    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError> {
        validate_new_record(&record)?;
        if self.capacity == 0 {
            return Err(PortError::Capacity);
        }
        if self.records.len() == self.capacity {
            if let Some((_, evicted)) = self.records.pop_first() {
                remove_record_indexes(
                    &mut self.kind_index,
                    &mut self.evidence_index,
                    &mut self.relation_index,
                    &evicted,
                );
            }
        }
        index_record(
            &mut self.kind_index,
            &mut self.evidence_index,
            &mut self.relation_index,
            &record,
        );
        self.records.insert((record.time_ns, record.id), record);
        Ok(())
    }

    fn recall(
        &self,
        kind: MemoryKind,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let kind_code = kind.code();
        Ok(self
            .kind_index
            .range((kind_code, since_ns, 0)..=(kind_code, u64::MAX, u32::MAX))
            .rev()
            .filter_map(|((_, time_ns, id), _)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect())
    }

    fn recall_by_evidence(
        &self,
        evidence_id: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        if limit == 0 || evidence_id == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .evidence_index
            .range((evidence_id, 0)..=(evidence_id, u32::MAX))
            .filter_map(|((_, id), time_ns)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect())
    }

    fn recall_relation(
        &self,
        relation_key: u64,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        if limit == 0 || relation_key == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .relation_index
            .range((relation_key, since_ns, 0)..=(relation_key, u64::MAX, u32::MAX))
            .rev()
            .filter_map(|((_, time_ns, id), _)| self.records.get(&(*time_ns, *id)).copied())
            .take(limit)
            .collect())
    }

    fn replay(&self, since_ns: u64) -> Result<Vec<MemoryRecord>, PortError> {
        Ok(self
            .records
            .range((since_ns, 0)..)
            .map(|(_, record)| *record)
            .collect())
    }

    fn consolidate(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        if task_id == 0 {
            return Err(PortError::InvalidTask);
        }
        if task_id <= self.last_task_id {
            return Ok(MaintenanceOutcome {
                task_id,
                duplicate: true,
                records: self.records.len(),
            });
        }
        for record in self.records.values_mut() {
            record.strength_bp = consolidate_strength(record.strength_bp, 1);
        }
        self.last_task_id = task_id;
        Ok(MaintenanceOutcome {
            task_id,
            duplicate: false,
            records: self.records.len(),
        })
    }

    fn consolidate_batch(
        &mut self,
        task_ids: &[u64],
    ) -> Result<Vec<MaintenanceOutcome>, PortError> {
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        let mut last_task_id = self.last_task_id;
        let mut applied = 0_usize;
        let mut outcomes = Vec::with_capacity(task_ids.len());
        for task_id in task_ids {
            let duplicate = *task_id <= last_task_id;
            if !duplicate {
                last_task_id = *task_id;
                applied += 1;
            }
            outcomes.push(MaintenanceOutcome {
                task_id: *task_id,
                duplicate,
                records: self.records.len(),
            });
        }
        if applied > 0 {
            for record in self.records.values_mut() {
                record.strength_bp = consolidate_strength(record.strength_bp, applied);
            }
            self.last_task_id = last_task_id;
        }
        Ok(outcomes)
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

#[derive(Debug, Clone)]
struct MaintenanceJournalEntry {
    task_id: u64,
    completed: bool,
}

#[derive(Debug, Clone)]
struct MaintenanceJournal {
    path: PathBuf,
    entries: Vec<MaintenanceJournalEntry>,
    index_by_task: HashMap<u64, usize>,
    pending_count: usize,
    watermark: u64,
}

impl MaintenanceJournal {
    fn new(path: PathBuf, watermark: u64) -> Self {
        Self {
            path,
            entries: Vec::new(),
            index_by_task: HashMap::new(),
            pending_count: 0,
            watermark,
        }
    }

    fn rebuild_index(&mut self) {
        self.index_by_task.clear();
        for (index, entry) in self.entries.iter().enumerate() {
            self.index_by_task.insert(entry.task_id, index);
        }
    }

    fn open(path: PathBuf) -> Result<Self, PortError> {
        if !path.exists() {
            return Ok(Self::new(path, 0));
        }
        let bytes = std::fs::read(&path).map_err(|_| PortError::Io)?;
        let (bytes, has_torn_tail) = complete_prefix(&bytes);
        if bytes.is_empty() {
            if has_torn_tail {
                truncate_and_sync_path(&path, 0)?;
            }
            return Ok(Self::new(path, 0));
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| PortError::Corrupted)?;
        let mut lines = text.lines();
        let watermark = parse_journal_header(lines.next().ok_or(PortError::Corrupted)?)?;
        let mut journal = Self::new(path, watermark);
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(task_id) = line.strip_prefix("A,") {
                let task_id = parse_journal_task_id(task_id)?;
                if task_id <= watermark || journal.index_by_task.contains_key(&task_id) {
                    continue;
                }
                journal.index_by_task.insert(task_id, journal.entries.len());
                journal.entries.push(MaintenanceJournalEntry {
                    task_id,
                    completed: false,
                });
                journal.pending_count += 1;
            } else if let Some(task_id) = line.strip_prefix("C,") {
                let task_id = parse_journal_task_id(task_id)?;
                if task_id <= watermark {
                    continue;
                }
                let index = journal
                    .index_by_task
                    .get(&task_id)
                    .copied()
                    .ok_or(PortError::Corrupted)?;
                if !journal.entries[index].completed {
                    journal.entries[index].completed = true;
                    journal.pending_count -= 1;
                }
            } else {
                return Err(PortError::Corrupted);
            }
        }
        if has_torn_tail {
            truncate_and_sync_path(&journal.path, bytes.len() as u64)?;
        }
        Ok(journal)
    }

    fn accept(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        let mut text = String::new();
        let mut new_task_ids = Vec::new();
        let mut seen = HashSet::new();
        for task_id in task_ids {
            if *task_id <= self.watermark
                || self.index_by_task.contains_key(task_id)
                || !seen.insert(*task_id)
            {
                continue;
            }
            text.push_str(&format!("A,{task_id}\n"));
            new_task_ids.push(*task_id);
        }
        if text.is_empty() {
            return Ok(());
        }
        let needs_header = match std::fs::metadata(&self.path) {
            Ok(metadata) => metadata.len() == 0,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => return Err(PortError::Io),
        };
        if needs_header {
            text.insert_str(0, &format!("{MAINTENANCE_JOURNAL_HEADER}\n"));
        }
        append_and_sync_path(&self.path, text.as_bytes())?;
        let first_index = self.entries.len();
        let added_count = new_task_ids.len();
        for (offset, task_id) in new_task_ids.into_iter().enumerate() {
            self.index_by_task.insert(task_id, first_index + offset);
            self.entries.push(MaintenanceJournalEntry {
                task_id,
                completed: false,
            });
        }
        self.pending_count += added_count;
        Ok(())
    }

    fn pending(&self) -> Vec<u64> {
        self.entries
            .iter()
            .filter(|entry| !entry.completed)
            .map(|entry| entry.task_id)
            .collect()
    }

    fn complete(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        let mut text = String::new();
        let mut completed_indices = Vec::new();
        let mut seen = HashSet::new();
        for task_id in task_ids {
            if *task_id <= self.watermark || !seen.insert(*task_id) {
                continue;
            }
            if let Some(&index) = self.index_by_task.get(task_id) {
                if !self.entries[index].completed {
                    text.push_str(&format!("C,{task_id}\n"));
                    completed_indices.push(index);
                }
            }
        }
        if text.is_empty() {
            return Ok(());
        }
        append_and_sync_path(&self.path, text.as_bytes())?;
        let completed_count = completed_indices.len();
        for index in completed_indices {
            self.entries[index].completed = true;
        }
        self.pending_count -= completed_count;
        Ok(())
    }

    fn maybe_compact(&mut self, checkpoint: u64) -> Result<(), PortError> {
        if self.pending_count == 0 && self.entries.len() >= MAINTENANCE_JOURNAL_COMPACT_THRESHOLD {
            self.compact(checkpoint)?;
        }
        Ok(())
    }

    fn compact(&mut self, checkpoint: u64) -> Result<bool, PortError> {
        if self.pending_count != 0 {
            return Ok(false);
        }
        let target_watermark = self.watermark.max(checkpoint);
        let has_removable_entries = self
            .entries
            .iter()
            .any(|entry| entry.task_id <= target_watermark);
        if target_watermark == self.watermark && !has_removable_entries {
            return Ok(false);
        }
        let retained = self
            .entries
            .iter()
            .filter(|entry| entry.task_id > target_watermark)
            .cloned()
            .collect::<Vec<_>>();
        let mut text = String::new();
        text.push_str(&format!(
            "{MAINTENANCE_JOURNAL_HEADER_V2},{target_watermark}\n"
        ));
        for entry in &retained {
            text.push_str(&format!("A,{}\nC,{}\n", entry.task_id, entry.task_id));
        }
        self.rewrite_atomic(text.as_bytes())?;
        self.watermark = target_watermark;
        self.entries = retained;
        self.pending_count = 0;
        self.rebuild_index();
        Ok(true)
    }

    fn rewrite_atomic(&self, bytes: &[u8]) -> Result<(), PortError> {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = self.path.file_name().ok_or(PortError::Io)?.to_os_string();
        temp_name.push(format!(".tmp.{}.{}", std::process::id(), counter));
        let temp_path = self.path.with_file_name(temp_name);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temp_path)
            .map_err(|_| PortError::Io)?;
        let result = (|| {
            file.write_all(bytes).map_err(|_| PortError::Io)?;
            file.sync_all().map_err(|_| PortError::Io)
        })();
        drop(file);
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp_path);
            return Err(error);
        }
        if std::fs::rename(&temp_path, &self.path).is_err() {
            let _ = std::fs::remove_file(&temp_path);
            return Err(PortError::Io);
        }
        Ok(())
    }
}

fn parse_journal_header(line: &str) -> Result<u64, PortError> {
    if line == MAINTENANCE_JOURNAL_HEADER {
        return Ok(0);
    }
    if let Some(watermark) = line.strip_prefix("FASTI-MAINTENANCE-V2,") {
        return watermark.parse::<u64>().map_err(|_| PortError::Corrupted);
    }
    Err(PortError::Corrupted)
}

fn parse_journal_task_id(value: &str) -> Result<u64, PortError> {
    let task_id = value.parse::<u64>().map_err(|_| PortError::Corrupted)?;
    if task_id == 0 {
        return Err(PortError::Corrupted);
    }
    Ok(task_id)
}

fn maintenance_journal_path(path: &Path) -> Result<PathBuf, PortError> {
    let mut journal_name = path.as_os_str().to_os_string();
    journal_name.push(".tasks");
    Ok(PathBuf::from(journal_name))
}

fn complete_prefix(bytes: &[u8]) -> (Vec<u8>, bool) {
    let complete_len = if bytes.last() == Some(&b'\n') {
        bytes.len()
    } else {
        bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map(|index| index + 1)
            .unwrap_or(0)
    };
    (bytes[..complete_len].to_vec(), complete_len != bytes.len())
}

fn append_and_sync_path(path: &Path, bytes: &[u8]) -> Result<(), PortError> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|_| PortError::Io)?;
    let original_len = file.metadata().map_err(|_| PortError::Io)?.len();
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        let _ = truncate_and_sync_path(path, original_len);
        return Err(match error.kind() {
            std::io::ErrorKind::WriteZero => PortError::PartialWrite,
            _ => PortError::Io,
        });
    }
    Ok(())
}

fn truncate_and_sync_path(path: &Path, len: u64) -> Result<(), PortError> {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|_| PortError::Io)?;
    file.set_len(len).map_err(|_| PortError::Io)?;
    file.sync_all().map_err(|_| PortError::Io)
}

#[derive(Debug, Clone)]
pub struct FileMemoryStore {
    path: PathBuf,
    journal: MaintenanceJournal,
    records: Vec<MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), MemoryRecord>,
    evidence_index: BTreeMap<(u64, u32), MemoryRecord>,
    relation_index: BTreeMap<(u64, u64, u32), MemoryRecord>,
    fault_mode: FaultMode,
    last_task_id: u64,
    #[cfg(test)]
    fail_atomic_replace: bool,
    #[cfg(test)]
    fail_journal_complete: bool,
    #[cfg(test)]
    fail_journal_compact: bool,
}

impl FileMemoryStore {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, PortError> {
        Self::with_faults(path, FaultMode::None)
    }

    pub fn with_faults(path: impl AsRef<Path>, fault_mode: FaultMode) -> Result<Self, PortError> {
        let path = path.as_ref().to_path_buf();
        let journal = MaintenanceJournal::open(maintenance_journal_path(&path)?)?;
        let mut store = Self {
            path,
            journal,
            records: Vec::new(),
            kind_index: BTreeMap::new(),
            evidence_index: BTreeMap::new(),
            relation_index: BTreeMap::new(),
            fault_mode,
            last_task_id: 0,
            #[cfg(test)]
            fail_atomic_replace: false,
            #[cfg(test)]
            fail_journal_complete: false,
            #[cfg(test)]
            fail_journal_compact: false,
        };
        store.load()?;
        Ok(store)
    }

    pub fn set_fault_mode(&mut self, fault_mode: FaultMode) {
        self.fault_mode = fault_mode;
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn last_task_id(&self) -> u64 {
        self.last_task_id
    }

    /// Synchronously journals accepted task IDs before any consolidation is attempted.
    pub fn accept_maintenance_batch(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        self.ensure_available()?;
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        self.journal.maybe_compact(self.last_task_id)?;
        self.journal.accept(task_ids)
    }

    /// Atomically compacts completed journal entries covered by the memory checkpoint.
    /// Returns `false` when pending work or an already-compact journal makes rewriting unnecessary.
    pub fn compact_maintenance_journal(&mut self) -> Result<bool, PortError> {
        self.ensure_available()?;
        #[cfg(test)]
        if self.fail_journal_compact {
            return Err(PortError::Io);
        }
        self.journal.compact(self.last_task_id)
    }

    /// Returns accepted task IDs that do not yet have a durable completion marker.
    pub fn pending_maintenance_tasks(&self) -> Vec<u64> {
        self.journal.pending()
    }

    /// Applies pending tasks and then journals their completion.
    /// A `journal_error` means memory effects were committed but completion is unconfirmed.
    pub fn resume_maintenance_batch(&mut self) -> Result<MaintenanceResumeOutcome, PortError> {
        self.ensure_available()?;
        let pending = self.journal.pending();
        if pending.is_empty() {
            return Ok(MaintenanceResumeOutcome::default());
        }
        let outcomes = self.consolidate_batch(&pending)?;
        #[cfg(test)]
        if self.fail_journal_complete {
            return Ok(MaintenanceResumeOutcome {
                outcomes,
                journal_error: Some(PortError::Io),
            });
        }
        let journal_error = self.journal.complete(&pending).err();
        Ok(MaintenanceResumeOutcome {
            outcomes,
            journal_error,
        })
    }

    fn ensure_available(&self) -> Result<(), PortError> {
        match self.fault_mode {
            FaultMode::None => Ok(()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn ensure_writable(&self) -> Result<(), PortError> {
        match self.fault_mode {
            FaultMode::None | FaultMode::PartialWrite => Ok(()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
        }
    }

    fn load(&mut self) -> Result<(), PortError> {
        self.records.clear();
        self.kind_index.clear();
        self.evidence_index.clear();
        self.relation_index.clear();
        self.last_task_id = 0;
        if !self.path.exists() {
            return Ok(());
        }
        let bytes = std::fs::read(&self.path).map_err(|_| PortError::Io)?;
        let (bytes, has_torn_tail) = complete_prefix(&bytes);
        let text = std::str::from_utf8(&bytes).map_err(|_| PortError::Corrupted)?;
        let mut lines = text.lines();
        let mut header_version: Option<u8> = None;
        if let Some(first) = lines.next() {
            if let Some(task_id) = first.strip_prefix("FASTI-MEMORY-V3,") {
                header_version = Some(3);
                self.last_task_id = task_id.parse::<u64>().map_err(|_| PortError::Corrupted)?;
            } else if let Some(task_id) = first.strip_prefix("FASTI-MEMORY-V2,") {
                header_version = Some(2);
                self.last_task_id = task_id.parse::<u64>().map_err(|_| PortError::Corrupted)?;
            } else if !first.trim().is_empty() {
                let record = parse_legacy_record_line(first)?;
                self.records.push(record);
            }
        }
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let record = match header_version {
                Some(3) => parse_v3_record_line(line)?,
                Some(2) | None => parse_legacy_record_line(line)?,
                Some(_) => unreachable!("unsupported memory header version"),
            };
            self.records.push(record);
        }
        self.rebuild_indexes();
        if has_torn_tail {
            self.truncate_and_sync(bytes.len() as u64)?;
        }
        Ok(())
    }

    fn rebuild_indexes(&mut self) {
        self.kind_index.clear();
        self.evidence_index.clear();
        self.relation_index.clear();
        for record in &self.records {
            self.kind_index
                .insert((record.kind.code(), record.time_ns, record.id), *record);
            self.evidence_index
                .insert((record.evidence_id, record.id), *record);
            if record.relation_key != 0 {
                self.relation_index
                    .insert((record.relation_key, record.time_ns, record.id), *record);
            }
        }
    }

    fn header_version(&self) -> Option<u8> {
        if !self.path.exists() {
            return None;
        }
        let bytes = std::fs::read(&self.path).ok()?;
        let text = std::str::from_utf8(&bytes).ok()?;
        let first = text.lines().next()?;
        if first.starts_with("FASTI-MEMORY-V3,") {
            Some(3)
        } else if first.starts_with("FASTI-MEMORY-V2,") {
            Some(2)
        } else {
            Some(1)
        }
    }

    fn append_and_sync(&self, bytes: &[u8]) -> Result<(), PortError> {
        append_and_sync_path(&self.path, bytes)
    }

    fn truncate_and_sync(&self, len: u64) -> Result<(), PortError> {
        truncate_and_sync_path(&self.path, len)
    }

    fn rewrite_all_atomic(
        &self,
        records: &[MemoryRecord],
        last_task_id: u64,
    ) -> Result<(), PortError> {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = self.path.file_name().ok_or(PortError::Io)?.to_os_string();
        temp_name.push(format!(".tmp.{}.{}", std::process::id(), counter));
        let temp_path = self.path.with_file_name(temp_name);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temp_path)
            .map_err(|_| PortError::Io)?;
        let result = (|| {
            writeln!(file, "FASTI-MEMORY-V3,{last_task_id}").map_err(|_| PortError::Io)?;
            for record in records {
                writeln!(file, "{}", format_record_line(record)).map_err(|_| PortError::Io)?;
            }
            file.sync_all().map_err(|_| PortError::Io)
        })();
        drop(file);
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp_path);
            return Err(error);
        }
        #[cfg(test)]
        if self.fail_atomic_replace {
            let _ = std::fs::remove_file(&temp_path);
            return Err(PortError::Io);
        }
        if std::fs::rename(&temp_path, &self.path).is_err() {
            let _ = std::fs::remove_file(&temp_path);
            return Err(PortError::Io);
        }
        Ok(())
    }
}

impl MemoryStorePort for FileMemoryStore {
    fn accept_maintenance_batch(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        FileMemoryStore::accept_maintenance_batch(self, task_ids)
    }

    fn pending_maintenance_tasks(&self) -> Vec<u64> {
        FileMemoryStore::pending_maintenance_tasks(self)
    }

    fn resume_maintenance_batch(&mut self) -> Result<MaintenanceResumeOutcome, PortError> {
        FileMemoryStore::resume_maintenance_batch(self)
    }

    fn compact_maintenance_journal(&mut self) -> Result<bool, PortError> {
        FileMemoryStore::compact_maintenance_journal(self)
    }

    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError> {
        self.ensure_writable()?;
        validate_new_record(&record)?;
        if self.fault_mode != FaultMode::PartialWrite && self.header_version() != Some(3) {
            let mut upgraded = self.records.clone();
            upgraded.push(record);
            self.rewrite_all_atomic(&upgraded, self.last_task_id)?;
            self.records = upgraded;
            self.rebuild_indexes();
            return Ok(());
        }
        let original_len = match std::fs::metadata(&self.path) {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(_) => return Err(PortError::Io),
        };
        if original_len == 0 && !self.path.exists() {
            let _ = std::fs::write(&self.path, b"");
        }
        let (bytes, injected_failure) = match self.fault_mode {
            FaultMode::None => {
                if original_len == 0 {
                    (
                        format!(
                            "FASTI-MEMORY-V3,{}\n{}\n",
                            self.last_task_id,
                            format_record_line(&record)
                        ),
                        None,
                    )
                } else {
                    (format!("{}\n", format_record_line(&record)), None)
                }
            }
            FaultMode::PartialWrite => (
                format!(
                    "{},{},{},{},{},{},",
                    record.id,
                    record.time_ns,
                    record.kind.code(),
                    record.content,
                    record.strength_bp,
                    record.evidence_id
                ),
                Some(PortError::PartialWrite),
            ),
            _ => unreachable!("non-write fault modes returned above"),
        };
        if let Err(error) = self.append_and_sync(bytes.as_bytes()) {
            let _ = self.truncate_and_sync(original_len);
            return Err(error);
        }
        if let Some(error) = injected_failure {
            if original_len == 0 && !self.path.exists() {
                let _ = std::fs::write(&self.path, b"");
            }
            let _ = self.truncate_and_sync(original_len);
            return Err(error);
        }
        self.records.push(record);
        self.kind_index
            .insert((record.kind.code(), record.time_ns, record.id), record);
        self.evidence_index
            .insert((record.evidence_id, record.id), record);
        if record.relation_key != 0 {
            self.relation_index
                .insert((record.relation_key, record.time_ns, record.id), record);
        }
        Ok(())
    }

    fn recall(
        &self,
        kind: MemoryKind,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.ensure_available()?;
        if limit == 0 {
            return Ok(Vec::new());
        }
        let kind_code = kind.code();
        Ok(self
            .kind_index
            .range((kind_code, since_ns, 0)..=(kind_code, u64::MAX, u32::MAX))
            .rev()
            .map(|(_, record)| *record)
            .take(limit)
            .collect())
    }

    fn recall_by_evidence(
        &self,
        evidence_id: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.ensure_available()?;
        if limit == 0 || evidence_id == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .evidence_index
            .range((evidence_id, 0)..=(evidence_id, u32::MAX))
            .map(|(_, record)| *record)
            .take(limit)
            .collect())
    }

    fn recall_relation(
        &self,
        relation_key: u64,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.ensure_available()?;
        if limit == 0 || relation_key == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .relation_index
            .range((relation_key, since_ns, 0)..=(relation_key, u64::MAX, u32::MAX))
            .rev()
            .map(|(_, record)| *record)
            .take(limit)
            .collect())
    }

    fn replay(&self, since_ns: u64) -> Result<Vec<MemoryRecord>, PortError> {
        self.ensure_available()?;
        Ok(self
            .records
            .iter()
            .copied()
            .filter(|record| record.time_ns >= since_ns)
            .collect())
    }

    fn consolidate(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        self.ensure_available()?;
        if task_id == 0 {
            return Err(PortError::InvalidTask);
        }
        if task_id <= self.last_task_id {
            return Ok(MaintenanceOutcome {
                task_id,
                duplicate: true,
                records: self.records.len(),
            });
        }
        let mut updated = self.records.clone();
        for record in &mut updated {
            record.strength_bp = consolidate_strength(record.strength_bp, 1);
        }
        self.rewrite_all_atomic(&updated, task_id)?;
        self.records = updated;
        self.last_task_id = task_id;
        Ok(MaintenanceOutcome {
            task_id,
            duplicate: false,
            records: self.records.len(),
        })
    }

    fn consolidate_batch(
        &mut self,
        task_ids: &[u64],
    ) -> Result<Vec<MaintenanceOutcome>, PortError> {
        self.ensure_available()?;
        if task_ids.iter().any(|task_id| *task_id == 0) {
            return Err(PortError::InvalidTask);
        }
        let mut updated = self.records.clone();
        let mut last_task_id = self.last_task_id;
        let mut applied = 0_usize;
        let mut outcomes = Vec::with_capacity(task_ids.len());
        for task_id in task_ids {
            let duplicate = *task_id <= last_task_id;
            if !duplicate {
                last_task_id = *task_id;
                applied += 1;
            }
            outcomes.push(MaintenanceOutcome {
                task_id: *task_id,
                duplicate,
                records: updated.len(),
            });
        }
        if applied > 0 {
            for record in &mut updated {
                record.strength_bp = consolidate_strength(record.strength_bp, applied);
            }
            self.rewrite_all_atomic(&updated, last_task_id)?;
            self.records = updated;
            self.last_task_id = last_task_id;
        }
        Ok(outcomes)
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultingStore {
    mode: FaultMode,
    last_task_id: u64,
}

impl FaultingStore {
    pub fn new(mode: FaultMode) -> Self {
        Self {
            mode,
            last_task_id: 0,
        }
    }
}

impl MemoryStorePort for FaultingStore {
    fn write(&mut self, _record: MemoryRecord) -> Result<(), PortError> {
        match self.mode {
            FaultMode::None => Ok(()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn recall(
        &self,
        _kind: MemoryKind,
        _since_ns: u64,
        _limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        match self.mode {
            FaultMode::None => Ok(Vec::new()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn replay(&self, _since_ns: u64) -> Result<Vec<MemoryRecord>, PortError> {
        match self.mode {
            FaultMode::None => Ok(Vec::new()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn consolidate(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        match self.mode {
            FaultMode::None => {
                if task_id == 0 {
                    return Err(PortError::InvalidTask);
                }
                let duplicate = task_id <= self.last_task_id;
                if !duplicate {
                    self.last_task_id = task_id;
                }
                Ok(MaintenanceOutcome {
                    task_id,
                    duplicate,
                    records: 0,
                })
            }
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn len(&self) -> usize {
        0
    }
}

fn format_record_line(record: &MemoryRecord) -> String {
    format!(
        "{},{},{},{},{},{},{},{}",
        record.id,
        record.time_ns,
        record.kind.code(),
        record.content,
        record.strength_bp,
        record.evidence_id,
        record.parent_event_id,
        record.relation_key
    )
}

fn parse_legacy_record_line(line: &str) -> Result<MemoryRecord, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 5 {
        return Err(PortError::Corrupted);
    }
    let parse_u32 = |value: &str| value.parse::<u32>().map_err(|_| PortError::Corrupted);
    let parse_u64 = |value: &str| value.parse::<u64>().map_err(|_| PortError::Corrupted);
    let parse_u16 = |value: &str| value.parse::<u16>().map_err(|_| PortError::Corrupted);
    let id = parse_u32(fields[0])?;
    let time_ns = parse_u64(fields[1])?;
    let legacy_kind = parse_u16(fields[2])?;
    if id == 0 || legacy_kind == 0 {
        return Err(PortError::Corrupted);
    }
    Ok(MemoryRecord {
        id,
        time_ns,
        kind: MemoryKind::Episodic,
        content: parse_u64(fields[3])?,
        strength_bp: parse_u16(fields[4])?,
        evidence_id: 0,
        parent_event_id: 0,
        relation_key: 0,
    })
}

fn parse_v3_record_line(line: &str) -> Result<MemoryRecord, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 8 {
        return Err(PortError::Corrupted);
    }
    let parse_u32 = |value: &str| value.parse::<u32>().map_err(|_| PortError::Corrupted);
    let parse_u64 = |value: &str| value.parse::<u64>().map_err(|_| PortError::Corrupted);
    let parse_u16 = |value: &str| value.parse::<u16>().map_err(|_| PortError::Corrupted);
    let record = MemoryRecord {
        id: parse_u32(fields[0])?,
        time_ns: parse_u64(fields[1])?,
        kind: MemoryKind::try_from_code(parse_u16(fields[2])?).map_err(|_| PortError::Corrupted)?,
        content: parse_u64(fields[3])?,
        strength_bp: parse_u16(fields[4])?,
        evidence_id: parse_u64(fields[5])?,
        parent_event_id: parse_u32(fields[6])?,
        relation_key: parse_u64(fields[7])?,
    };
    let legacy_episodic = record.kind == MemoryKind::Episodic
        && record.evidence_id == 0
        && record.parent_event_id == 0
        && record.relation_key == 0;
    if !legacy_episodic {
        validate_new_record(&record).map_err(|_| PortError::Corrupted)?;
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path() -> PathBuf {
        let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        PathBuf::from(std::env::temp_dir()).join(format!(
            "fasti-memory-store-{}-{counter}.txt",
            std::process::id()
        ))
    }

    fn journal_path(path: &Path) -> PathBuf {
        maintenance_journal_path(path).expect("journal path")
    }

    fn record(id: u32, time_ns: u64, content: u64) -> MemoryRecord {
        MemoryRecord {
            id,
            time_ns,
            kind: MemoryKind::Semantic,
            content,
            strength_bp: 5_000,
            evidence_id: u64::from(id) + 100,
            parent_event_id: id,
            relation_key: 0,
        }
    }

    #[test]
    fn in_memory_store_writes_replays_and_consolidates() {
        let mut store = InMemoryStore::new(2);
        store.write(record(1, 0, 10)).unwrap();
        store.write(record(2, 1, 20)).unwrap();
        store.write(record(3, 2, 30)).unwrap();

        assert_eq!(store.len(), 2);
        let contents: Vec<u64> = store.replay(0).unwrap().iter().map(|r| r.content).collect();
        assert_eq!(contents, vec![20, 30]);
        assert_eq!(
            store.recall(MemoryKind::Semantic, 1, 1).unwrap()[0].content,
            30
        );
        assert!(store
            .recall(MemoryKind::Episodic, 0, 10)
            .unwrap()
            .is_empty());

        let outcome = store.consolidate(7).unwrap();
        assert!(!outcome.duplicate);
        assert_eq!(outcome.records, 2);
        let after = store.replay(0).unwrap();
        assert!(after[0].strength_bp > 5_000);
    }

    #[test]
    fn file_store_round_trips_and_loads_existing_file() {
        let path = temp_path();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store.write(record(1, 0, 10)).unwrap();
            store.write(record(2, 1, 20)).unwrap();
            store.consolidate(7).unwrap();
        }

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.len(), 2);
        let contents: Vec<u64> = reopened
            .replay(1)
            .unwrap()
            .iter()
            .map(|r| r.content)
            .collect();
        assert_eq!(contents, vec![20]);
        assert_eq!(
            reopened.recall(MemoryKind::Semantic, 1, 1).unwrap()[0].content,
            20
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_reports_corrupted_line() {
        let path = temp_path();
        std::fs::write(&path, "not,a,valid,line\n").unwrap();
        let result = FileMemoryStore::new(&path);
        assert_eq!(result.err(), Some(PortError::Corrupted));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_rejects_v3_unknown_memory_kind() {
        let path = temp_path();
        std::fs::write(&path, "FASTI-MEMORY-V3,0\n1,1,9,10,5000,101,1,0\n").unwrap();
        let result = FileMemoryStore::new(&path);
        assert_eq!(result.err(), Some(PortError::Corrupted));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_recovers_torn_tail_on_load() {
        let path = temp_path();
        std::fs::write(&path, "FASTI-MEMORY-V2,7\n1,0,1,10,6000\n2,1,1,20,").unwrap();

        let store = FileMemoryStore::new(&path).unwrap();
        assert_eq!(store.len(), 1);
        assert_eq!(store.last_task_id(), 7);
        assert_eq!(store.replay(0).unwrap()[0].content, 10);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "FASTI-MEMORY-V2,7\n1,0,1,10,6000\n"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_does_not_hide_complete_corruption_with_torn_tail() {
        let path = temp_path();
        let before = "1,0,1,10,5000\nnot,a,valid,line\n2,1,1,20,";
        std::fs::write(&path, before).unwrap();

        let result = FileMemoryStore::new(&path);
        assert_eq!(result.err(), Some(PortError::Corrupted));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_partial_append_rolls_back_to_previous_length() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        let before = std::fs::read(&path).unwrap();

        store.set_fault_mode(FaultMode::PartialWrite);
        assert_eq!(store.write(record(2, 1, 20)), Err(PortError::PartialWrite));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(store.len(), 1);

        store.set_fault_mode(FaultMode::None);
        drop(store);
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn maintenance_tasks_require_nonzero_ids_and_are_idempotent() {
        let mut store = InMemoryStore::new(4);
        store.write(record(1, 0, 10)).unwrap();
        assert_eq!(store.consolidate(0), Err(PortError::InvalidTask));
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 5_000);

        assert!(!store.consolidate(7).unwrap().duplicate);
        assert!(store.consolidate(7).unwrap().duplicate);
        assert!(store.consolidate(6).unwrap().duplicate);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 6_000);
        assert!(!store.consolidate(8).unwrap().duplicate);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);

        let mut faulting = FaultingStore::new(FaultMode::None);
        assert!(!faulting.consolidate(1).unwrap().duplicate);
        assert!(faulting.consolidate(1).unwrap().duplicate);
    }

    #[test]
    fn batch_consolidation_matches_sequential_semantics() {
        let mut memory = InMemoryStore::new(4);
        let path = temp_path();
        let mut file = FileMemoryStore::new(&path).unwrap();
        memory.write(record(1, 0, 10)).unwrap();
        file.write(record(1, 0, 10)).unwrap();
        let task_ids = [2_u64, 2, 1, 3];
        let memory_outcomes = memory.consolidate_batch(&task_ids).unwrap();
        let file_outcomes = file.consolidate_batch(&task_ids).unwrap();
        assert_eq!(memory_outcomes, file_outcomes);
        assert_eq!(
            memory_outcomes
                .iter()
                .map(|outcome| outcome.duplicate)
                .collect::<Vec<_>>(),
            vec![false, true, true, false]
        );
        assert_eq!(memory.replay(0).unwrap()[0].strength_bp, 7_000);
        assert_eq!(file.replay(0).unwrap()[0].strength_bp, 7_000);
        assert_eq!(file.last_task_id(), 3);
        drop(file);
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 3);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn batch_consolidation_rejects_zero_without_partial_apply() {
        let mut memory = InMemoryStore::new(4);
        let path = temp_path();
        let mut file = FileMemoryStore::new(&path).unwrap();
        memory.write(record(1, 0, 10)).unwrap();
        file.write(record(1, 0, 10)).unwrap();
        assert_eq!(
            memory.consolidate_batch(&[1, 0, 2]),
            Err(PortError::InvalidTask)
        );
        assert_eq!(
            file.consolidate_batch(&[1, 0, 2]),
            Err(PortError::InvalidTask)
        );
        assert_eq!(memory.replay(0).unwrap()[0].strength_bp, 5_000);
        assert_eq!(file.replay(0).unwrap()[0].strength_bp, 5_000);
        assert_eq!(file.last_task_id(), 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_batch_failure_rolls_back_and_retries() {
        let path = temp_path();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store.write(record(1, 0, 10)).unwrap();
            store.consolidate(1).unwrap();
        }
        let before = std::fs::read_to_string(&path).unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.fail_atomic_replace = true;
        assert_eq!(store.consolidate_batch(&[2, 3]), Err(PortError::Io));
        assert_eq!(store.last_task_id(), 1);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 6_000);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        store.fail_atomic_replace = false;
        let outcomes = store.consolidate_batch(&[2, 3]).unwrap();
        assert!(outcomes.iter().all(|outcome| !outcome.duplicate));
        assert_eq!(store.last_task_id(), 3);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 8_000);
        drop(store);
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 3);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 8_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_accepts_and_resumes_pending_maintenance_tasks() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
        assert_eq!(store.pending_maintenance_tasks(), vec![1, 2]);
        assert_eq!(store.last_task_id(), 0);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 5_000);

        let resumed = store.resume_maintenance_batch().unwrap();
        assert_eq!(resumed.journal_error, None);
        assert!(resumed.outcomes.iter().all(|outcome| !outcome.duplicate));
        assert_eq!(store.last_task_id(), 2);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
        assert!(store.pending_maintenance_tasks().is_empty());
        drop(store);

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 2);
        assert!(reopened.pending_maintenance_tasks().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_resume_after_commit_before_completion_is_idempotent() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
        store.consolidate_batch(&[1, 2]).unwrap();
        drop(store);

        let mut reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.pending_maintenance_tasks(), vec![1, 2]);
        assert_eq!(reopened.last_task_id(), 2);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);

        let resumed = reopened.resume_maintenance_batch().unwrap();
        assert_eq!(resumed.journal_error, None);
        assert!(resumed.outcomes.iter().all(|outcome| outcome.duplicate));
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);
        assert!(reopened.pending_maintenance_tasks().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_accept_is_idempotent_and_rejects_zero_atomically() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
        store.accept_maintenance_batch(&[2, 3]).unwrap();
        assert_eq!(store.pending_maintenance_tasks(), vec![1, 2, 3]);
        let journal_path = path.with_file_name(format!(
            "{}.tasks",
            path.file_name().unwrap().to_string_lossy()
        ));
        let before = std::fs::read(&journal_path).unwrap();

        assert_eq!(
            store.accept_maintenance_batch(&[4, 0, 5]),
            Err(PortError::InvalidTask)
        );
        assert_eq!(std::fs::read(&journal_path).unwrap(), before);
        assert_eq!(store.pending_maintenance_tasks(), vec![1, 2, 3]);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&journal_path);
    }

    #[test]
    fn file_store_journal_recovers_torn_tail_and_rejects_complete_corruption() {
        let path = temp_path();
        let journal_path = path.with_file_name(format!(
            "{}.tasks",
            path.file_name().unwrap().to_string_lossy()
        ));
        std::fs::write(&journal_path, "FASTI-MAINTENANCE-V1\nA,1\nA,").unwrap();
        let store = FileMemoryStore::new(&path).unwrap();
        assert_eq!(store.pending_maintenance_tasks(), vec![1]);
        assert_eq!(
            std::fs::read_to_string(&journal_path).unwrap(),
            "FASTI-MAINTENANCE-V1\nA,1\n"
        );
        drop(store);

        std::fs::write(&journal_path, "FASTI-MAINTENANCE-V1\nA,1\nX,2\n").unwrap();
        assert_eq!(
            FileMemoryStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&journal_path);
    }

    #[test]
    fn file_store_empty_journal_is_reinitialized_with_header() {
        let path = temp_path();
        let journal_path = path.with_file_name(format!(
            "{}.tasks",
            path.file_name().unwrap().to_string_lossy()
        ));
        std::fs::write(&journal_path, "").unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.accept_maintenance_batch(&[1]).unwrap();
        assert_eq!(
            std::fs::read_to_string(&journal_path).unwrap(),
            "FASTI-MAINTENANCE-V1\nA,1\n"
        );
        assert_eq!(store.pending_maintenance_tasks(), vec![1]);
        let _ = std::fs::remove_file(&journal_path);
    }

    #[test]
    fn file_store_journal_compacts_completed_tasks_to_checkpoint() {
        let path = temp_path();
        let journal = journal_path(&path);
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        let task_ids = (1..=8).collect::<Vec<_>>();
        store.accept_maintenance_batch(&task_ids).unwrap();
        assert_eq!(
            store.resume_maintenance_batch().unwrap().journal_error,
            None
        );
        assert!(store.compact_maintenance_journal().unwrap());
        assert_eq!(
            std::fs::read_to_string(&journal).unwrap(),
            "FASTI-MAINTENANCE-V2,8\n"
        );
        assert!(!store.compact_maintenance_journal().unwrap());
        drop(store);

        let mut reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 8);
        assert!(reopened.pending_maintenance_tasks().is_empty());
        let before = std::fs::read(&journal).unwrap();
        reopened.accept_maintenance_batch(&[1, 8, 8]).unwrap();
        assert_eq!(std::fs::read(&journal).unwrap(), before);
        reopened.accept_maintenance_batch(&[9]).unwrap();
        assert_eq!(reopened.pending_maintenance_tasks(), vec![9]);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&journal);
    }

    #[test]
    fn file_store_journal_compaction_refuses_pending_work() {
        let path = temp_path();
        let journal = journal_path(&path);
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
        let before = std::fs::read(&journal).unwrap();
        assert!(!store.compact_maintenance_journal().unwrap());
        assert_eq!(std::fs::read(&journal).unwrap(), before);
        assert_eq!(store.pending_maintenance_tasks(), vec![1, 2]);
        let _ = std::fs::remove_file(&journal);
    }

    #[test]
    fn file_store_journal_compaction_retains_uncovered_completed_entries() {
        let path = temp_path();
        let journal = journal_path(&path);
        std::fs::write(&path, "FASTI-MEMORY-V2,3\n1,0,1,10,5000\n").unwrap();
        std::fs::write(
            &journal,
            "FASTI-MAINTENANCE-V1\nA,1\nC,1\nA,2\nC,2\nA,3\nC,3\nA,4\nC,4\nA,5\nC,5\n",
        )
        .unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        assert_eq!(store.last_task_id(), 3);
        assert!(store.compact_maintenance_journal().unwrap());
        assert_eq!(
            std::fs::read_to_string(&journal).unwrap(),
            "FASTI-MAINTENANCE-V2,3\nA,4\nC,4\nA,5\nC,5\n"
        );
        drop(store);

        let mut reopened = FileMemoryStore::new(&path).unwrap();
        assert!(reopened.pending_maintenance_tasks().is_empty());
        let before = std::fs::read(&journal).unwrap();
        reopened.accept_maintenance_batch(&[4, 5]).unwrap();
        assert_eq!(std::fs::read(&journal).unwrap(), before);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&journal);
    }

    #[test]
    fn file_store_journal_compaction_failure_preserves_old_file() {
        let path = temp_path();
        let journal = journal_path(&path);
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        store.accept_maintenance_batch(&[1, 2]).unwrap();
        store.resume_maintenance_batch().unwrap();
        let before = std::fs::read(&journal).unwrap();
        store.fail_journal_compact = true;
        assert_eq!(store.compact_maintenance_journal(), Err(PortError::Io));
        assert_eq!(std::fs::read(&journal).unwrap(), before);
        store.fail_journal_compact = false;
        assert!(store.compact_maintenance_journal().unwrap());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&journal);
    }

    #[test]
    fn file_store_accept_compacts_after_threshold() {
        let path = temp_path();
        let journal = journal_path(&path);
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        let task_ids = (1..=MAINTENANCE_JOURNAL_COMPACT_THRESHOLD as u64).collect::<Vec<_>>();
        store.accept_maintenance_batch(&task_ids).unwrap();
        store.resume_maintenance_batch().unwrap();
        assert!(std::fs::read_to_string(&journal)
            .unwrap()
            .starts_with("FASTI-MAINTENANCE-V1\n"));

        store
            .accept_maintenance_batch(&[MAINTENANCE_JOURNAL_COMPACT_THRESHOLD as u64 + 1])
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&journal).unwrap(),
            format!(
                "FASTI-MAINTENANCE-V2,{}\nA,{}\n",
                MAINTENANCE_JOURNAL_COMPACT_THRESHOLD,
                MAINTENANCE_JOURNAL_COMPACT_THRESHOLD + 1
            )
        );
        assert_eq!(
            store.pending_maintenance_tasks(),
            vec![MAINTENANCE_JOURNAL_COMPACT_THRESHOLD as u64 + 1]
        );
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&journal);
    }

    #[test]
    fn file_store_resume_reports_journal_failure_without_losing_outcome() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 0, 10)).unwrap();
        store.accept_maintenance_batch(&[1]).unwrap();
        store.fail_journal_complete = true;

        let resumed = store.resume_maintenance_batch().unwrap();
        assert_eq!(resumed.journal_error, Some(PortError::Io));
        assert!(!resumed.outcomes[0].duplicate);
        assert_eq!(store.last_task_id(), 1);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 6_000);
        assert_eq!(store.pending_maintenance_tasks(), vec![1]);

        store.fail_journal_complete = false;
        let retried = store.resume_maintenance_batch().unwrap();
        assert_eq!(retried.journal_error, None);
        assert!(retried.outcomes[0].duplicate);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 6_000);
        assert!(store.pending_maintenance_tasks().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_maintenance_tasks_survive_reopen_and_upgrade_v1() {
        let path = temp_path();
        std::fs::write(&path, "1,0,1,10,5000\n").unwrap();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            assert_eq!(store.last_task_id(), 0);
            assert!(!store.consolidate(5).unwrap().duplicate);
        }

        let mut reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 5);
        assert!(reopened.consolidate(5).unwrap().duplicate);
        assert!(reopened.consolidate(4).unwrap().duplicate);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 6_000);
        assert!(!reopened.consolidate(6).unwrap().duplicate);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.starts_with("FASTI-MEMORY-V3,6\n"));
        let prefix = path.file_name().unwrap().to_string_lossy().to_string();
        let leftovers = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{prefix}.tmp."))
            })
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_atomic_replace_failure_preserves_checkpoint_and_allows_retry() {
        let path = temp_path();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store.write(record(1, 0, 10)).unwrap();
            store.consolidate(3).unwrap();
        }
        let before = std::fs::read_to_string(&path).unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.fail_atomic_replace = true;
        assert_eq!(store.consolidate(4), Err(PortError::Io));
        assert_eq!(store.last_task_id(), 3);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 6_000);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        store.fail_atomic_replace = false;
        assert!(!store.consolidate(4).unwrap().duplicate);
        assert_eq!(store.replay(0).unwrap()[0].strength_bp, 7_000);
        drop(store);
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 4);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 7_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_ignores_stale_atomic_temp_file() {
        let path = temp_path();
        std::fs::write(&path, "1,0,1,10,5000\n").unwrap();
        let mut temp_name = path.file_name().unwrap().to_os_string();
        temp_name.push(".tmp.crashed");
        let temp_path = path.with_file_name(temp_name);
        std::fs::write(&temp_path, "FASTI-MEMORY-V2,999\npartial").unwrap();

        let mut store = FileMemoryStore::new(&path).unwrap();
        assert_eq!(store.last_task_id(), 0);
        assert!(!store.consolidate(2).unwrap().duplicate);
        drop(store);
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.last_task_id(), 2);
        assert_eq!(reopened.replay(0).unwrap()[0].strength_bp, 6_000);
        let _ = std::fs::remove_file(&temp_path);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_reports_corrupted_v2_checkpoint() {
        let path = temp_path();
        std::fs::write(&path, "FASTI-MEMORY-V2,not-a-number\n").unwrap();
        let result = FileMemoryStore::new(&path);
        assert_eq!(result.err(), Some(PortError::Corrupted));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn faulting_store_injects_all_failure_modes() {
        let cases = [
            (FaultMode::Unavailable, PortError::Unavailable),
            (FaultMode::Corrupted, PortError::Corrupted),
            (FaultMode::Timeout, PortError::Timeout),
            (FaultMode::PartialWrite, PortError::PartialWrite),
        ];
        for (mode, expected) in cases {
            let mut store = FaultingStore::new(mode);
            assert_eq!(store.write(record(1, 0, 10)), Err(expected));
            assert_eq!(store.recall(MemoryKind::Semantic, 0, 10), Err(expected));
            assert_eq!(store.replay(0), Err(expected));
            assert_eq!(store.consolidate(7), Err(expected));
        }
    }

    #[test]
    fn file_store_injects_faults_into_read_and_consolidate() {
        let cases = [
            (FaultMode::Unavailable, PortError::Unavailable),
            (FaultMode::Corrupted, PortError::Corrupted),
            (FaultMode::Timeout, PortError::Timeout),
            (FaultMode::PartialWrite, PortError::PartialWrite),
        ];
        for (mode, expected) in cases {
            let path = temp_path();
            {
                let mut seed = FileMemoryStore::new(&path).unwrap();
                seed.write(record(1, 0, 10)).unwrap();
                seed.consolidate(1).unwrap();
            }
            let before = std::fs::read_to_string(&path).unwrap();
            let mut store = FileMemoryStore::with_faults(&path, mode).unwrap();
            assert_eq!(store.recall(MemoryKind::Semantic, 0, 10), Err(expected));
            assert_eq!(store.replay(0), Err(expected));
            assert_eq!(store.consolidate(7), Err(expected));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn file_store_injects_timeout_and_partial_write() {
        let path = temp_path();
        let mut store = FileMemoryStore::with_faults(&path, FaultMode::Timeout).unwrap();
        assert_eq!(store.write(record(1, 0, 10)), Err(PortError::Timeout));
        assert!(!path.exists());

        store.set_fault_mode(FaultMode::PartialWrite);
        assert_eq!(store.write(record(1, 0, 10)), Err(PortError::PartialWrite));
        assert_eq!(store.len(), 0);
        assert_eq!(std::fs::read(&path).unwrap(), Vec::<u8>::new());
        drop(store);

        assert_eq!(FileMemoryStore::new(&path).unwrap().len(), 0);
        let _ = std::fs::remove_file(&path);
    }
}
