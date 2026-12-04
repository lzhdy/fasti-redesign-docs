use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::growth_registry::{
    CapabilityDomain, CapabilityRegistrationRequest, ContextAuditClass, CorrectionChannel,
    CorrectionImpact, CorrectionStage, CorrectionTrigger, GrowthCorrectionEvent,
    GrowthObservationSample, GrowthRegistrationRecord, GrowthRegistry, GrowthRegistryError,
    ObservationResult, PlasticityProfile, ProvenanceVersionBundle, MAX_GROWTH_EVIDENCE_REFS,
};
use crate::identity_narrative::{
    IdentityMigrationLedger, IdentityMigrationValueRef, IdentityNarrativeChain,
    IdentityNarrativeStatus, IdentityNarrativeValueRef, IdentityNarrativeVersion,
    MigrationReviewStatus, MigrationReviewStep, ModelMigrationReviewRow,
};
use crate::identity_ownership::{
    IdentityConflict, IdentityConflictKind, IdentityConflictResolution, IdentityEventType,
    IdentityOwnershipEvent, IdentityOwnershipRegistry, IdentityRegistryError, IdentityReviewReason,
    IdentityScopeCode, IdentityUnderstandingReceipt, IdentityValueKind, IdentityValueRecord,
    IdentityValueRegistrationRequest, IdentityValueStatus, IdentityVersionBundle,
    IDENTITY_CONFLICT_CODE_NONE, MAX_IDENTITY_EVIDENCE_REFS, MAX_IDENTITY_FACT_REFS_PER_NARRATIVE,
    MAX_IDENTITY_VALUES, MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE,
};
use crate::memory::{MemoryKind, MemoryRecord};
use crate::stable_provenance::{
    StableCorrectionChannel, StableDomain, StableGateReason, StablePriorKind,
    StablePriorRegistration, StablePriorRegistry, StableProvenanceDisposition,
    StableProvenanceError, StableProvenanceEvent, StableProvenanceLedger, StableProvenanceSource,
    StableScopeKind, StableTargetKind, STABLE_PROVENANCE_SCHEMA_VERSION,
};
#[cfg(test)]
use crate::stable_provenance::{StablePriorRegistrationRequest, StablePriorTerminalRequest};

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
const MEMORY_V4_BACKUP_SUFFIX: &str = ".v4-migration-backup";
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

    fn provenance_events(&self) -> Vec<StableProvenanceEvent> {
        Vec::new()
    }
}

pub(crate) trait RuntimeStableMemoryPort {
    fn record_runtime_memory_event(
        &mut self,
        record: Option<MemoryRecord>,
        event: StableProvenanceEvent,
    ) -> Result<StableProvenanceEvent, PortError>;

    fn replace_runtime_growth_registry(
        &mut self,
        registry: &GrowthRegistry,
    ) -> Result<(), PortError>;

    /// Replaces the whole identity projection in one batch. The ownership
    /// registry, the narrative chain and the migration ledger are committed
    /// together, so a recheck that moved a claim can never be persisted without
    /// the review row that explains it.
    fn replace_runtime_identity_projection(
        &mut self,
        registry: &IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
        migrations: &IdentityMigrationLedger,
    ) -> Result<(), PortError>;

    fn runtime_provenance_events(&self) -> Vec<StableProvenanceEvent>;

    fn runtime_growth_registry(&self) -> &GrowthRegistry;

    fn runtime_identity_registry(&self) -> &IdentityOwnershipRegistry;

    fn runtime_identity_narratives(&self) -> &IdentityNarrativeChain;

    fn runtime_identity_migrations(&self) -> &IdentityMigrationLedger;

    fn runtime_provenance_by_rollback(&self, rollback_id: u64) -> Option<StableProvenanceEvent>;
}

