use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::memory::MemoryRecord;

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

pub trait MemoryStorePort {
    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError>;
    fn recall(
        &self,
        kind: u16,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError>;
    fn replay(&self, since_ns: u64) -> Result<Vec<MemoryRecord>, PortError>;
    fn consolidate(&mut self) -> Result<(), PortError>;
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone)]
pub struct InMemoryStore {
    capacity: usize,
    records: VecDeque<MemoryRecord>,
}

impl InMemoryStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            records: VecDeque::with_capacity(capacity),
        }
    }
}

impl MemoryStorePort for InMemoryStore {
    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError> {
        if self.capacity == 0 {
            return Err(PortError::Capacity);
        }
        if self.records.len() == self.capacity {
            self.records.pop_front();
        }
        self.records.push_back(record);
        Ok(())
    }

    fn recall(
        &self,
        kind: u16,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        Ok(self
            .records
            .iter()
            .rev()
            .filter(|record| record.kind == kind && record.time_ns >= since_ns)
            .take(limit)
            .copied()
            .collect())
    }

    fn replay(&self, since_ns: u64) -> Result<Vec<MemoryRecord>, PortError> {
        Ok(self
            .records
            .iter()
            .copied()
            .filter(|record| record.time_ns >= since_ns)
            .collect())
    }

    fn consolidate(&mut self) -> Result<(), PortError> {
        for record in &mut self.records {
            record.strength_bp = (record.strength_bp + 1_000).min(10_000);
        }
        Ok(())
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

#[derive(Debug, Clone)]
pub struct FileMemoryStore {
    path: PathBuf,
    records: Vec<MemoryRecord>,
    fault_mode: FaultMode,
}

impl FileMemoryStore {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, PortError> {
        Self::with_faults(path, FaultMode::None)
    }

    pub fn with_faults(path: impl AsRef<Path>, fault_mode: FaultMode) -> Result<Self, PortError> {
        let path = path.as_ref().to_path_buf();
        let mut store = Self {
            path,
            records: Vec::new(),
            fault_mode,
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

    fn ensure_available(&self) -> Result<(), PortError> {
        match self.fault_mode {
            FaultMode::None => Ok(()),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn load(&mut self) -> Result<(), PortError> {
        self.records.clear();
        if !self.path.exists() {
            return Ok(());
        }
        let reader = BufReader::new(std::fs::File::open(&self.path).map_err(|_| PortError::Io)?);
        for line in reader.lines() {
            let line = line.map_err(|_| PortError::Io)?;
            if line.trim().is_empty() {
                continue;
            }
            self.records.push(parse_record_line(&line)?);
        }
        Ok(())
    }

    fn rewrite_all(&self, records: &[MemoryRecord]) -> Result<(), PortError> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)
            .map_err(|_| PortError::Io)?;
        for record in records {
            writeln!(file, "{}", format_record_line(record)).map_err(|_| PortError::Io)?;
        }
        Ok(())
    }
}

impl MemoryStorePort for FileMemoryStore {
    fn write(&mut self, record: MemoryRecord) -> Result<(), PortError> {
        match self.fault_mode {
            FaultMode::None => {}
            FaultMode::Unavailable => return Err(PortError::Unavailable),
            FaultMode::Corrupted => return Err(PortError::Corrupted),
            FaultMode::Timeout => return Err(PortError::Timeout),
            FaultMode::PartialWrite => {
                let mut file = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)
                    .map_err(|_| PortError::Io)?;
                writeln!(
                    file,
                    "{},{},{},{},",
                    record.id, record.time_ns, record.kind, record.content
                )
                .map_err(|_| PortError::Io)?;
                return Err(PortError::PartialWrite);
            }
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|_| PortError::Io)?;
        writeln!(file, "{}", format_record_line(&record)).map_err(|_| PortError::Io)?;
        self.records.push(record);
        Ok(())
    }

    fn recall(
        &self,
        kind: u16,
        since_ns: u64,
        limit: usize,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.ensure_available()?;
        Ok(self
            .records
            .iter()
            .rev()
            .filter(|record| record.kind == kind && record.time_ns >= since_ns)
            .take(limit)
            .copied()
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

    fn consolidate(&mut self) -> Result<(), PortError> {
        self.ensure_available()?;
        let mut updated = self.records.clone();
        for record in &mut updated {
            record.strength_bp = (record.strength_bp + 1_000).min(10_000);
        }
        self.rewrite_all(&updated)?;
        self.records = updated;
        Ok(())
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultingStore {
    mode: FaultMode,
}

impl FaultingStore {
    pub fn new(mode: FaultMode) -> Self {
        Self { mode }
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
        _kind: u16,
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

    fn consolidate(&mut self) -> Result<(), PortError> {
        match self.mode {
            FaultMode::None => Ok(()),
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
        "{},{},{},{},{}",
        record.id, record.time_ns, record.kind, record.content, record.strength_bp
    )
}

fn parse_record_line(line: &str) -> Result<MemoryRecord, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 5 {
        return Err(PortError::Corrupted);
    }
    let parse_u32 = |value: &str| value.parse::<u32>().map_err(|_| PortError::Corrupted);
    let parse_u64 = |value: &str| value.parse::<u64>().map_err(|_| PortError::Corrupted);
    let parse_u16 = |value: &str| value.parse::<u16>().map_err(|_| PortError::Corrupted);
    Ok(MemoryRecord {
        id: parse_u32(fields[0])?,
        time_ns: parse_u64(fields[1])?,
        kind: parse_u16(fields[2])?,
        content: parse_u64(fields[3])?,
        strength_bp: parse_u16(fields[4])?,
    })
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

    fn record(id: u32, time_ns: u64, content: u64) -> MemoryRecord {
        MemoryRecord {
            id,
            time_ns,
            kind: 1,
            content,
            strength_bp: 5_000,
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
        assert_eq!(store.recall(1, 1, 1).unwrap()[0].content, 30);
        assert!(store.recall(2, 0, 10).unwrap().is_empty());

        store.consolidate().unwrap();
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
            store.consolidate().unwrap();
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
        assert_eq!(reopened.recall(1, 1, 1).unwrap()[0].content, 20);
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
            assert_eq!(store.recall(1, 0, 10), Err(expected));
            assert_eq!(store.replay(0), Err(expected));
            assert_eq!(store.consolidate(), Err(expected));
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
            let mut store = FileMemoryStore::with_faults(&path, mode).unwrap();
            assert_eq!(store.recall(1, 0, 10), Err(expected));
            assert_eq!(store.replay(0), Err(expected));
            assert_eq!(store.consolidate(), Err(expected));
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
        drop(store);

        assert_eq!(
            FileMemoryStore::new(&path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&path);
    }
}