#[derive(Debug, Clone)]
pub struct InMemoryStore {
    capacity: usize,
    records: BTreeMap<(u64, u32), MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), ()>,
    evidence_index: BTreeMap<(u64, u32), u64>,
    relation_index: BTreeMap<(u64, u64, u32), ()>,
    last_task_id: u64,
    provenance: StableProvenanceLedger,
    prior_registry: StablePriorRegistry,
    growth: GrowthRegistry,
    identity: IdentityOwnershipRegistry,
    identity_narratives: IdentityNarrativeChain,
    identity_migrations: IdentityMigrationLedger,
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
            provenance: StableProvenanceLedger::new(),
            prior_registry: StablePriorRegistry::new(),
            growth: GrowthRegistry::new(),
            identity: IdentityOwnershipRegistry::new(),
            identity_narratives: IdentityNarrativeChain::new(),
            identity_migrations: IdentityMigrationLedger::new(),
        }
    }

    pub fn prior_registrations(&self) -> Vec<StablePriorRegistration> {
        self.prior_registry.registrations()
    }

    pub fn provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance.iter().cloned().collect()
    }

    #[cfg(test)]
    pub fn register_synthetic_prior_for_test(
        &mut self,
        request: StablePriorRegistrationRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, PortError> {
        self.prior_registry
            .submit(&mut self.provenance, request, source)
            .map_err(provenance_error)
    }

    #[cfg(test)]
    pub fn terminate_synthetic_prior_for_test(
        &mut self,
        request: StablePriorTerminalRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, PortError> {
        self.prior_registry
            .terminate(&mut self.provenance, request, source)
            .map_err(provenance_error)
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
        let event = slow_consolidation_provenance(
            task_id,
            self.provenance.next_seq(),
            StableProvenanceDisposition::Consolidated,
        );
        self.provenance.record(event).map_err(provenance_error)?;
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
            for outcome in outcomes.iter().filter(|outcome| !outcome.duplicate) {
                let event = slow_consolidation_provenance(
                    outcome.task_id,
                    self.provenance.next_seq(),
                    StableProvenanceDisposition::Consolidated,
                );
                self.provenance.record(event).map_err(provenance_error)?;
            }
            self.last_task_id = last_task_id;
        }
        Ok(outcomes)
    }

    fn provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance.iter().cloned().collect()
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

impl RuntimeStableMemoryPort for InMemoryStore {
    fn record_runtime_memory_event(
        &mut self,
        record: Option<MemoryRecord>,
        event: StableProvenanceEvent,
    ) -> Result<StableProvenanceEvent, PortError> {
        if let Some(record) = record {
            self.write(record)?;
        }
        let mut event = event;
        event.seq = self.provenance.next_seq();
        let seq = event.seq;
        self.provenance.record(event).map_err(provenance_error)?;
        Ok(self
            .provenance
            .get(seq)
            .ok_or(PortError::Corrupted)?
            .clone())
    }

    fn replace_runtime_growth_registry(
        &mut self,
        registry: &GrowthRegistry,
    ) -> Result<(), PortError> {
        self.growth = validated_growth_registry(registry)?;
        Ok(())
    }

    fn replace_runtime_identity_projection(
        &mut self,
        registry: &IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
        migrations: &IdentityMigrationLedger,
    ) -> Result<(), PortError> {
        let (registry, narratives, migrations) =
            validated_identity_projection(registry, narratives, migrations)?;
        self.identity = registry;
        self.identity_narratives = narratives;
        self.identity_migrations = migrations;
        Ok(())
    }

    fn runtime_provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance_events()
    }

    fn runtime_growth_registry(&self) -> &GrowthRegistry {
        &self.growth
    }

    fn runtime_identity_registry(&self) -> &IdentityOwnershipRegistry {
        &self.identity
    }

    fn runtime_identity_narratives(&self) -> &IdentityNarrativeChain {
        &self.identity_narratives
    }

    fn runtime_identity_migrations(&self) -> &IdentityMigrationLedger {
        &self.identity_migrations
    }

    fn runtime_provenance_by_rollback(&self, rollback_id: u64) -> Option<StableProvenanceEvent> {
        self.provenance.by_rollback_id(rollback_id).cloned()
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

fn domain_for_memory_kind(kind: MemoryKind) -> StableDomain {
    match kind {
        MemoryKind::Procedural => StableDomain::Capability,
        MemoryKind::Episodic | MemoryKind::Semantic | MemoryKind::Relational => {
            StableDomain::Experience
        }
    }
}

fn provenance_error(_error: StableProvenanceError) -> PortError {
    PortError::Corrupted
}

fn make_memory_provenance(
    record: &MemoryRecord,
    seq: u64,
    source: StableProvenanceSource,
    channel: StableCorrectionChannel,
    disposition: StableProvenanceDisposition,
) -> StableProvenanceEvent {
    let evidence_refs = if record.evidence_id == 0 {
        Vec::new()
    } else {
        vec![record.evidence_id]
    };
    let scope_kind = if channel == StableCorrectionChannel::LegacyMigration {
        StableScopeKind::LegacyUnspecified
    } else {
        StableScopeKind::Evidence
    };
    StableProvenanceEvent {
        seq,
        envelope_id: 0,
        rollback_id: 0,
        source,
        protocol_version: 0,
        schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
        prompt_version: 0,
        model_version: 0,
        input_snapshot_fingerprint: 0,
        parent_event_id: record.parent_event_id,
        primary_evidence_id: record.evidence_id,
        evidence_refs,
        scope_kind,
        scope_ref: record.evidence_id,
        domain: domain_for_memory_kind(record.kind),
        prior_kind: StablePriorKind::None,
        channel,
        disposition,
        reason_code: StableGateReason::None,
        confidence_bp: record.strength_bp,
        created_at_ns: record.time_ns,
        expires_at_ns: 0,
        counter_seq: 0,
        rollback_to_seq: 0,
        target_kind: StableTargetKind::Memory,
        target_id: u64::from(record.id),
    }
}

fn legacy_provenance(
    record: &MemoryRecord,
    seq: u64,
    source: StableProvenanceSource,
) -> StableProvenanceEvent {
    make_memory_provenance(
        record,
        seq,
        source,
        StableCorrectionChannel::LegacyMigration,
        StableProvenanceDisposition::LegacyEffective,
    )
}

fn runtime_provenance(record: &MemoryRecord, seq: u64) -> StableProvenanceEvent {
    make_memory_provenance(
        record,
        seq,
        StableProvenanceSource::RuntimeNative,
        StableCorrectionChannel::RuntimeNative,
        StableProvenanceDisposition::Accepted,
    )
}

fn slow_consolidation_provenance(
    task_id: u64,
    seq: u64,
    disposition: StableProvenanceDisposition,
) -> StableProvenanceEvent {
    StableProvenanceEvent {
        seq,
        envelope_id: task_id,
        rollback_id: 0,
        source: StableProvenanceSource::RuntimeMaintenance,
        protocol_version: 0,
        schema_version: STABLE_PROVENANCE_SCHEMA_VERSION,
        prompt_version: 0,
        model_version: 0,
        input_snapshot_fingerprint: 0,
        parent_event_id: 0,
        primary_evidence_id: 0,
        evidence_refs: Vec::new(),
        scope_kind: StableScopeKind::MaintenanceWindow,
        scope_ref: task_id,
        domain: StableDomain::General,
        prior_kind: StablePriorKind::None,
        channel: StableCorrectionChannel::SlowConsolidation,
        disposition,
        reason_code: StableGateReason::None,
        confidence_bp: 0,
        created_at_ns: 0,
        expires_at_ns: 0,
        counter_seq: 0,
        rollback_to_seq: 0,
        target_kind: StableTargetKind::None,
        target_id: 0,
    }
}

#[derive(Debug, Clone)]
pub struct FileMemoryStore {
    path: PathBuf,
    journal: MaintenanceJournal,
    records: Vec<MemoryRecord>,
    kind_index: BTreeMap<(u16, u64, u32), MemoryRecord>,
    evidence_index: BTreeMap<(u64, u32), MemoryRecord>,
    relation_index: BTreeMap<(u64, u64, u32), MemoryRecord>,
    provenance: StableProvenanceLedger,
    prior_registry: StablePriorRegistry,
    growth: GrowthRegistry,
    identity: IdentityOwnershipRegistry,
    identity_narratives: IdentityNarrativeChain,
    identity_migrations: IdentityMigrationLedger,
    on_disk_version: Option<u8>,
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
            provenance: StableProvenanceLedger::new(),
            prior_registry: StablePriorRegistry::new(),
            growth: GrowthRegistry::new(),
            identity: IdentityOwnershipRegistry::new(),
            identity_narratives: IdentityNarrativeChain::new(),
            identity_migrations: IdentityMigrationLedger::new(),
            on_disk_version: None,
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

    #[cfg(test)]
    pub(crate) fn inject_atomic_replace_failure(&mut self) {
        self.fail_atomic_replace = true;
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn last_task_id(&self) -> u64 {
        self.last_task_id
    }

    pub fn provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance.iter().cloned().collect()
    }

    pub fn provenance_for_memory(&self, memory_id: u32) -> Option<&StableProvenanceEvent> {
        self.provenance
            .by_target(StableTargetKind::Memory, u64::from(memory_id))
    }

    pub(crate) fn record_runtime_memory_event(
        &mut self,
        record: Option<MemoryRecord>,
        mut event: StableProvenanceEvent,
    ) -> Result<StableProvenanceEvent, PortError> {
        self.ensure_writable()?;
        if self.fault_mode == FaultMode::PartialWrite {
            return Err(PortError::PartialWrite);
        }
        if let Some(record) = record {
            validate_new_record(&record)?;
        }
        let snapshot = self.runtime_mutation_snapshot();
        event.seq = self.provenance.next_seq();
        if let Err(error) = self
            .provenance
            .record(event.clone())
            .map_err(provenance_error)
        {
            self.restore_runtime_mutation_snapshot(snapshot);
            return Err(error);
        }
        let mut updated = self.records.clone();
        if let Some(record) = record {
            updated.push(record);
        }
        if let Err(error) = self.rewrite_all_atomic(&updated, self.last_task_id) {
            self.restore_runtime_mutation_snapshot(snapshot);
            return Err(error);
        }
        self.records = updated;
        self.rebuild_indexes();
        self.provenance
            .get(event.seq)
            .cloned()
            .ok_or(PortError::Corrupted)
    }

    fn runtime_mutation_snapshot(
        &self,
    ) -> (
        StableProvenanceLedger,
        Vec<MemoryRecord>,
        BTreeMap<(u16, u64, u32), MemoryRecord>,
        BTreeMap<(u64, u32), MemoryRecord>,
        BTreeMap<(u64, u64, u32), MemoryRecord>,
        u64,
        Option<u8>,
    ) {
        (
            self.provenance.clone(),
            self.records.clone(),
            self.kind_index.clone(),
            self.evidence_index.clone(),
            self.relation_index.clone(),
            self.last_task_id,
            self.on_disk_version,
        )
    }

    fn restore_runtime_mutation_snapshot(
        &mut self,
        snapshot: (
            StableProvenanceLedger,
            Vec<MemoryRecord>,
            BTreeMap<(u16, u64, u32), MemoryRecord>,
            BTreeMap<(u64, u32), MemoryRecord>,
            BTreeMap<(u64, u64, u32), MemoryRecord>,
            u64,
            Option<u8>,
        ),
    ) {
        self.provenance = snapshot.0;
        self.records = snapshot.1;
        self.kind_index = snapshot.2;
        self.evidence_index = snapshot.3;
        self.relation_index = snapshot.4;
        self.last_task_id = snapshot.5;
        self.on_disk_version = snapshot.6;
    }

    pub fn prior_registrations(&self) -> Vec<StablePriorRegistration> {
        self.prior_registry.registrations()
    }

    pub fn prior(
        &self,
        kind: StablePriorKind,
        prior_token: u32,
    ) -> Option<&StablePriorRegistration> {
        self.prior_registry.get(kind, prior_token)
    }

    #[cfg(test)]
    pub fn register_synthetic_prior_for_test(
        &mut self,
        request: StablePriorRegistrationRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, PortError> {
        let rollback = self.prior_mutation_snapshot();
        let event = self
            .prior_registry
            .submit(&mut self.provenance, request, source)
            .map_err(provenance_error)?;
        let records = self.records.clone();
        if let Err(error) = self.rewrite_all_atomic(&records, self.last_task_id) {
            self.restore_prior_mutation_snapshot(rollback);
            return Err(error);
        }
        self.on_disk_version = Some(4);
        Ok(event)
    }

    #[cfg(test)]
    pub fn terminate_synthetic_prior_for_test(
        &mut self,
        request: StablePriorTerminalRequest,
        source: StableProvenanceSource,
    ) -> Result<StableProvenanceEvent, PortError> {
        let rollback = self.prior_mutation_snapshot();
        let event = self
            .prior_registry
            .terminate(&mut self.provenance, request, source)
            .map_err(provenance_error)?;
        let records = self.records.clone();
        if let Err(error) = self.rewrite_all_atomic(&records, self.last_task_id) {
            self.restore_prior_mutation_snapshot(rollback);
            return Err(error);
        }
        self.on_disk_version = Some(4);
        Ok(event)
    }

    #[cfg(test)]
    fn prior_mutation_snapshot(
        &self,
    ) -> (
        StableProvenanceLedger,
        StablePriorRegistry,
        Vec<MemoryRecord>,
        u64,
        Option<u8>,
    ) {
        (
            self.provenance.clone(),
            self.prior_registry.clone(),
            self.records.clone(),
            self.last_task_id,
            self.on_disk_version,
        )
    }

    #[cfg(test)]
    fn restore_prior_mutation_snapshot(
        &mut self,
        snapshot: (
            StableProvenanceLedger,
            StablePriorRegistry,
            Vec<MemoryRecord>,
            u64,
            Option<u8>,
        ),
    ) {
        self.provenance = snapshot.0;
        self.prior_registry = snapshot.1;
        self.records = snapshot.2;
        self.last_task_id = snapshot.3;
        self.on_disk_version = snapshot.4;
        self.rebuild_indexes();
    }

    pub fn on_disk_version(&self) -> Option<u8> {
        self.on_disk_version
    }

    pub fn migration_backup_path(&self) -> PathBuf {
        let mut backup = self.path.as_os_str().to_os_string();
        backup.push(MEMORY_V4_BACKUP_SUFFIX);
        PathBuf::from(backup)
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
        self.provenance = StableProvenanceLedger::new();
        self.growth = GrowthRegistry::new();
        self.identity = IdentityOwnershipRegistry::new();
        self.identity_narratives = IdentityNarrativeChain::new();
        self.identity_migrations = IdentityMigrationLedger::new();
        self.on_disk_version = None;
        self.last_task_id = 0;
        if !self.path.exists() {
            return Ok(());
        }
        let bytes = std::fs::read(&self.path).map_err(|_| PortError::Io)?;
        let (bytes, has_torn_tail) = complete_prefix(&bytes);
        let text = std::str::from_utf8(&bytes).map_err(|_| PortError::Corrupted)?;
        let mut lines = text.lines();
        let mut header_version: Option<u8> = None;
        let mut provenance_events = Vec::new();
        let mut growth_registrations: Vec<GrowthRegistrationRecord> = Vec::new();
        let mut growth_events: Vec<GrowthCorrectionEvent> = Vec::new();
        let mut growth_samples: Vec<GrowthObservationSample> = Vec::new();
        let mut identity_registrations: Vec<IdentityValueRecord> = Vec::new();
        let mut identity_events: Vec<IdentityOwnershipEvent> = Vec::new();
        let mut identity_conflicts: Vec<IdentityConflict> = Vec::new();
        let mut identity_versions: Vec<IdentityNarrativeVersion> = Vec::new();
        let mut identity_migration_rows: Vec<ModelMigrationReviewRow> = Vec::new();
        let mut memory_provenance_refs = Vec::new();
        let mut disk_next_provenance_seq = 1_u64;
        let mut memory_ids = std::collections::BTreeSet::new();
        if let Some(first) = lines.next() {
            if let Some(header) = first.strip_prefix("FASTI-MEMORY-V4,") {
                let fields: Vec<&str> = header.split(',').collect();
                if fields.len() != 3 {
                    return Err(PortError::Corrupted);
                }
                header_version = Some(4);
                self.on_disk_version = Some(4);
                self.last_task_id = fields[0].parse::<u64>().map_err(|_| PortError::Corrupted)?;
                let schema_version = fields[1].parse::<u16>().map_err(|_| PortError::Corrupted)?;
                if schema_version != STABLE_PROVENANCE_SCHEMA_VERSION {
                    return Err(PortError::Corrupted);
                }
                disk_next_provenance_seq =
                    fields[2].parse::<u64>().map_err(|_| PortError::Corrupted)?;
                if disk_next_provenance_seq == 0 {
                    return Err(PortError::Corrupted);
                }
            } else if let Some(task_id) = first.strip_prefix("FASTI-MEMORY-V3,") {
                header_version = Some(3);
                self.on_disk_version = Some(3);
                self.last_task_id = task_id.parse::<u64>().map_err(|_| PortError::Corrupted)?;
            } else if let Some(task_id) = first.strip_prefix("FASTI-MEMORY-V2,") {
                header_version = Some(2);
                self.on_disk_version = Some(2);
                self.last_task_id = task_id.parse::<u64>().map_err(|_| PortError::Corrupted)?;
            } else if first.starts_with("FASTI-MEMORY-") {
                return Err(PortError::Corrupted);
            } else if !first.trim().is_empty() {
                header_version = Some(1);
                self.on_disk_version = Some(1);
                let record = parse_legacy_record_line(first)?;
                self.records.push(record);
            }
        }
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            match header_version {
                Some(4) => {
                    if let Some(payload) = line.strip_prefix("P,") {
                        let event = StableProvenanceEvent::parse_csv_line(&format!("P,{payload}"))
                            .map_err(provenance_error)?;
                        provenance_events.push(event);
                    } else if let Some(payload) = line.strip_prefix("M,") {
                        let (record, provenance_seq) = parse_v4_record_line(payload)?;
                        if !memory_ids.insert(record.id) {
                            return Err(PortError::Corrupted);
                        }
                        memory_provenance_refs.push((record.id, provenance_seq));
                        self.records.push(record);
                    } else if let Some(payload) = line.strip_prefix("R,") {
                        growth_registrations
                            .push(parse_growth_registration_line(&format!("R,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("G,") {
                        growth_events.push(parse_growth_event_line(&format!("G,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("S,") {
                        growth_samples.push(parse_growth_sample_line(&format!("S,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("IV,") {
                        identity_registrations
                            .push(parse_identity_registration_line(&format!("IV,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("IE,") {
                        identity_events.push(parse_identity_event_line(&format!("IE,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("IC,") {
                        identity_conflicts
                            .push(parse_identity_conflict_line(&format!("IC,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("IN,") {
                        identity_versions
                            .push(parse_identity_narrative_line(&format!("IN,{payload}"))?);
                    } else if let Some(payload) = line.strip_prefix("IT,") {
                        identity_migration_rows
                            .push(parse_identity_migration_line(&format!("IT,{payload}"))?);
                    } else {
                        return Err(PortError::Corrupted);
                    }
                }
                Some(3) => self.records.push(parse_v3_record_line(line)?),
                Some(2) | Some(1) | None => self.records.push(parse_legacy_record_line(line)?),
                Some(_) => return Err(PortError::Corrupted),
            }
        }
        self.rebuild_indexes();
        self.prior_registry = StablePriorRegistry::new();
        match header_version {
            Some(4) => {
                let restored = self
                    .provenance
                    .restore(provenance_events)
                    .map_err(provenance_error)?;
                if restored != self.provenance.len()
                    || self.provenance.next_seq() != disk_next_provenance_seq
                {
                    return Err(PortError::Corrupted);
                }
                for (memory_id, provenance_seq) in &memory_provenance_refs {
                    let event = self
                        .provenance
                        .get(*provenance_seq)
                        .ok_or(PortError::Corrupted)?;
                    if event.target_kind != StableTargetKind::Memory
                        || event.target_id != u64::from(*memory_id)
                    {
                        return Err(PortError::Corrupted);
                    }
                }
                for event in self.provenance.iter() {
                    if event.target_kind == StableTargetKind::Memory {
                        let target_id =
                            u32::try_from(event.target_id).map_err(|_| PortError::Corrupted)?;
                        if !memory_ids.contains(&target_id) {
                            return Err(PortError::Corrupted);
                        }
                    }
                }
                self.prior_registry = StablePriorRegistry::new();
                self.prior_registry
                    .restore(&self.provenance_events())
                    .map_err(provenance_error)?;
                self.growth
                    .restore_journal(growth_registrations, growth_events, growth_samples)
                    .map_err(growth_error)?;
                self.identity = IdentityOwnershipRegistry::restore_journal(
                    identity_registrations,
                    identity_events,
                )
                .map_err(identity_error)?;
                let derived_conflicts: Vec<IdentityConflict> =
                    self.identity.conflicts().cloned().collect();
                if derived_conflicts != identity_conflicts {
                    return Err(PortError::Corrupted);
                }
                self.identity_narratives =
                    IdentityNarrativeChain::restore(identity_versions, &self.identity)
                        .map_err(identity_error)?;
                self.identity_migrations = IdentityMigrationLedger::restore(
                    identity_migration_rows,
                    &self.identity,
                    &self.identity_narratives,
                )
                .map_err(identity_error)?;
            }
            Some(version @ (1 | 2 | 3)) => {
                let source = match version {
                    1 => StableProvenanceSource::LegacyMemoryV1,
                    2 => StableProvenanceSource::LegacyMemoryV2,
                    3 => StableProvenanceSource::LegacyMemoryV3,
                    _ => unreachable!(),
                };
                let events = self
                    .records
                    .iter()
                    .enumerate()
                    .map(|(index, record)| legacy_provenance(record, (index + 1) as u64, source))
                    .collect();
                self.provenance.restore(events).map_err(provenance_error)?;
            }
            None => {}
            Some(_) => return Err(PortError::Corrupted),
        }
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

    fn truncate_and_sync(&self, len: u64) -> Result<(), PortError> {
        truncate_and_sync_path(&self.path, len)
    }

    fn create_v4_migration_backup(&self) -> Result<(), PortError> {
        if self.on_disk_version == Some(4) || !self.path.exists() {
            return Ok(());
        }
        let backup_path = self.migration_backup_path();
        if backup_path.exists() {
            return Ok(());
        }
        let original = std::fs::read(&self.path).map_err(|_| PortError::Io)?;
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = backup_path.file_name().ok_or(PortError::Io)?.to_os_string();
        temp_name.push(format!(".tmp.{}.{}", std::process::id(), counter));
        let temp_path = backup_path.with_file_name(temp_name);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp_path)
            .map_err(|_| PortError::Io)?;
        let result = (|| {
            file.write_all(&original).map_err(|_| PortError::Io)?;
            file.sync_all().map_err(|_| PortError::Io)
        })();
        drop(file);
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp_path);
            return Err(error);
        }
        std::fs::rename(&temp_path, &backup_path).map_err(|_| {
            let _ = std::fs::remove_file(&temp_path);
            PortError::Io
        })
    }

    fn rewrite_all_atomic(
        &mut self,
        records: &[MemoryRecord],
        last_task_id: u64,
    ) -> Result<(), PortError> {
        self.create_v4_migration_backup()?;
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
            writeln!(
                file,
                "FASTI-MEMORY-V4,{last_task_id},{schema_version},{next_seq}",
                schema_version = STABLE_PROVENANCE_SCHEMA_VERSION,
                next_seq = self.provenance.next_seq()
            )
            .map_err(|_| PortError::Io)?;
            for event in self.provenance.iter() {
                writeln!(file, "{}", event.to_csv_line()).map_err(|_| PortError::Io)?;
            }
            for registration in growth_registration_records(&self.growth) {
                writeln!(file, "{}", format_growth_registration_line(&registration))
                    .map_err(|_| PortError::Io)?;
            }
            for event in self.growth.events() {
                writeln!(file, "{}", format_growth_event_line(&event))
                    .map_err(|_| PortError::Io)?;
            }
            for sample in self.growth.samples() {
                writeln!(file, "{}", format_growth_sample_line(&sample))
                    .map_err(|_| PortError::Io)?;
            }
            for record in self.identity.registration_rows() {
                writeln!(file, "{}", format_identity_registration_line(&record))
                    .map_err(|_| PortError::Io)?;
            }
            for event in self.identity.events() {
                writeln!(file, "{}", format_identity_event_line(event))
                    .map_err(|_| PortError::Io)?;
            }
            for conflict in self.identity.conflicts() {
                writeln!(file, "{}", format_identity_conflict_line(conflict))
                    .map_err(|_| PortError::Io)?;
            }
            for version in self.identity_narratives.versions() {
                writeln!(file, "{}", format_identity_narrative_line(version))
                    .map_err(|_| PortError::Io)?;
            }
            for row in self.identity_migrations.rows() {
                writeln!(file, "{}", format_identity_migration_line(row))
                    .map_err(|_| PortError::Io)?;
            }
            for record in records {
                let event = self
                    .provenance_for_memory(record.id)
                    .ok_or(PortError::Corrupted)?;
                writeln!(file, "M,{},{}", format_record_line(record), event.seq)
                    .map_err(|_| PortError::Io)?;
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
        self.on_disk_version = Some(4);
        Ok(())
    }
}

impl RuntimeStableMemoryPort for FileMemoryStore {
    fn record_runtime_memory_event(
        &mut self,
        record: Option<MemoryRecord>,
        event: StableProvenanceEvent,
    ) -> Result<StableProvenanceEvent, PortError> {
        FileMemoryStore::record_runtime_memory_event(self, record, event)
    }

    fn replace_runtime_growth_registry(
        &mut self,
        registry: &GrowthRegistry,
    ) -> Result<(), PortError> {
        self.ensure_writable()?;
        if self.fault_mode == FaultMode::PartialWrite {
            return Err(PortError::PartialWrite);
        }
        let snapshot = self.growth.clone();
        let validated = match validated_growth_registry(registry) {
            Ok(registry) => registry,
            Err(error) => return Err(error),
        };
        self.growth = validated;
        if let Err(error) = self.rewrite_all_atomic(&self.records.clone(), self.last_task_id) {
            self.growth = snapshot;
            return Err(error);
        }
        Ok(())
    }

    fn runtime_provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance_events()
    }

    fn runtime_growth_registry(&self) -> &GrowthRegistry {
        &self.growth
    }

    fn replace_runtime_identity_projection(
        &mut self,
        registry: &IdentityOwnershipRegistry,
        narratives: &IdentityNarrativeChain,
        migrations: &IdentityMigrationLedger,
    ) -> Result<(), PortError> {
        self.ensure_writable()?;
        if self.fault_mode == FaultMode::PartialWrite {
            return Err(PortError::PartialWrite);
        }
        let snapshot = (
            self.identity.clone(),
            self.identity_narratives.clone(),
            self.identity_migrations.clone(),
        );
        let validated = validated_identity_projection(registry, narratives, migrations)?;
        self.identity = validated.0;
        self.identity_narratives = validated.1;
        self.identity_migrations = validated.2;
        if let Err(error) = self.rewrite_all_atomic(&self.records.clone(), self.last_task_id) {
            self.identity = snapshot.0;
            self.identity_narratives = snapshot.1;
            self.identity_migrations = snapshot.2;
            return Err(error);
        }
        Ok(())
    }

    fn runtime_identity_registry(&self) -> &IdentityOwnershipRegistry {
        &self.identity
    }

    fn runtime_identity_narratives(&self) -> &IdentityNarrativeChain {
        &self.identity_narratives
    }

    fn runtime_identity_migrations(&self) -> &IdentityMigrationLedger {
        &self.identity_migrations
    }

    fn runtime_provenance_by_rollback(&self, rollback_id: u64) -> Option<StableProvenanceEvent> {
        self.provenance.by_rollback_id(rollback_id).cloned()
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
        if self.fault_mode == FaultMode::PartialWrite {
            return Err(PortError::PartialWrite);
        }
        let prior_ledger = self.provenance.clone();
        let event = runtime_provenance(&record, self.provenance.next_seq());
        self.provenance.record(event).map_err(provenance_error)?;
        let mut upgraded = self.records.clone();
        upgraded.push(record);
        if let Err(error) = self.rewrite_all_atomic(&upgraded, self.last_task_id) {
            self.provenance = prior_ledger;
            return Err(error);
        }
        self.records = upgraded;
        self.rebuild_indexes();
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
        let snapshot = self.runtime_mutation_snapshot();
        let mut updated = self.records.clone();
        for record in &mut updated {
            record.strength_bp = consolidate_strength(record.strength_bp, 1);
        }
        let event = slow_consolidation_provenance(
            task_id,
            self.provenance.next_seq(),
            StableProvenanceDisposition::Consolidated,
        );
        if let Err(error) = self.provenance.record(event).map_err(provenance_error) {
            self.restore_runtime_mutation_snapshot(snapshot);
            return Err(error);
        }
        if let Err(error) = self.rewrite_all_atomic(&updated, task_id) {
            self.restore_runtime_mutation_snapshot(snapshot);
            return Err(error);
        }
        self.records = updated;
        self.rebuild_indexes();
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
            let snapshot = self.runtime_mutation_snapshot();
            for record in &mut updated {
                record.strength_bp = consolidate_strength(record.strength_bp, applied);
            }
            for outcome in outcomes.iter().filter(|outcome| !outcome.duplicate) {
                let event = slow_consolidation_provenance(
                    outcome.task_id,
                    self.provenance.next_seq(),
                    StableProvenanceDisposition::Consolidated,
                );
                if let Err(error) = self.provenance.record(event).map_err(provenance_error) {
                    self.restore_runtime_mutation_snapshot(snapshot);
                    return Err(error);
                }
            }
            if let Err(error) = self.rewrite_all_atomic(&updated, last_task_id) {
                self.restore_runtime_mutation_snapshot(snapshot);
                return Err(error);
            }
            self.records = updated;
            self.rebuild_indexes();
            self.last_task_id = last_task_id;
        }
        Ok(outcomes)
    }

    fn provenance_events(&self) -> Vec<StableProvenanceEvent> {
        self.provenance.iter().cloned().collect()
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultingStore {
    mode: FaultMode,
    last_task_id: u64,
    growth: GrowthRegistry,
    identity: IdentityOwnershipRegistry,
    identity_narratives: IdentityNarrativeChain,
    identity_migrations: IdentityMigrationLedger,
}

impl FaultingStore {
    pub fn new(mode: FaultMode) -> Self {
        Self {
            mode,
            last_task_id: 0,
            growth: GrowthRegistry::new(),
            identity: IdentityOwnershipRegistry::new(),
            identity_narratives: IdentityNarrativeChain::new(),
            identity_migrations: IdentityMigrationLedger::new(),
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

impl RuntimeStableMemoryPort for FaultingStore {
    fn record_runtime_memory_event(
        &mut self,
        _record: Option<MemoryRecord>,
        _event: StableProvenanceEvent,
    ) -> Result<StableProvenanceEvent, PortError> {
        match self.mode {
            FaultMode::None => Err(PortError::Unavailable),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn replace_runtime_growth_registry(
        &mut self,
        _registry: &GrowthRegistry,
    ) -> Result<(), PortError> {
        match self.mode {
            FaultMode::None => Err(PortError::Unavailable),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn runtime_provenance_events(&self) -> Vec<StableProvenanceEvent> {
        Vec::new()
    }

    fn runtime_growth_registry(&self) -> &GrowthRegistry {
        &self.growth
    }

    fn replace_runtime_identity_projection(
        &mut self,
        _registry: &IdentityOwnershipRegistry,
        _narratives: &IdentityNarrativeChain,
        _migrations: &IdentityMigrationLedger,
    ) -> Result<(), PortError> {
        match self.mode {
            FaultMode::None => Err(PortError::Unavailable),
            FaultMode::Unavailable => Err(PortError::Unavailable),
            FaultMode::Corrupted => Err(PortError::Corrupted),
            FaultMode::Timeout => Err(PortError::Timeout),
            FaultMode::PartialWrite => Err(PortError::PartialWrite),
        }
    }

    fn runtime_identity_registry(&self) -> &IdentityOwnershipRegistry {
        &self.identity
    }

    fn runtime_identity_narratives(&self) -> &IdentityNarrativeChain {
        &self.identity_narratives
    }

    fn runtime_identity_migrations(&self) -> &IdentityMigrationLedger {
        &self.identity_migrations
    }

    fn runtime_provenance_by_rollback(&self, _rollback_id: u64) -> Option<StableProvenanceEvent> {
        None
    }
}

fn identity_error(error: IdentityRegistryError) -> PortError {
    match error {
        IdentityRegistryError::Capacity => PortError::Capacity,
        _ => PortError::Corrupted,
    }
}

fn validated_identity_projection(
    registry: &IdentityOwnershipRegistry,
    narratives: &IdentityNarrativeChain,
    migrations: &IdentityMigrationLedger,
) -> Result<
    (
        IdentityOwnershipRegistry,
        IdentityNarrativeChain,
        IdentityMigrationLedger,
    ),
    PortError,
> {
    let restored_registry = IdentityOwnershipRegistry::restore_journal(
        registry.registration_rows(),
        registry.events().cloned().collect(),
    )
    .map_err(identity_error)?;
    if restored_registry != *registry {
        return Err(PortError::InvalidInput);
    }
    let restored_narratives = IdentityNarrativeChain::restore(
        narratives.versions().cloned().collect(),
        &restored_registry,
    )
    .map_err(identity_error)?;
    if restored_narratives != *narratives {
        return Err(PortError::InvalidInput);
    }
    let restored_migrations = IdentityMigrationLedger::restore(
        migrations.rows().cloned().collect(),
        &restored_registry,
        &restored_narratives,
    )
    .map_err(identity_error)?;
    if restored_migrations != *migrations {
        return Err(PortError::InvalidInput);
    }
    Ok((restored_registry, restored_narratives, restored_migrations))
}

fn growth_error(error: GrowthRegistryError) -> PortError {
    match error {
        GrowthRegistryError::Capacity => PortError::Capacity,
        GrowthRegistryError::UnknownCapability
        | GrowthRegistryError::UnknownSequence
        | GrowthRegistryError::DuplicateToken
        | GrowthRegistryError::DuplicateSequence
        | GrowthRegistryError::InvalidEntry
        | GrowthRegistryError::InvalidTransition
        | GrowthRegistryError::InvalidAudit
        | GrowthRegistryError::InvalidImpact
        | GrowthRegistryError::PersistenceFailed => PortError::Corrupted,
    }
}

fn validated_growth_registry(registry: &GrowthRegistry) -> Result<GrowthRegistry, PortError> {
    let mut restored = GrowthRegistry::new();
    restored
        .restore_journal(
            growth_registration_records(registry),
            registry.events(),
            registry.samples(),
        )
        .map_err(growth_error)?;
    if restored != *registry {
        return Err(PortError::InvalidInput);
    }
    Ok(restored)
}

fn growth_registration_records(registry: &GrowthRegistry) -> Vec<GrowthRegistrationRecord> {
    registry
        .entries()
        .into_iter()
        .map(|entry| GrowthRegistrationRecord {
            seq: entry.registration_seq,
            request: entry.request.clone(),
        })
        .collect()
}

fn csv_evidence_slots(refs: &[u64]) -> String {
    (0..MAX_GROWTH_EVIDENCE_REFS)
        .map(|index| {
            refs.get(index)
                .map(u64::to_string)
                .unwrap_or_else(|| "0".to_string())
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_evidence_slots(
    fields: &[&str],
    len_index: usize,
    start_index: usize,
) -> Result<Vec<u64>, PortError> {
    let declared_len = fields[len_index]
        .parse::<usize>()
        .map_err(|_| PortError::Corrupted)?;
    if declared_len > MAX_GROWTH_EVIDENCE_REFS {
        return Err(PortError::Corrupted);
    }
    let mut refs = Vec::with_capacity(declared_len);
    for index in 0..MAX_GROWTH_EVIDENCE_REFS {
        let value = fields[start_index + index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)?;
        if index < declared_len {
            if value == 0 || refs.contains(&value) {
                return Err(PortError::Corrupted);
            }
            refs.push(value);
        } else if value != 0 {
            return Err(PortError::Corrupted);
        }
    }
    if refs.len() != declared_len {
        return Err(PortError::Corrupted);
    }
    Ok(refs)
}

fn parse_growth_code<T>(code: u16, from: impl Fn(u16) -> Option<T>) -> Result<T, PortError> {
    from(code).ok_or(PortError::Corrupted)
}

fn parse_version_bundle(
    fields: &[&str],
    offset: usize,
) -> Result<ProvenanceVersionBundle, PortError> {
    Ok(ProvenanceVersionBundle {
        schema_version: fields[offset].parse().map_err(|_| PortError::Corrupted)?,
        protocol_version: fields[offset + 1]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        prompt_version: fields[offset + 2]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        model_version: fields[offset + 3]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        eval_set_version: fields[offset + 4]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        snapshot_fingerprint: fields[offset + 5]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
    })
}

fn format_version_bundle(versions: &ProvenanceVersionBundle) -> String {
    [
        versions.schema_version.to_string(),
        versions.protocol_version.to_string(),
        versions.prompt_version.to_string(),
        versions.model_version.to_string(),
        versions.eval_set_version.to_string(),
        versions.snapshot_fingerprint.to_string(),
    ]
    .join(",")
}

fn format_growth_registration_line(record: &GrowthRegistrationRecord) -> String {
    let request = &record.request;
    let mut values = vec![
        "R".to_string(),
        record.seq.to_string(),
        request.domain.code().to_string(),
        request.capability_token.to_string(),
        request.trigger.code().to_string(),
        request.audit_class.code().to_string(),
        request.channel.code().to_string(),
        request.impact.code().to_string(),
        request.scope_ref.to_string(),
        request.task_code.to_string(),
        request.condition_code.to_string(),
        request.evidence_refs.len().to_string(),
        csv_evidence_slots(&request.evidence_refs),
        request.parent_event_id.to_string(),
        request.confidence_bp.to_string(),
        format_version_bundle(&request.versions),
        request.failure_code.to_string(),
        request.resource_code.to_string(),
        request.created_at_ns.to_string(),
        request.expires_at_ns.to_string(),
        request.plasticity.window_start_ns.to_string(),
        request.plasticity.high_efficiency_until_ns.to_string(),
        request.plasticity.decay_curve_code.to_string(),
        request.plasticity.compensation_bp.to_string(),
        request.plasticity.recovery_path_code.to_string(),
    ];
    values[0] = "R".to_string();
    values.join(",")
}

fn parse_growth_registration_line(line: &str) -> Result<GrowthRegistrationRecord, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 37 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    let request = CapabilityRegistrationRequest {
        domain: parse_growth_code(parse_u16(2)?, CapabilityDomain::from_code)?,
        capability_token: parse_u32(3)?,
        trigger: parse_growth_code(parse_u16(4)?, CorrectionTrigger::from_code)?,
        audit_class: parse_growth_code(parse_u16(5)?, ContextAuditClass::from_code)?,
        channel: parse_growth_code(parse_u16(6)?, CorrectionChannel::from_code)?,
        impact: parse_growth_code(parse_u16(7)?, CorrectionImpact::from_code)?,
        scope_ref: parse_u64(8)?,
        task_code: parse_u16(9)?,
        condition_code: parse_u16(10)?,
        evidence_refs: parse_evidence_slots(&fields, 11, 12)?,
        parent_event_id: parse_u64(20)?,
        confidence_bp: parse_u16(21)?,
        versions: parse_version_bundle(&fields, 22)?,
        failure_code: parse_u16(28)?,
        resource_code: parse_u16(29)?,
        created_at_ns: parse_u64(30)?,
        expires_at_ns: parse_u64(31)?,
        plasticity: PlasticityProfile {
            window_start_ns: parse_u64(32)?,
            high_efficiency_until_ns: parse_u64(33)?,
            decay_curve_code: parse_u16(34)?,
            compensation_bp: parse_u16(35)?,
            recovery_path_code: parse_u16(36)?,
        },
    };
    Ok(GrowthRegistrationRecord {
        seq: parse_u64(1)?,
        request,
    })
}

fn format_growth_event_line(event: &GrowthCorrectionEvent) -> String {
    let values = vec![
        "G".to_string(),
        event.seq.to_string(),
        event.domain.code().to_string(),
        event.capability_token.to_string(),
        event.trigger.code().to_string(),
        event.audit_class.code().to_string(),
        event.channel.code().to_string(),
        event.impact.code().to_string(),
        event.stage.code().to_string(),
        event.evidence_refs.len().to_string(),
        csv_evidence_slots(&event.evidence_refs),
        event.counter_evidence_refs.len().to_string(),
        csv_evidence_slots(&event.counter_evidence_refs),
        event.parent_event_id.to_string(),
        event.confidence_bp.to_string(),
        event.scope_ref.to_string(),
        event.task_code.to_string(),
        event.condition_code.to_string(),
        format_version_bundle(&event.versions),
        event.failure_code.to_string(),
        event.resource_code.to_string(),
        event.created_at_ns.to_string(),
        event.expires_at_ns.to_string(),
        event.counter_seq.to_string(),
        event.rollback_to_seq.to_string(),
    ];
    values.join(",")
}

fn parse_growth_event_line(line: &str) -> Result<GrowthCorrectionEvent, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 44 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    Ok(GrowthCorrectionEvent {
        seq: parse_u64(1)?,
        domain: parse_growth_code(parse_u16(2)?, CapabilityDomain::from_code)?,
        capability_token: parse_u32(3)?,
        trigger: parse_growth_code(parse_u16(4)?, CorrectionTrigger::from_code)?,
        audit_class: parse_growth_code(parse_u16(5)?, ContextAuditClass::from_code)?,
        channel: parse_growth_code(parse_u16(6)?, CorrectionChannel::from_code)?,
        impact: parse_growth_code(parse_u16(7)?, CorrectionImpact::from_code)?,
        stage: parse_growth_code(parse_u16(8)?, CorrectionStage::from_code)?,
        evidence_refs: parse_evidence_slots(&fields, 9, 10)?,
        counter_evidence_refs: parse_evidence_slots(&fields, 18, 19)?,
        parent_event_id: parse_u64(27)?,
        confidence_bp: parse_u16(28)?,
        scope_ref: parse_u64(29)?,
        task_code: parse_u16(30)?,
        condition_code: parse_u16(31)?,
        versions: parse_version_bundle(&fields, 32)?,
        failure_code: parse_u16(38)?,
        resource_code: parse_u16(39)?,
        created_at_ns: parse_u64(40)?,
        expires_at_ns: parse_u64(41)?,
        counter_seq: parse_u64(42)?,
        rollback_to_seq: parse_u64(43)?,
    })
}

fn format_growth_sample_line(sample: &GrowthObservationSample) -> String {
    let values = vec![
        "S".to_string(),
        sample.seq.to_string(),
        sample.domain.code().to_string(),
        sample.capability_token.to_string(),
        sample.observed_at_ns.to_string(),
        sample.task_code.to_string(),
        sample.condition_code.to_string(),
        format_version_bundle(&sample.versions),
        sample.evidence_refs.len().to_string(),
        csv_evidence_slots(&sample.evidence_refs),
        sample.result.code().to_string(),
        sample.error_code.to_string(),
        sample.recurrence_ref.to_string(),
        sample.migration_ref.to_string(),
    ];
    values.join(",")
}

fn parse_growth_sample_line(line: &str) -> Result<GrowthObservationSample, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 26 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    Ok(GrowthObservationSample {
        seq: parse_u64(1)?,
        domain: parse_growth_code(parse_u16(2)?, CapabilityDomain::from_code)?,
        capability_token: parse_u32(3)?,
        observed_at_ns: parse_u64(4)?,
        task_code: parse_u16(5)?,
        condition_code: parse_u16(6)?,
        versions: parse_version_bundle(&fields, 7)?,
        evidence_refs: parse_evidence_slots(&fields, 13, 14)?,
        result: parse_growth_code(parse_u16(22)?, ObservationResult::from_code)?,
        error_code: parse_u16(23)?,
        recurrence_ref: parse_u64(24)?,
        migration_ref: parse_u64(25)?,
    })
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

fn parse_v4_record_line(line: &str) -> Result<(MemoryRecord, u64), PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 9 {
        return Err(PortError::Corrupted);
    }
    let provenance_seq = fields[8].parse::<u64>().map_err(|_| PortError::Corrupted)?;
    if provenance_seq == 0 {
        return Err(PortError::Corrupted);
    }
    let record = parse_v3_record_line(&fields[..8].join(","))?;
    Ok((record, provenance_seq))
}

fn parse_identity_code<T>(code: u16, from: impl Fn(u16) -> Option<T>) -> Result<T, PortError> {
    from(code).ok_or(PortError::Corrupted)
}

fn format_identity_u64_slots(refs: &[u64], slots: usize) -> String {
    (0..slots)
        .map(|index| {
            refs.get(index)
                .map(u64::to_string)
                .unwrap_or_else(|| "0".to_string())
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_identity_u64_slots(
    fields: &[&str],
    len_index: usize,
    start_index: usize,
    slots: usize,
) -> Result<Vec<u64>, PortError> {
    let declared_len = fields[len_index]
        .parse::<usize>()
        .map_err(|_| PortError::Corrupted)?;
    if declared_len > slots {
        return Err(PortError::Corrupted);
    }
    let mut refs = Vec::with_capacity(declared_len);
    for index in 0..slots {
        let value = fields[start_index + index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)?;
        if index < declared_len {
            if value == 0 || refs.contains(&value) {
                return Err(PortError::Corrupted);
            }
            refs.push(value);
        } else if value != 0 {
            return Err(PortError::Corrupted);
        }
    }
    Ok(refs)
}

fn format_identity_versions(versions: &IdentityVersionBundle) -> String {
    [
        versions.schema_version.to_string(),
        versions.protocol_version.to_string(),
        versions.prompt_version.to_string(),
        versions.model_version.to_string(),
        versions.eval_set_version.to_string(),
        versions.snapshot_fingerprint.to_string(),
    ]
    .join(",")
}

fn parse_identity_versions(
    fields: &[&str],
    offset: usize,
) -> Result<IdentityVersionBundle, PortError> {
    Ok(IdentityVersionBundle {
        schema_version: fields[offset].parse().map_err(|_| PortError::Corrupted)?,
        protocol_version: fields[offset + 1]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        prompt_version: fields[offset + 2]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        model_version: fields[offset + 3]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        eval_set_version: fields[offset + 4]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        snapshot_fingerprint: fields[offset + 5]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
    })
}

fn format_identity_understanding(receipt: Option<&IdentityUnderstandingReceipt>) -> Vec<String> {
    let flag = u8::from(receipt.is_some());
    let receipt = receipt.copied().unwrap_or_default();
    vec![
        flag.to_string(),
        receipt.language_request_id.to_string(),
        receipt.text_byte_length.to_string(),
        receipt.text_fingerprint.to_string(),
        receipt.input_snapshot_fingerprint.to_string(),
        receipt.reason_code.to_string(),
        receipt.alternative_code.to_string(),
    ]
}

fn parse_identity_understanding(
    fields: &[&str],
    flag_index: usize,
) -> Result<Option<IdentityUnderstandingReceipt>, PortError> {
    let receipt = IdentityUnderstandingReceipt {
        language_request_id: fields[flag_index + 1]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        text_byte_length: fields[flag_index + 2]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        text_fingerprint: fields[flag_index + 3]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        input_snapshot_fingerprint: fields[flag_index + 4]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        reason_code: fields[flag_index + 5]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
        alternative_code: fields[flag_index + 6]
            .parse()
            .map_err(|_| PortError::Corrupted)?,
    };
    match fields[flag_index]
        .parse::<u8>()
        .map_err(|_| PortError::Corrupted)?
    {
        0 => {
            if receipt != IdentityUnderstandingReceipt::default() {
                return Err(PortError::Corrupted);
            }
            Ok(None)
        }
        1 => Ok(Some(receipt)),
        _ => Err(PortError::Corrupted),
    }
}

fn format_identity_value_ref_slots(refs: &[IdentityNarrativeValueRef]) -> String {
    (0..MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE)
        .flat_map(|index| {
            let reference = refs.get(index);
            [
                reference
                    .map(|entry| entry.value_token.to_string())
                    .unwrap_or_else(|| "0".to_string()),
                reference
                    .map(|entry| entry.claim_event_seq.to_string())
                    .unwrap_or_else(|| "0".to_string()),
            ]
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_identity_value_ref_slots(
    fields: &[&str],
    len_index: usize,
    start_index: usize,
) -> Result<Vec<IdentityNarrativeValueRef>, PortError> {
    let declared_len = fields[len_index]
        .parse::<usize>()
        .map_err(|_| PortError::Corrupted)?;
    if declared_len > MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE {
        return Err(PortError::Corrupted);
    }
    let mut refs: Vec<IdentityNarrativeValueRef> = Vec::with_capacity(declared_len);
    for index in 0..MAX_IDENTITY_VALUE_REFS_PER_NARRATIVE {
        let offset = start_index + index * 2;
        let value_token = fields[offset]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)?;
        let claim_event_seq = fields[offset + 1]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)?;
        if index < declared_len {
            if value_token == 0
                || claim_event_seq == 0
                || refs.iter().any(|entry| entry.value_token == value_token)
            {
                return Err(PortError::Corrupted);
            }
            refs.push(IdentityNarrativeValueRef {
                value_token,
                claim_event_seq,
            });
        } else if value_token != 0 || claim_event_seq != 0 {
            return Err(PortError::Corrupted);
        }
    }
    Ok(refs)
}

fn format_migration_ref_slots(refs: &[IdentityMigrationValueRef]) -> String {
    (0..MAX_IDENTITY_VALUES)
        .flat_map(|index| {
            let reference = refs.get(index);
            [
                reference
                    .map(|entry| entry.value_token.to_string())
                    .unwrap_or_else(|| "0".to_string()),
                reference
                    .map(|entry| entry.recheck_event_seq.to_string())
                    .unwrap_or_else(|| "0".to_string()),
                reference
                    .map(|entry| entry.resolved_status.code().to_string())
                    .unwrap_or_else(|| "0".to_string()),
            ]
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_migration_ref_slots(
    fields: &[&str],
    len_index: usize,
    start_index: usize,
) -> Result<Vec<IdentityMigrationValueRef>, PortError> {
    let declared_len = fields[len_index]
        .parse::<usize>()
        .map_err(|_| PortError::Corrupted)?;
    if declared_len > MAX_IDENTITY_VALUES {
        return Err(PortError::Corrupted);
    }
    let mut refs: Vec<IdentityMigrationValueRef> = Vec::with_capacity(declared_len);
    for index in 0..MAX_IDENTITY_VALUES {
        let offset = start_index + index * 3;
        let value_token = fields[offset]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)?;
        let recheck_event_seq = fields[offset + 1]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)?;
        let status_code = fields[offset + 2]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)?;
        if index < declared_len {
            if value_token == 0
                || recheck_event_seq == 0
                || refs.iter().any(|entry| entry.value_token == value_token)
            {
                return Err(PortError::Corrupted);
            }
            refs.push(IdentityMigrationValueRef {
                value_token,
                recheck_event_seq,
                resolved_status: parse_identity_code(status_code, IdentityValueStatus::from_code)?,
            });
        } else if value_token != 0 || recheck_event_seq != 0 || status_code != 0 {
            return Err(PortError::Corrupted);
        }
    }
    Ok(refs)
}

fn format_identity_registration_line(record: &IdentityValueRecord) -> String {
    let request = &record.request;
    let mut values = vec![
        "IV".to_string(),
        record.seq.to_string(),
        request.value_token.to_string(),
        request.content_token.to_string(),
        request.content_fingerprint.to_string(),
        request.kind.code().to_string(),
        request.initial_status.code().to_string(),
        request.source.code().to_string(),
        request.source_ref.to_string(),
        request.scope.code().to_string(),
        request.scope_ref.to_string(),
        request.evidence_refs.len().to_string(),
        format_identity_u64_slots(&request.evidence_refs, MAX_IDENTITY_EVIDENCE_REFS),
    ];
    values.extend(format_identity_understanding(
        request.understanding.as_ref(),
    ));
    values.push(request.parent_event_id.to_string());
    values.push(request.confidence_bp.to_string());
    values.push(format_identity_versions(&request.versions));
    values.push(request.created_at_ns.to_string());
    values.push(request.expires_at_ns.to_string());
    values.join(",")
}

fn parse_identity_registration_line(line: &str) -> Result<IdentityValueRecord, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 37 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    let request = IdentityValueRegistrationRequest {
        value_token: parse_u32(2)?,
        content_token: parse_u64(3)?,
        content_fingerprint: parse_u64(4)?,
        kind: parse_identity_code(parse_u16(5)?, IdentityValueKind::from_code)?,
        initial_status: parse_identity_code(parse_u16(6)?, IdentityValueStatus::from_code)?,
        source: parse_identity_code(parse_u16(7)?, StableProvenanceSource::from_code)?,
        source_ref: parse_u64(8)?,
        scope: parse_identity_code(parse_u16(9)?, IdentityScopeCode::from_code)?,
        scope_ref: parse_u64(10)?,
        evidence_refs: parse_identity_u64_slots(&fields, 11, 12, MAX_IDENTITY_EVIDENCE_REFS)?,
        understanding: parse_identity_understanding(&fields, 20)?,
        parent_event_id: parse_u32(27)?,
        confidence_bp: parse_u16(28)?,
        versions: parse_identity_versions(&fields, 29)?,
        created_at_ns: parse_u64(35)?,
        expires_at_ns: parse_u64(36)?,
    };
    Ok(IdentityValueRecord {
        seq: parse_u64(1)?,
        current_status: request.initial_status,
        current_scope: request.scope,
        latest_event_seq: 0,
        last_event_at_ns: 0,
        interpretation_version: 0,
        interpretation_fingerprint: 0,
        review_due_at_ns: 0,
        rollback_to_seq: 0,
        request,
    })
}

fn format_identity_event_line(event: &IdentityOwnershipEvent) -> String {
    let mut values = vec![
        "IE".to_string(),
        event.seq.to_string(),
        event.value_token.to_string(),
        event.event_type.code().to_string(),
        event.from_status.code().to_string(),
        event.to_status.code().to_string(),
        event.reason.code().to_string(),
        event.support_refs.len().to_string(),
        format_identity_u64_slots(&event.support_refs, MAX_IDENTITY_EVIDENCE_REFS),
        event.counter_refs.len().to_string(),
        format_identity_u64_slots(&event.counter_refs, MAX_IDENTITY_EVIDENCE_REFS),
        event.alternative_code.to_string(),
        event.review_due_at_ns.to_string(),
        event.confidence_bp.to_string(),
        event.parent_event_seq.to_string(),
        event.rollback_to_seq.to_string(),
        event.scope.code().to_string(),
    ];
    values.extend(format_identity_understanding(event.understanding.as_ref()));
    values.push(format_identity_versions(&event.versions));
    values.push(event.conflict_seq.to_string());
    values.push(event.conflict_code.to_string());
    values.push(event.at_ns.to_string());
    values.join(",")
}

fn parse_identity_event_line(line: &str) -> Result<IdentityOwnershipEvent, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 47 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    Ok(IdentityOwnershipEvent {
        seq: parse_u64(1)?,
        value_token: parse_u32(2)?,
        event_type: parse_identity_code(parse_u16(3)?, IdentityEventType::from_code)?,
        from_status: parse_identity_code(parse_u16(4)?, IdentityValueStatus::from_code)?,
        to_status: parse_identity_code(parse_u16(5)?, IdentityValueStatus::from_code)?,
        reason: parse_identity_code(parse_u16(6)?, IdentityReviewReason::from_code)?,
        support_refs: parse_identity_u64_slots(&fields, 7, 8, MAX_IDENTITY_EVIDENCE_REFS)?,
        counter_refs: parse_identity_u64_slots(&fields, 16, 17, MAX_IDENTITY_EVIDENCE_REFS)?,
        alternative_code: parse_u16(25)?,
        review_due_at_ns: parse_u64(26)?,
        confidence_bp: parse_u16(27)?,
        parent_event_seq: parse_u64(28)?,
        rollback_to_seq: parse_u64(29)?,
        scope: parse_identity_code(parse_u16(30)?, IdentityScopeCode::from_code)?,
        understanding: parse_identity_understanding(&fields, 31)?,
        versions: parse_identity_versions(&fields, 38)?,
        conflict_seq: parse_u64(44)?,
        conflict_code: parse_u16(45)?,
        at_ns: parse_u64(46)?,
    })
}

fn format_identity_conflict_line(conflict: &IdentityConflict) -> String {
    let values = vec![
        "IC".to_string(),
        conflict.seq.to_string(),
        conflict.value_token.to_string(),
        conflict.kind.code().to_string(),
        conflict.support_refs.len().to_string(),
        format_identity_u64_slots(&conflict.support_refs, MAX_IDENTITY_EVIDENCE_REFS),
        conflict.counter_refs.len().to_string(),
        format_identity_u64_slots(&conflict.counter_refs, MAX_IDENTITY_EVIDENCE_REFS),
        u8::from(conflict.safety_hold).to_string(),
        u8::from(conflict.dissent_alive).to_string(),
        conflict.opened_at_ns.to_string(),
        conflict.opened_by_event_seq.to_string(),
        conflict
            .resolution
            .map(IdentityConflictResolution::code)
            .unwrap_or(IDENTITY_CONFLICT_CODE_NONE)
            .to_string(),
        conflict.resolved_at_ns.to_string(),
        conflict.resolved_by_event_seq.to_string(),
    ];
    values.join(",")
}

fn parse_identity_conflict_line(line: &str) -> Result<IdentityConflict, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 29 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u32 = |index: usize| {
        fields[index]
            .parse::<u32>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_flag = |index: usize| match parse_u16(index)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(PortError::Corrupted),
    };
    let resolution_code = parse_u16(26)?;
    let resolution = if resolution_code == IDENTITY_CONFLICT_CODE_NONE {
        None
    } else {
        Some(parse_identity_code(
            resolution_code,
            IdentityConflictResolution::from_code,
        )?)
    };
    Ok(IdentityConflict {
        seq: parse_u64(1)?,
        value_token: parse_u32(2)?,
        kind: parse_identity_code(parse_u16(3)?, IdentityConflictKind::from_code)?,
        support_refs: parse_identity_u64_slots(&fields, 4, 5, MAX_IDENTITY_EVIDENCE_REFS)?,
        counter_refs: parse_identity_u64_slots(&fields, 13, 14, MAX_IDENTITY_EVIDENCE_REFS)?,
        safety_hold: parse_flag(22)?,
        dissent_alive: parse_flag(23)?,
        opened_at_ns: parse_u64(24)?,
        opened_by_event_seq: parse_u64(25)?,
        resolution,
        resolved_at_ns: parse_u64(27)?,
        resolved_by_event_seq: parse_u64(28)?,
    })
}

fn format_identity_narrative_line(version: &IdentityNarrativeVersion) -> String {
    let values = vec![
        "IN".to_string(),
        version.seq.to_string(),
        version.parent_seq.to_string(),
        version.status.code().to_string(),
        version.reason.code().to_string(),
        version.content_token.to_string(),
        version.content_fingerprint.to_string(),
        version.value_refs.len().to_string(),
        format_identity_value_ref_slots(&version.value_refs),
        version.fact_refs.len().to_string(),
        format_identity_u64_slots(&version.fact_refs, MAX_IDENTITY_FACT_REFS_PER_NARRATIVE),
        version.rollback_to_seq.to_string(),
        format_identity_versions(&version.versions),
        version.at_ns.to_string(),
    ];
    values.join(",")
}

fn parse_identity_narrative_line(line: &str) -> Result<IdentityNarrativeVersion, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 41 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    Ok(IdentityNarrativeVersion {
        seq: parse_u64(1)?,
        parent_seq: parse_u64(2)?,
        status: parse_identity_code(parse_u16(3)?, IdentityNarrativeStatus::from_code)?,
        reason: parse_identity_code(parse_u16(4)?, IdentityReviewReason::from_code)?,
        content_token: parse_u64(5)?,
        content_fingerprint: parse_u64(6)?,
        value_refs: parse_identity_value_ref_slots(&fields, 7, 8)?,
        fact_refs: parse_identity_u64_slots(&fields, 24, 25, MAX_IDENTITY_FACT_REFS_PER_NARRATIVE)?,
        rollback_to_seq: parse_u64(33)?,
        versions: parse_identity_versions(&fields, 34)?,
        at_ns: parse_u64(40)?,
    })
}

fn format_identity_migration_line(row: &ModelMigrationReviewRow) -> String {
    let values = vec![
        "IT".to_string(),
        row.seq.to_string(),
        row.review_seq.to_string(),
        row.step.code().to_string(),
        format_identity_versions(&row.from_versions),
        format_identity_versions(&row.to_versions),
        row.input_snapshot_fingerprint.to_string(),
        row.affected_refs.len().to_string(),
        format_migration_ref_slots(&row.affected_refs),
        row.evidence_refs.len().to_string(),
        format_identity_u64_slots(&row.evidence_refs, MAX_IDENTITY_EVIDENCE_REFS),
        row.status.code().to_string(),
        row.reason.code().to_string(),
        row.result_code.to_string(),
        row.rollback_narrative_seq.to_string(),
        row.at_ns.to_string(),
    ];
    values.join(",")
}

fn parse_identity_migration_line(line: &str) -> Result<ModelMigrationReviewRow, PortError> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 128 {
        return Err(PortError::Corrupted);
    }
    let parse_u16 = |index: usize| {
        fields[index]
            .parse::<u16>()
            .map_err(|_| PortError::Corrupted)
    };
    let parse_u64 = |index: usize| {
        fields[index]
            .parse::<u64>()
            .map_err(|_| PortError::Corrupted)
    };
    Ok(ModelMigrationReviewRow {
        seq: parse_u64(1)?,
        review_seq: parse_u64(2)?,
        step: parse_identity_code(parse_u16(3)?, MigrationReviewStep::from_code)?,
        from_versions: parse_identity_versions(&fields, 4)?,
        to_versions: parse_identity_versions(&fields, 10)?,
        input_snapshot_fingerprint: parse_u64(16)?,
        affected_refs: parse_migration_ref_slots(&fields, 17, 18)?,
        evidence_refs: parse_identity_u64_slots(&fields, 114, 115, MAX_IDENTITY_EVIDENCE_REFS)?,
        status: parse_identity_code(parse_u16(123)?, MigrationReviewStatus::from_code)?,
        reason: parse_identity_code(parse_u16(124)?, IdentityReviewReason::from_code)?,
        result_code: parse_u16(125)?,
        rollback_narrative_seq: parse_u64(126)?,
        at_ns: parse_u64(127)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity_narrative::{IdentityNarrativeRequest, ModelMigrationReviewRequest};
    use crate::identity_ownership::{
        IdentityConflictOpenRequest, IdentityConflictResolveRequest, IdentityTransitionRequest,
        IDENTITY_LEDGER_SCHEMA_VERSION,
    };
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
    fn in_memory_store_starts_with_empty_prior_registry_and_keeps_priors_volatile() {
        let mut store = InMemoryStore::new(4);
        assert!(store.prior_registrations().is_empty());
        assert!(store.provenance_events().is_empty());
        let registered = store
            .register_synthetic_prior_for_test(
                StablePriorRegistrationRequest {
                    kind: StablePriorKind::Fact,
                    prior_token: 3,
                    scope_kind: StableScopeKind::Evidence,
                    scope_ref: 30,
                    domain: StableDomain::General,
                    evidence_refs: vec![301],
                    risk_reason: StableGateReason::None,
                    confidence_bp: 1_000,
                    created_at_ns: 10,
                    expires_at_ns: 0,
                },
                StableProvenanceSource::LanguageScriptedTest,
            )
            .unwrap();
        assert_eq!(store.prior_registrations().len(), 1);
        assert_eq!(
            store
                .terminate_synthetic_prior_for_test(
                    StablePriorTerminalRequest {
                        kind: StablePriorKind::Fact,
                        prior_token: 3,
                        status: crate::stable_provenance::StablePriorStatus::Held,
                        evidence_refs: vec![],
                        reason: StableGateReason::KindNotEnabled,
                        confidence_bp: 100,
                        at_ns: 20,
                        expected_seq: registered.seq,
                    },
                    StableProvenanceSource::LanguageScriptedTest
                )
                .unwrap()
                .seq,
            2
        );
        assert_eq!(
            store.prior_registrations()[0].status,
            crate::stable_provenance::StablePriorStatus::Held
        );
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
    fn file_store_tags_legacy_v1_v2_v3_provenance_and_preserves_migration_backup() {
        let cases = [
            (
                "1,0,1,10,6000\n",
                StableProvenanceSource::LegacyMemoryV1,
                "v1",
            ),
            (
                "FASTI-MEMORY-V2,0\n1,0,1,10,6000\n",
                StableProvenanceSource::LegacyMemoryV2,
                "v2",
            ),
            (
                "FASTI-MEMORY-V3,0\n1,0,0,10,6000,0,0,0\n",
                StableProvenanceSource::LegacyMemoryV3,
                "v3",
            ),
        ];
        for (raw_source, expected_source, label) in cases {
            let path = temp_path();
            std::fs::write(&path, raw_source).unwrap();
            let original_bytes = std::fs::read(&path).unwrap();
            let mut store = FileMemoryStore::new(&path).unwrap();
            assert_eq!(store.provenance_events()[0].source, expected_source);
            assert_eq!(
                store.provenance_events()[0].disposition,
                StableProvenanceDisposition::LegacyEffective
            );
            store.write(record(2, 1, 20)).unwrap();
            assert_eq!(
                std::fs::read(store.migration_backup_path()).unwrap(),
                original_bytes
            );
            let raw_v4 = std::fs::read_to_string(&path).unwrap();
            assert!(raw_v4.starts_with("FASTI-MEMORY-V4,0,1,3\n"), "{label}");
            drop(store);
            let reopened = FileMemoryStore::new(&path).unwrap();
            assert_eq!(reopened.provenance_events().len(), 2);
            assert_eq!(
                reopened.provenance_for_memory(1).unwrap().source,
                expected_source
            );
            assert_eq!(
                reopened.provenance_for_memory(2).unwrap().source,
                StableProvenanceSource::RuntimeNative
            );
            let _ = std::fs::remove_file(&path);
            let backup = {
                let store = FileMemoryStore::new(&path).unwrap();
                store.migration_backup_path()
            };
            let _ = std::fs::remove_file(backup);
        }
    }

    #[test]
    fn file_store_failed_legacy_migration_keeps_original_bytes_and_cleans_temp_files() {
        let path = temp_path();
        let original = "FASTI-MEMORY-V2,0\n1,0,1,10,6000\n";
        std::fs::write(&path, original).unwrap();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.fail_atomic_replace = true;
        assert_eq!(store.write(record(2, 1, 20)), Err(PortError::Io));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        assert_eq!(store.len(), 1);
        assert_eq!(store.on_disk_version(), Some(2));
        assert_eq!(store.provenance_events().len(), 1);
        assert!(store.migration_backup_path().exists());
        let prefix = path.file_name().unwrap().to_string_lossy().to_string();
        let memory_temp_leftovers = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{prefix}.tmp."))
            })
            .count();
        assert_eq!(memory_temp_leftovers, 0);

        store.fail_atomic_replace = false;
        store.write(record(2, 1, 20)).unwrap();
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .starts_with("FASTI-MEMORY-V4,0,1,3\n"));
        let backup = store.migration_backup_path();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(backup);
    }

    #[test]
    fn file_store_v4_truncates_torn_tail_without_losing_complete_journal() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 7, 10)).unwrap();
        drop(store);
        let complete_bytes = std::fs::read(&path).unwrap();
        let torn = format!(
            "{}M,2,8,1,20,5000,102,2,0,2",
            String::from_utf8(complete_bytes.clone()).unwrap()
        );
        std::fs::write(&path, torn).unwrap();

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened.provenance_events().len(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), complete_bytes);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_v4_native_write_round_trips_closed_provenance_contract() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.write(record(1, 7, 10)).unwrap();
        let event = store.provenance_for_memory(1).unwrap().clone();
        assert_eq!(event.source, StableProvenanceSource::RuntimeNative);
        assert_eq!(event.channel, StableCorrectionChannel::RuntimeNative);
        assert_eq!(event.disposition, StableProvenanceDisposition::Accepted);
        assert_eq!(event.domain, StableDomain::Experience);
        assert_eq!(event.target_kind, StableTargetKind::Memory);
        assert_eq!(event.target_id, 1);
        assert_eq!(event.evidence_refs, vec![101]);
        drop(store);

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.starts_with("FASTI-MEMORY-V4,0,1,2\n"));
        assert!(raw.contains("\nM,1,7,1,10,5000,101,1,0,1\n"));
        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(reopened.on_disk_version(), Some(4));
        assert_eq!(reopened.provenance_for_memory(1).unwrap().clone(), event);
        let _ = std::fs::remove_file(&path);
    }

    fn synthetic_prior_request() -> StablePriorRegistrationRequest {
        StablePriorRegistrationRequest {
            kind: StablePriorKind::SocialNorm,
            prior_token: 42,
            scope_kind: StableScopeKind::Evidence,
            scope_ref: 420,
            domain: StableDomain::General,
            evidence_refs: vec![4_201],
            risk_reason: StableGateReason::None,
            confidence_bp: 2_500,
            created_at_ns: 100,
            expires_at_ns: 0,
        }
    }

    #[test]
    fn file_store_persists_empty_default_and_synthetic_prior_lifecycle() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        assert!(store.prior_registrations().is_empty());

        let registered = store
            .register_synthetic_prior_for_test(
                synthetic_prior_request(),
                StableProvenanceSource::ScriptedAdapter,
            )
            .unwrap();
        let countered = store
            .terminate_synthetic_prior_for_test(
                StablePriorTerminalRequest {
                    kind: StablePriorKind::SocialNorm,
                    prior_token: 42,
                    status: crate::stable_provenance::StablePriorStatus::Countered,
                    evidence_refs: vec![4_202],
                    reason: StableGateReason::InvalidRelation,
                    confidence_bp: 500,
                    at_ns: 200,
                    expected_seq: registered.seq,
                },
                StableProvenanceSource::ScriptedAdapter,
            )
            .unwrap();
        assert_eq!(store.len(), 0);
        assert_eq!(store.prior_registrations().len(), 1);
        drop(store);

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.starts_with("FASTI-MEMORY-V4,0,1,3\n"));
        assert!(raw.contains(&registered.to_csv_line()));
        assert!(raw.contains(&countered.to_csv_line()));
        assert!(!raw.contains("\nM,"));

        let reopened = FileMemoryStore::new(&path).unwrap();
        let state = reopened.prior(StablePriorKind::SocialNorm, 42).unwrap();
        assert_eq!(
            state.status,
            crate::stable_provenance::StablePriorStatus::Countered
        );
        assert_eq!(state.counter_seq, registered.seq);
        assert_eq!(state.counter_evidence_refs, vec![4_202]);
        assert_eq!(reopened.provenance_events().len(), 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_prior_atomic_failure_rolls_back_and_allows_retry() {
        let path = temp_path();
        let mut store = FileMemoryStore::new(&path).unwrap();
        store.fail_atomic_replace = true;
        assert_eq!(
            store.register_synthetic_prior_for_test(
                synthetic_prior_request(),
                StableProvenanceSource::ScriptedAdapter
            ),
            Err(PortError::Io)
        );
        assert!(store.prior_registrations().is_empty());
        assert_eq!(store.provenance_events().len(), 0);
        assert!(!path.exists());

        store.fail_atomic_replace = false;
        let registered = store
            .register_synthetic_prior_for_test(
                synthetic_prior_request(),
                StableProvenanceSource::ScriptedAdapter,
            )
            .unwrap();
        assert_eq!(registered.seq, 1);
        assert_eq!(store.prior_registrations().len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_v4_rejects_unknown_header_orphan_reference_and_bad_journal() {
        let unknown_path = temp_path();
        std::fs::write(&unknown_path, "FASTI-MEMORY-V5,0,1,1\n").unwrap();
        assert_eq!(
            FileMemoryStore::new(&unknown_path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&unknown_path);

        let orphan_path = temp_path();
        std::fs::write(
            &orphan_path,
            "FASTI-MEMORY-V4,0,1,1\nM,1,7,1,10,5000,101,1,0,1\n",
        )
        .unwrap();
        assert_eq!(
            FileMemoryStore::new(&orphan_path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&orphan_path);

        let bad_sequence_path = temp_path();
        let memory_record = record(1, 7, 10);
        let provenance_event = runtime_provenance(&memory_record, 1);
        std::fs::write(
            &bad_sequence_path,
            format!(
                "FASTI-MEMORY-V4,0,1,99\n{}\n",
                provenance_event.to_csv_line()
            ),
        )
        .unwrap();
        assert_eq!(
            FileMemoryStore::new(&bad_sequence_path).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&bad_sequence_path);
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
        assert!(raw.starts_with("FASTI-MEMORY-V4,6,1,4\n"));
        assert_eq!(
            reopened
                .provenance_events()
                .iter()
                .map(|event| event.disposition)
                .collect::<Vec<_>>(),
            vec![
                StableProvenanceDisposition::LegacyEffective,
                StableProvenanceDisposition::Consolidated,
                StableProvenanceDisposition::Consolidated,
            ]
        );
        assert!(reopened.migration_backup_path().exists());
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
        let _ = std::fs::remove_file(reopened.migration_backup_path());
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
        assert!(!path.exists());
        drop(store);

        assert_eq!(FileMemoryStore::new(&path).unwrap().len(), 0);
        let _ = std::fs::remove_file(&path);
    }

    fn growth_versions() -> ProvenanceVersionBundle {
        ProvenanceVersionBundle {
            schema_version: 1,
            protocol_version: 1,
            prompt_version: 1,
            model_version: 3,
            eval_set_version: 2,
            snapshot_fingerprint: 42,
        }
    }

    fn persisted_growth_journal() -> GrowthRegistry {
        let mut registry = GrowthRegistry::new();
        registry
            .register_capability(CapabilityRegistrationRequest {
                domain: CapabilityDomain::Skill,
                capability_token: 301,
                trigger: CorrectionTrigger::TaskFailure,
                audit_class: ContextAuditClass::CapabilityGap,
                channel: CorrectionChannel::SlowConsolidation,
                impact: CorrectionImpact::CapabilityDomain,
                scope_ref: 40_001,
                task_code: 7,
                condition_code: 2,
                evidence_refs: vec![501, 502],
                parent_event_id: 901,
                confidence_bp: 6_000,
                versions: growth_versions(),
                failure_code: 4,
                resource_code: 1,
                created_at_ns: 1_000,
                expires_at_ns: 0,
                plasticity: PlasticityProfile::default(),
            })
            .unwrap();
        registry.collect_evidence(1, vec![501, 502], 2_000).unwrap();
        registry
            .add_observation(
                CapabilityDomain::Skill,
                301,
                crate::growth_registry::GrowthObservationRequest {
                    task_code: 7,
                    condition_code: 2,
                    versions: growth_versions(),
                    evidence_refs: vec![601],
                    result: ObservationResult::Success,
                    error_code: 0,
                    recurrence_ref: 0,
                    migration_ref: 0,
                    observed_at_ns: 3_000,
                },
            )
            .unwrap();
        registry
    }

    #[test]
    fn growth_rgs_csv_journal_round_trips_through_file_store() {
        let path = temp_path();
        let expected = persisted_growth_journal();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store
                .replace_runtime_growth_registry(&expected)
                .expect("growth replace");
        }

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.lines().any(|line| line.starts_with("R,")));
        assert!(raw.lines().any(|line| line.starts_with("G,")));
        assert!(raw.lines().any(|line| line.starts_with("S,")));

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(*reopened.runtime_growth_registry(), expected);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_store_rejects_bad_unknown_duplicate_and_short_growth_rows() {
        let base_path = temp_path();
        let expected = persisted_growth_journal();
        {
            let mut store = FileMemoryStore::new(&base_path).unwrap();
            store.replace_runtime_growth_registry(&expected).unwrap();
        }
        let raw = std::fs::read_to_string(&base_path).unwrap();

        let unknown_path = temp_path();
        let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();
        for line in &mut lines {
            if line.starts_with("R,") {
                let mut fields: Vec<&str> = line.split(',').collect();
                fields[2] = "99";
                *line = fields.join(",");
            }
        }
        std::fs::write(&unknown_path, lines.join("\n") + "\n").unwrap();
        assert_eq!(
            FileMemoryStore::new(&unknown_path).err(),
            Some(PortError::Corrupted)
        );

        let duplicate_path = temp_path();
        let duplicate_r = raw
            .lines()
            .find(|line| line.starts_with("R,"))
            .expect("registration line");
        std::fs::write(&duplicate_path, format!("{raw}{duplicate_r}\n")).unwrap();
        assert_eq!(
            FileMemoryStore::new(&duplicate_path).err(),
            Some(PortError::Corrupted)
        );

        let short_path = temp_path();
        std::fs::write(&short_path, format!("{raw}R,1,99\n")).unwrap();
        assert_eq!(
            FileMemoryStore::new(&short_path).err(),
            Some(PortError::Corrupted)
        );

        for path in [base_path, unknown_path, duplicate_path, short_path] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn file_store_rejects_corrupt_growth_codes_sequence_and_registration_mismatch() {
        let base_path = temp_path();
        let expected = persisted_growth_journal();
        {
            let mut store = FileMemoryStore::new(&base_path).unwrap();
            store.replace_runtime_growth_registry(&expected).unwrap();
        }
        let raw = std::fs::read_to_string(&base_path).unwrap();

        let mutate_line = |prefix: &str, index: usize, value: &str| {
            let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();
            let line = lines
                .iter_mut()
                .find(|line| line.starts_with(prefix))
                .expect("growth line");
            let mut fields: Vec<&str> = line.split(',').collect();
            fields[index] = value;
            *line = fields.join(",");
            lines.join("\n") + "\n"
        };

        let cases = [
            (temp_path(), mutate_line("G,", 8, "99")),
            (temp_path(), mutate_line("S,", 22, "99")),
            (temp_path(), mutate_line("R,", 3, "999")),
            (temp_path(), mutate_line("S,", 1, "4")),
        ];

        for (path, contents) in &cases {
            std::fs::write(path, contents).unwrap();
            assert_eq!(FileMemoryStore::new(path).err(), Some(PortError::Corrupted));
        }

        let _ = std::fs::remove_file(base_path);
        for (path, _) in cases {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn file_store_truncates_torn_growth_tail_and_replays_complete_journal() {
        let path = temp_path();
        let expected = persisted_growth_journal();
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store.replace_runtime_growth_registry(&expected).unwrap();
        }
        let mut bytes = std::fs::read(&path).unwrap();
        while bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
        bytes.extend_from_slice(b"\nR,1,99");
        std::fs::write(&path, &bytes).unwrap();

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(*reopened.runtime_growth_registry(), expected);
        let repaired = std::fs::read_to_string(&path).unwrap();
        assert!(!repaired.contains("R,1,99"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn growth_atomic_and_faulting_replace_failures_keep_store_projection_empty() {
        let path = temp_path();
        let mut file_store = FileMemoryStore::new(&path).unwrap();
        file_store.fail_atomic_replace = true;
        assert_eq!(
            file_store
                .replace_runtime_growth_registry(&persisted_growth_journal())
                .err(),
            Some(PortError::Io)
        );
        assert!(file_store.runtime_growth_registry().is_empty());
        drop(file_store);

        for mode in [
            FaultMode::Unavailable,
            FaultMode::Corrupted,
            FaultMode::Timeout,
            FaultMode::PartialWrite,
        ] {
            let mut faulting = FaultingStore::new(mode);
            assert!(faulting
                .replace_runtime_growth_registry(&persisted_growth_journal())
                .is_err());
            assert!(faulting.runtime_growth_registry().is_empty());
        }
        let _ = std::fs::remove_file(&path);
    }

    fn identity_versions(model_version: u64) -> IdentityVersionBundle {
        IdentityVersionBundle {
            schema_version: IDENTITY_LEDGER_SCHEMA_VERSION,
            protocol_version: 1,
            prompt_version: 1,
            model_version,
            eval_set_version: 1,
            snapshot_fingerprint: 9_000,
        }
    }

    fn identity_receipt() -> IdentityUnderstandingReceipt {
        IdentityUnderstandingReceipt {
            language_request_id: 1,
            text_byte_length: 32,
            text_fingerprint: 7_777,
            input_snapshot_fingerprint: 8_888,
            reason_code: 1,
            alternative_code: 2,
        }
    }

    fn identity_registration(token: u32, created_at_ns: u64) -> IdentityValueRegistrationRequest {
        IdentityValueRegistrationRequest {
            value_token: token,
            content_token: 100 + u64::from(token),
            content_fingerprint: 1_000 + u64::from(token),
            kind: IdentityValueKind::EvidenceIntegrity,
            initial_status: IdentityValueStatus::ExternalExpectation,
            source: StableProvenanceSource::LanguageOtherMessage,
            source_ref: 200,
            scope: IdentityScopeCode::SocialContext,
            scope_ref: 300,
            evidence_refs: vec![400, 401],
            understanding: None,
            parent_event_id: 500,
            confidence_bp: 3_000,
            versions: identity_versions(7),
            created_at_ns,
            expires_at_ns: 0,
        }
    }

    fn identity_transition(
        token: u32,
        event_type: IdentityEventType,
        to_status: IdentityValueStatus,
        parent_event_seq: u64,
        at_ns: u64,
        review_due_at_ns: u64,
    ) -> IdentityTransitionRequest {
        IdentityTransitionRequest {
            value_token: token,
            event_type,
            to_status,
            reason: IdentityReviewReason::NewEvidence,
            support_refs: vec![901, 902],
            counter_refs: vec![903],
            alternative_code: 5,
            review_due_at_ns,
            confidence_bp: 6_000,
            parent_event_seq,
            rollback_to_seq: 0,
            scope: IdentityScopeCode::SocialContext,
            understanding: Some(identity_receipt()),
            versions: identity_versions(7),
            at_ns,
        }
    }

    fn identity_claim_to_stable(
        registry: &mut IdentityOwnershipRegistry,
        token: u32,
        created_at_ns: u64,
    ) -> u64 {
        registry
            .register_value(identity_registration(token, created_at_ns))
            .expect("value registered");
        let mut head = 0;
        for (event_type, to_status, offset, due_offset) in [
            (
                IdentityEventType::InterpretationUpdated,
                IdentityValueStatus::CandidateValue,
                100,
                0,
            ),
            (
                IdentityEventType::TentativelyAccepted,
                IdentityValueStatus::TentativelyAccepted,
                200,
                50_000,
            ),
            (
                IdentityEventType::StablyClaimed,
                IdentityValueStatus::StablyClaimed,
                300,
                60_000,
            ),
        ] {
            let due = if due_offset == 0 {
                0
            } else {
                created_at_ns + due_offset
            };
            let event = registry
                .apply_transition(identity_transition(
                    token,
                    event_type,
                    to_status,
                    head,
                    created_at_ns + offset,
                    due,
                ))
                .expect("transition applied");
            head = event.seq;
        }
        head
    }

    /// One value claimed to stable, one accepted narrative version anchored to
    /// that claim, one opened and disposed conflict, and — when `open_review`
    /// is set — one open migration review that forced the claim into recheck.
    fn identity_projection(
        open_review: bool,
    ) -> (
        IdentityOwnershipRegistry,
        IdentityNarrativeChain,
        IdentityMigrationLedger,
    ) {
        let mut registry = IdentityOwnershipRegistry::new();
        let head = identity_claim_to_stable(&mut registry, 10, 1_000);

        let mut narratives = IdentityNarrativeChain::new();
        narratives
            .append(
                &registry,
                IdentityNarrativeRequest {
                    parent_seq: 0,
                    status: IdentityNarrativeStatus::Accepted,
                    reason: IdentityReviewReason::NewEvidence,
                    content_token: 700,
                    content_fingerprint: 7_000,
                    value_refs: vec![IdentityNarrativeValueRef {
                        value_token: 10,
                        claim_event_seq: head,
                    }],
                    fact_refs: vec![800, 801],
                    rollback_to_seq: 0,
                    versions: identity_versions(7),
                    at_ns: 1_400,
                },
            )
            .expect("narrative appended");

        registry
            .open_conflict(IdentityConflictOpenRequest {
                value_token: 10,
                kind: IdentityConflictKind::AlternativeInterpretation,
                reason: IdentityReviewReason::NewEvidence,
                support_refs: vec![911],
                counter_refs: vec![912],
                versions: identity_versions(7),
                at_ns: 1_500,
            })
            .expect("conflict opened");
        registry
            .resolve_conflict(IdentityConflictResolveRequest {
                conflict_seq: 1,
                resolution: IdentityConflictResolution::LimitScope,
                reason: IdentityReviewReason::NewEvidence,
                support_refs: vec![913],
                counter_refs: vec![],
                versions: identity_versions(7),
                at_ns: 1_600,
            })
            .expect("conflict resolved");

        let mut migrations = IdentityMigrationLedger::new();
        if open_review {
            migrations
                .open_review(
                    &mut registry,
                    &narratives,
                    ModelMigrationReviewRequest {
                        from_versions: identity_versions(7),
                        to_versions: identity_versions(8),
                        input_snapshot_fingerprint: 4_242,
                        affected_value_tokens: vec![10],
                        evidence_refs: vec![921],
                        reason: IdentityReviewReason::ModelMigration,
                        rollback_narrative_seq: 0,
                        at_ns: 1_700,
                    },
                )
                .expect("review opened");
        }

        (registry, narratives, migrations)
    }

    fn identity_file_with_projection() -> (PathBuf, String) {
        let path = temp_path();
        let _ = std::fs::remove_file(&path);
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            let (registry, narratives, migrations) = identity_projection(true);
            store
                .replace_runtime_identity_projection(&registry, &narratives, &migrations)
                .expect("projection persisted");
        }
        let raw = std::fs::read_to_string(&path).unwrap();
        (path, raw)
    }

    fn rewritten_identity_file(raw: &str, mutate: impl Fn(&str) -> String) -> PathBuf {
        let path = temp_path();
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, mutate(raw)).unwrap();
        path
    }

    fn first_line_with_prefix<'a>(raw: &'a str, prefix: &str) -> &'a str {
        raw.lines()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing {prefix} row"))
    }

    fn replace_line_with_prefix(raw: &str, prefix: &str, replacement: &str) -> String {
        raw.lines()
            .map(|line| {
                if line.starts_with(prefix) {
                    replacement.to_string()
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }

    #[test]
    fn identity_iv_ie_ic_in_it_journal_round_trips_through_the_file_store() {
        let path = temp_path();
        let _ = std::fs::remove_file(&path);
        let expected = identity_projection(true);
        {
            let mut store = FileMemoryStore::new(&path).unwrap();
            store
                .replace_runtime_identity_projection(&expected.0, &expected.1, &expected.2)
                .expect("projection persisted");
        }

        let raw = std::fs::read_to_string(&path).unwrap();
        for prefix in ["IV,", "IE,", "IC,", "IN,", "IT,"] {
            assert!(
                raw.lines().any(|line| line.starts_with(prefix)),
                "missing {prefix} row"
            );
        }

        let reopened = FileMemoryStore::new(&path).unwrap();
        assert_eq!(*reopened.runtime_identity_registry(), expected.0);
        assert_eq!(*reopened.runtime_identity_narratives(), expected.1);
        assert_eq!(*reopened.runtime_identity_migrations(), expected.2);

        let second = FileMemoryStore::new(&path).unwrap();
        assert_eq!(
            second.runtime_identity_registry(),
            reopened.runtime_identity_registry()
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn identity_rows_fail_closed_on_unknown_prefix_unknown_enum_short_row_and_bad_evidence() {
        let (_base, raw) = identity_file_with_projection();

        let unknown_prefix = rewritten_identity_file(&raw, |raw| {
            replace_line_with_prefix(raw, "IN,", "IX,1,0,1,1,700,7000,1,10,3,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,7,1,9000,1400")
        });
        assert_eq!(
            FileMemoryStore::new(&unknown_prefix).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&unknown_prefix);

        let unknown_enum = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IV,");
            let mut fields: Vec<String> = row.split(',').map(str::to_string).collect();
            fields[5] = "99".to_string();
            replace_line_with_prefix(raw, "IV,", &fields.join(","))
        });
        assert_eq!(
            FileMemoryStore::new(&unknown_enum).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&unknown_enum);

        let short_row = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IE,");
            let fields: Vec<&str> = row.split(',').collect();
            replace_line_with_prefix(raw, "IE,", &fields[..fields.len() - 1].join(","))
        });
        assert_eq!(
            FileMemoryStore::new(&short_row).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&short_row);

        let bad_evidence = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IV,");
            let mut fields: Vec<String> = row.split(',').map(str::to_string).collect();
            fields[12] = "0".to_string();
            replace_line_with_prefix(raw, "IV,", &fields.join(","))
        });
        assert_eq!(
            FileMemoryStore::new(&bad_evidence).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&bad_evidence);

        let padded_slot = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IV,");
            let mut fields: Vec<String> = row.split(',').map(str::to_string).collect();
            fields[14] = "777".to_string();
            replace_line_with_prefix(raw, "IV,", &fields.join(","))
        });
        assert_eq!(
            FileMemoryStore::new(&padded_slot).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&padded_slot);
    }

    #[test]
    fn identity_rows_fail_closed_on_duplicate_and_out_of_order_sequences() {
        let (_base, raw) = identity_file_with_projection();

        let duplicated = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IE,").to_string();
            format!("{raw}{row}\n")
        });
        assert_eq!(
            FileMemoryStore::new(&duplicated).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&duplicated);

        let out_of_order = rewritten_identity_file(&raw, |raw| {
            let rows: Vec<String> = raw.lines().map(str::to_string).collect();
            let first = rows
                .iter()
                .position(|line| line.starts_with("IE,"))
                .expect("first IE row");
            let second = rows
                .iter()
                .position(|line| line.starts_with("IE,") && line != &rows[first])
                .expect("second IE row");
            let mut reordered = rows.clone();
            reordered.swap(first, second);
            reordered.join("\n") + "\n"
        });
        assert_eq!(
            FileMemoryStore::new(&out_of_order).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&out_of_order);

        let missing_event = rewritten_identity_file(&raw, |raw| {
            let rows: Vec<String> = raw
                .lines()
                .filter(|line| !line.starts_with("IE,"))
                .map(str::to_string)
                .collect();
            rows.join("\n") + "\n"
        });
        assert_eq!(
            FileMemoryStore::new(&missing_event).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&missing_event);
    }

    #[test]
    fn identity_conflict_projection_must_match_the_derived_conflicts() {
        let (_base, raw) = identity_file_with_projection();

        let drifted = rewritten_identity_file(&raw, |raw| {
            let row = first_line_with_prefix(raw, "IC,");
            let mut fields: Vec<String> = row.split(',').map(str::to_string).collect();
            fields[23] = "0".to_string();
            replace_line_with_prefix(raw, "IC,", &fields.join(","))
        });
        assert_eq!(
            FileMemoryStore::new(&drifted).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&drifted);

        let dropped = rewritten_identity_file(&raw, |raw| {
            let rows: Vec<String> = raw
                .lines()
                .filter(|line| !line.starts_with("IC,"))
                .map(str::to_string)
                .collect();
            rows.join("\n") + "\n"
        });
        assert_eq!(
            FileMemoryStore::new(&dropped).err(),
            Some(PortError::Corrupted)
        );
        let _ = std::fs::remove_file(&dropped);
    }

    #[test]
    fn identity_torn_tail_is_truncated_and_complete_rows_survive() {
        let (_base, raw) = identity_file_with_projection();
        let torn = format!("{raw}IT,9,9,1,1,1,1,7,1,9000");
        let path = rewritten_identity_file(&torn, |content| content.to_string());

        let reopened = FileMemoryStore::new(&path).expect("torn tail truncated");
        assert_eq!(reopened.runtime_identity_registry().len(), 1);
        assert_eq!(reopened.runtime_identity_migrations().row_count(), 1);

        let truncated = std::fs::read_to_string(&path).unwrap();
        assert!(!truncated.lines().any(|line| line.starts_with("IT,9,")));
        assert!(truncated.lines().any(|line| line.starts_with("IT,1,")));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn identity_projection_replace_rejects_a_projection_that_cannot_be_replayed() {
        let path = temp_path();
        let _ = std::fs::remove_file(&path);
        let mut store = FileMemoryStore::new(&path).unwrap();
        let (registry, narratives, migrations) = identity_projection(true);

        // A narrative anchored to a value the registry does not hold cannot be
        // replayed, so the whole projection is refused.
        let empty_registry = IdentityOwnershipRegistry::new();
        assert_eq!(
            store
                .replace_runtime_identity_projection(&empty_registry, &narratives, &migrations)
                .err(),
            Some(PortError::Corrupted)
        );
        assert!(store.runtime_identity_registry().is_empty());
        assert!(store.runtime_identity_narratives().is_empty());
        assert!(store.runtime_identity_migrations().is_empty());

        // A review row that points at a recheck event the registry never
        // recorded cannot be replayed either: the three projections are
        // validated together, not one by one.
        let (pre_review_registry, pre_review_narratives, _) = identity_projection(false);
        assert_eq!(
            store
                .replace_runtime_identity_projection(
                    &pre_review_registry,
                    &pre_review_narratives,
                    &migrations
                )
                .err(),
            Some(PortError::Corrupted)
        );
        assert!(store.runtime_identity_registry().is_empty());
        assert!(store.runtime_identity_migrations().is_empty());

        // The consistent projection is accepted.
        store
            .replace_runtime_identity_projection(&registry, &narratives, &migrations)
            .expect("consistent projection accepted");
        assert_eq!(*store.runtime_identity_registry(), registry);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn faulting_store_keeps_the_identity_projection_fail_closed() {
        let (registry, narratives, migrations) = identity_projection(true);
        for mode in [
            FaultMode::None,
            FaultMode::Unavailable,
            FaultMode::Corrupted,
            FaultMode::Timeout,
            FaultMode::PartialWrite,
        ] {
            let mut faulting = FaultingStore::new(mode);
            assert!(faulting
                .replace_runtime_identity_projection(&registry, &narratives, &migrations)
                .is_err());
            assert!(faulting.runtime_identity_registry().is_empty());
            assert!(faulting.runtime_identity_narratives().is_empty());
            assert!(faulting.runtime_identity_migrations().is_empty());
        }
    }

    #[test]
    fn in_memory_store_identity_projection_round_trips_and_validates() {
        let mut store = InMemoryStore::new(16);
        let (registry, narratives, migrations) = identity_projection(true);
        store
            .replace_runtime_identity_projection(&registry, &narratives, &migrations)
            .expect("projection accepted");
        assert_eq!(*store.runtime_identity_registry(), registry);
        assert_eq!(*store.runtime_identity_narratives(), narratives);
        assert_eq!(*store.runtime_identity_migrations(), migrations);

        let (other_registry, other_narratives, _) = identity_projection(false);
        assert_eq!(
            store
                .replace_runtime_identity_projection(
                    &other_registry,
                    &other_narratives,
                    &migrations
                )
                .err(),
            Some(PortError::Corrupted)
        );
        assert_eq!(*store.runtime_identity_registry(), registry);
    }
}
