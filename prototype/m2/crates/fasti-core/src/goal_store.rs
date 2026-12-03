use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::drive::DriveKind;
use crate::goal::{
    Goal, GoalKind, GoalLedgerSnapshot, GoalOrigin, GoalStatus, GoalTransition, GoalTransitionKind,
};
use crate::ports::PortError;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const GOAL_HEADER: &str = "FASTI-GOALS-V1";
const DEFAULT_HISTORY_CAPACITY: usize = 256;

pub trait GoalStorePort {
    fn load_goals(&mut self) -> Result<Option<GoalLedgerSnapshot>, PortError>;
    /// Append a complete post-transition goal image. Returns `false` for an idempotent replay.
    fn append_goal_transition(
        &mut self,
        transition: &GoalTransition,
        goal: &Goal,
        drives: crate::drive::DriveState,
    ) -> Result<bool, PortError>;
    fn save_drives(&mut self, drives: crate::drive::DriveState) -> Result<(), PortError>;
    fn replace_goal_snapshot(&mut self, snapshot: &GoalLedgerSnapshot) -> Result<(), PortError>;
}

#[derive(Clone, Debug)]
pub struct InMemoryGoalStore {
    snapshot: Option<GoalLedgerSnapshot>,
    transition_ids: BTreeSet<u64>,
    history_capacity: usize,
}

impl Default for InMemoryGoalStore {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_CAPACITY)
    }
}

impl InMemoryGoalStore {
    pub fn new(history_capacity: usize) -> Self {
        Self {
            snapshot: None,
            transition_ids: BTreeSet::new(),
            history_capacity,
        }
    }

    pub fn snapshot(&self) -> Option<&GoalLedgerSnapshot> {
        self.snapshot.as_ref()
    }
}

impl GoalStorePort for InMemoryGoalStore {
    fn load_goals(&mut self) -> Result<Option<GoalLedgerSnapshot>, PortError> {
        Ok(self.snapshot.clone())
    }

    fn append_goal_transition(
        &mut self,
        transition: &GoalTransition,
        goal: &Goal,
        drives: crate::drive::DriveState,
    ) -> Result<bool, PortError> {
        let snapshot = self
            .snapshot
            .get_or_insert_with(GoalLedgerSnapshot::default);
        if apply_transition(
            snapshot,
            &mut self.transition_ids,
            self.history_capacity,
            transition,
            goal,
            drives,
        )? {
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn save_drives(&mut self, drives: crate::drive::DriveState) -> Result<(), PortError> {
        self.snapshot
            .get_or_insert_with(GoalLedgerSnapshot::default)
            .drives = drives;
        Ok(())
    }

    fn replace_goal_snapshot(&mut self, snapshot: &GoalLedgerSnapshot) -> Result<(), PortError> {
        let mut transition_ids = BTreeSet::new();
        for transition in &snapshot.transitions {
            transition_ids.insert(transition.id);
        }
        self.snapshot = Some(snapshot.clone());
        self.transition_ids = transition_ids;
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct FileGoalStore {
    path: PathBuf,
    snapshot: Option<GoalLedgerSnapshot>,
    transition_ids: BTreeSet<u64>,
    history_capacity: usize,
}

impl FileGoalStore {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, PortError> {
        Self::with_history_capacity(path, DEFAULT_HISTORY_CAPACITY)
    }

    pub fn with_history_capacity(
        path: impl AsRef<Path>,
        history_capacity: usize,
    ) -> Result<Self, PortError> {
        let path = path.as_ref().to_path_buf();
        let mut store = Self {
            path,
            snapshot: None,
            transition_ids: BTreeSet::new(),
            history_capacity,
        };
        store.snapshot = store.read_snapshot()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn snapshot(&self) -> Option<&GoalLedgerSnapshot> {
        self.snapshot.as_ref()
    }

    fn read_snapshot(&self) -> Result<Option<GoalLedgerSnapshot>, PortError> {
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
        let snapshot = parse_snapshot(text, self.history_capacity)?;
        if complete_len != bytes.len() {
            truncate_and_sync(&self.path, complete_len as u64)?;
        }
        Ok(Some(snapshot))
    }

    fn ensure_file(&self) -> Result<(), PortError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|_| PortError::Io)?;
            }
        }
        if self.path.exists() {
            return Ok(());
        }
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.path)
            .map_err(|_| PortError::Io)?;
        file.write_all(format!("{GOAL_HEADER}\n").as_bytes())
            .map_err(|_| PortError::Io)?;
        file.sync_data().map_err(|_| PortError::Io)?;
        Ok(())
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
}

impl GoalStorePort for FileGoalStore {
    fn load_goals(&mut self) -> Result<Option<GoalLedgerSnapshot>, PortError> {
        Ok(self.snapshot.clone())
    }

    fn append_goal_transition(
        &mut self,
        transition: &GoalTransition,
        goal: &Goal,
        drives: crate::drive::DriveState,
    ) -> Result<bool, PortError> {
        if self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.next_transition_id > transition.id)
            .unwrap_or(false)
            || self.transition_ids.contains(&transition.id)
        {
            return Ok(false);
        }
        let mut candidate = self.snapshot.clone().unwrap_or_default();
        let mut candidate_ids = self.transition_ids.clone();
        if !apply_transition(
            &mut candidate,
            &mut candidate_ids,
            self.history_capacity,
            transition,
            goal,
            drives,
        )? {
            return Ok(false);
        }
        let mut line = String::from("T,");
        append_transition_fields(&mut line, transition);
        line.push(',');
        append_goal_fields(&mut line, goal);
        line.push(',');
        append_drive_fields(&mut line, drives);
        line.push('\n');
        self.append_line(&line)?;
        self.snapshot = Some(candidate);
        self.transition_ids = candidate_ids;
        Ok(true)
    }

    fn save_drives(&mut self, drives: crate::drive::DriveState) -> Result<(), PortError> {
        let mut line = String::from("D,");
        append_drive_fields(&mut line, drives);
        line.push('\n');
        self.append_line(&line)?;
        self.snapshot
            .get_or_insert_with(GoalLedgerSnapshot::default)
            .drives = drives;
        Ok(())
    }

    fn replace_goal_snapshot(&mut self, snapshot: &GoalLedgerSnapshot) -> Result<(), PortError> {
        let mut text = String::new();
        text.push_str(GOAL_HEADER);
        text.push(',');
        text.push_str(&snapshot.next_goal_id.to_string());
        text.push(',');
        text.push_str(&snapshot.next_transition_id.to_string());
        text.push(',');
        append_drive_fields(&mut text, snapshot.drives);
        text.push('\n');
        for goal in &snapshot.goals {
            text.push_str("G,");
            append_goal_fields(&mut text, goal);
            text.push('\n');
        }
        for transition in &snapshot.transitions {
            text.push_str("H,");
            append_transition_fields(&mut text, transition);
            text.push('\n');
        }
        write_atomic(&self.path, text.as_bytes())?;
        let mut transition_ids = BTreeSet::new();
        for transition in &snapshot.transitions {
            transition_ids.insert(transition.id);
        }
        self.snapshot = Some(snapshot.clone());
        self.transition_ids = transition_ids;
        Ok(())
    }
}

fn apply_transition(
    snapshot: &mut GoalLedgerSnapshot,
    transition_ids: &mut BTreeSet<u64>,
    history_capacity: usize,
    transition: &GoalTransition,
    goal: &Goal,
    drives: crate::drive::DriveState,
) -> Result<bool, PortError> {
    if transition.id < snapshot.next_transition_id || transition_ids.contains(&transition.id) {
        return Ok(false);
    }
    if transition.id != snapshot.next_transition_id
        || transition.goal_id != goal.id
        || transition.goal_version != goal.version
    {
        return Err(PortError::Corrupted);
    }
    match transition.kind {
        GoalTransitionKind::Proposed => {
            if snapshot.goals.iter().any(|existing| existing.id == goal.id) {
                return Err(PortError::Corrupted);
            }
            snapshot.goals.push(goal.clone());
        }
        _ => {
            let position = snapshot
                .goals
                .iter()
                .position(|existing| existing.id == goal.id)
                .ok_or(PortError::Corrupted)?;
            snapshot.goals[position] = goal.clone();
        }
    }
    snapshot.next_goal_id = snapshot.next_goal_id.max(goal.id.saturating_add(1));
    snapshot.next_transition_id = transition.id.saturating_add(1);
    snapshot.drives = drives;
    snapshot.transitions.push(transition.clone());
    if snapshot.transitions.len() > history_capacity {
        let overflow = snapshot.transitions.len() - history_capacity;
        snapshot.transitions.drain(..overflow);
    }
    transition_ids.retain(|id| {
        *id >= snapshot
            .next_transition_id
            .saturating_sub(history_capacity as u64)
    });
    transition_ids.insert(transition.id);
    Ok(true)
}

fn parse_snapshot(text: &str, history_capacity: usize) -> Result<GoalLedgerSnapshot, PortError> {
    let mut lines = text.lines();
    let header = lines.next().ok_or(PortError::Corrupted)?;
    let mut snapshot = GoalLedgerSnapshot::default();
    let mut transition_ids = BTreeSet::new();
    let compact = header != GOAL_HEADER;
    if compact {
        let fields = parse_fields(header)?;
        if fields.len() != 8 || fields[0] != GOAL_HEADER {
            return Err(PortError::Corrupted);
        }
        snapshot.next_goal_id = parse_u64(fields[1])?;
        snapshot.next_transition_id = parse_u64(fields[2])?;
        snapshot.drives = parse_drives(&fields[3..])?;
    }

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let fields = parse_fields(line)?;
        match fields[0] {
            "D" if fields.len() == 6 => {
                snapshot.drives = parse_drives(&fields[1..])?;
            }
            "G" if compact && fields.len() == 16 => {
                snapshot.goals.push(parse_goal(&fields[1..])?);
            }
            "H" if compact && fields.len() == 10 => {
                let transition = parse_transition(&fields[1..])?;
                if !transition_ids.insert(transition.id) {
                    return Err(PortError::Corrupted);
                }
                snapshot.transitions.push(transition);
            }
            "T" if fields.len() == 30 => {
                let transition = parse_transition(&fields[1..10])?;
                let goal = parse_goal(&fields[10..25])?;
                let drives = parse_drives(&fields[25..30])?;
                if !apply_transition(
                    &mut snapshot,
                    &mut transition_ids,
                    history_capacity,
                    &transition,
                    &goal,
                    drives,
                )? {
                    return Err(PortError::Corrupted);
                }
            }
            _ => return Err(PortError::Corrupted),
        }
    }

    if snapshot.next_goal_id == 0 || snapshot.next_transition_id == 0 {
        return Err(PortError::Corrupted);
    }
    if snapshot
        .goals
        .iter()
        .any(|goal| goal.id >= snapshot.next_goal_id)
        || snapshot
            .transitions
            .iter()
            .any(|transition| transition.id >= snapshot.next_transition_id)
    {
        return Err(PortError::Corrupted);
    }
    Ok(snapshot)
}

fn parse_fields(line: &str) -> Result<Vec<&str>, PortError> {
    Ok(line.split(',').collect())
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

fn parse_goal(fields: &[&str]) -> Result<Goal, PortError> {
    if fields.len() != 15 {
        return Err(PortError::Corrupted);
    }
    let parent_goal_id = parse_u64(fields[11])?;
    Ok(Goal {
        id: parse_u64(fields[0])?,
        kind: GoalKind::from_code(parse_u16(fields[1])?).ok_or(PortError::Corrupted)?,
        origin: GoalOrigin::from_code(parse_u16(fields[2])?).ok_or(PortError::Corrupted)?,
        priority_bp: parse_u16(fields[3])?,
        target_bp: parse_u16(fields[4])?,
        progress_bp: parse_u16(fields[5])?,
        status: GoalStatus::from_code(parse_u16(fields[6])?).ok_or(PortError::Corrupted)?,
        review_at_ns: parse_u64(fields[7])?,
        abandon_after_ns: parse_u64(fields[8])?,
        cost_budget_bp: parse_u32(fields[9])?,
        cost_spent_bp: parse_u32(fields[10])?,
        parent_goal_id: (parent_goal_id != 0).then_some(parent_goal_id),
        version: parse_u32(fields[12])?,
        created_at_ns: parse_u64(fields[13])?,
        updated_at_ns: parse_u64(fields[14])?,
    })
}

fn parse_transition(fields: &[&str]) -> Result<GoalTransition, PortError> {
    if fields.len() != 9 {
        return Err(PortError::Corrupted);
    }
    Ok(GoalTransition {
        id: parse_u64(fields[0])?,
        goal_id: parse_u64(fields[1])?,
        kind: GoalTransitionKind::from_code(parse_u16(fields[2])?).ok_or(PortError::Corrupted)?,
        from_status: GoalStatus::from_code(parse_u16(fields[3])?).ok_or(PortError::Corrupted)?,
        to_status: GoalStatus::from_code(parse_u16(fields[4])?).ok_or(PortError::Corrupted)?,
        reason_code: parse_u16(fields[5])?,
        evidence: parse_u64(fields[6])?,
        time_ns: parse_u64(fields[7])?,
        goal_version: parse_u32(fields[8])?,
    })
}

fn parse_drives(fields: &[&str]) -> Result<crate::drive::DriveState, PortError> {
    if fields.len() != DriveKind::COUNT {
        return Err(PortError::Corrupted);
    }
    let mut drives = crate::drive::DriveState::new();
    for (kind, field) in DriveKind::ALL.into_iter().zip(fields) {
        let value = parse_u16(field)?;
        if value > 10_000 {
            return Err(PortError::Corrupted);
        }
        drives.set(kind, value).map_err(|_| PortError::Corrupted)?;
    }
    Ok(drives)
}

fn append_goal_fields(out: &mut String, goal: &Goal) {
    out.push_str(&goal.id.to_string());
    push_field(out, goal.kind.code());
    push_field(out, goal.origin.code());
    push_field(out, goal.priority_bp);
    push_field(out, goal.target_bp);
    push_field(out, goal.progress_bp);
    push_field(out, goal.status.code());
    push_field(out, goal.review_at_ns);
    push_field(out, goal.abandon_after_ns);
    push_field(out, goal.cost_budget_bp);
    push_field(out, goal.cost_spent_bp);
    push_field(out, goal.parent_goal_id.unwrap_or(0));
    push_field(out, goal.version);
    push_field(out, goal.created_at_ns);
    push_field(out, goal.updated_at_ns);
}

fn append_transition_fields(out: &mut String, transition: &GoalTransition) {
    out.push_str(&transition.id.to_string());
    push_field(out, transition.goal_id);
    push_field(out, transition.kind.code());
    push_field(out, transition.from_status.code());
    push_field(out, transition.to_status.code());
    push_field(out, transition.reason_code);
    push_field(out, transition.evidence);
    push_field(out, transition.time_ns);
    push_field(out, transition.goal_version);
}

fn append_drive_fields(out: &mut String, drives: crate::drive::DriveState) {
    for (index, value) in drives.values().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
}

fn push_field<T: std::fmt::Display>(out: &mut String, value: T) {
    out.push(',');
    out.push_str(&value.to_string());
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
    if path.exists() {
        #[cfg(windows)]
        std::fs::remove_file(path).map_err(|_| PortError::Io)?;
    }
    std::fs::rename(&temp_path, path).map_err(|_| PortError::Io)?;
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
    use crate::drive::DriveState;
    use crate::goal::{GoalDraft, GoalLedger};

    fn draft() -> GoalDraft {
        GoalDraft {
            kind: GoalKind::Resource,
            origin: GoalOrigin::InternalDrive,
            priority_bp: 7_000,
            target_bp: 10_000,
            review_at_ns: 100,
            abandon_after_ns: 1_000,
            cost_budget_bp: 100,
            parent_goal_id: None,
            reason_code: 1,
            evidence: 42,
        }
    }

    #[test]
    fn in_memory_store_round_trip_is_idempotent() {
        let mut ledger = GoalLedger::new(4, 16);
        let mut store = InMemoryGoalStore::new(16);
        let proposed = ledger.propose(draft(), 1).unwrap();
        let goal = ledger.goal(1).unwrap().clone();
        assert!(store
            .append_goal_transition(&proposed, &goal, ledger.drives())
            .unwrap());
        assert!(!store
            .append_goal_transition(&proposed, &goal, ledger.drives())
            .unwrap());
        let snapshot = store.load_goals().unwrap().unwrap();
        assert_eq!(snapshot.goals.len(), 1);
        assert_eq!(snapshot.next_transition_id, 2);
    }

    #[test]
    fn file_store_recovers_and_compacts() {
        let path = std::env::temp_dir().join(format!("fasti-goals-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut ledger = GoalLedger::new(4, 16);
        let mut store = FileGoalStore::new(&path).unwrap();
        let proposed = ledger.propose(draft(), 1).unwrap();
        store
            .append_goal_transition(&proposed, ledger.goal(1).unwrap(), ledger.drives())
            .unwrap();
        ledger.activate(1, 2, 2, 43).unwrap();
        let activated = ledger.transitions().last().unwrap().clone();
        store
            .append_goal_transition(&activated, ledger.goal(1).unwrap(), ledger.drives())
            .unwrap();
        drop(store);

        let mut reopened = FileGoalStore::new(&path).unwrap();
        let snapshot = reopened.load_goals().unwrap().unwrap();
        assert_eq!(snapshot.goals.len(), 1);
        assert_eq!(snapshot.goals[0].status, GoalStatus::Active);
        reopened.replace_goal_snapshot(&snapshot).unwrap();
        drop(reopened);

        let mut reopened = FileGoalStore::new(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap().goals[0].version, 2);
        ledger.record_progress(1, 100, 3, 3, 44).unwrap();
        let progressed = ledger.transitions().last().unwrap().clone();
        reopened
            .append_goal_transition(&progressed, ledger.goal(1).unwrap(), ledger.drives())
            .unwrap();
        drop(reopened);

        let reopened = FileGoalStore::new(&path).unwrap();
        let snapshot = reopened.snapshot().unwrap();
        assert_eq!(snapshot.goals[0].version, 3);
        assert_eq!(snapshot.goals[0].progress_bp, 100);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn torn_tail_is_truncated_before_replay() {
        let path =
            std::env::temp_dir().join(format!("fasti-goals-torn-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut ledger = GoalLedger::new(4, 16);
        let mut store = FileGoalStore::new(&path).unwrap();
        let proposed = ledger.propose(draft(), 1).unwrap();
        store
            .append_goal_transition(&proposed, ledger.goal(1).unwrap(), DriveState::new())
            .unwrap();
        drop(store);
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"T,999,incomplete").unwrap();
        drop(file);

        let reopened = FileGoalStore::new(&path).unwrap();
        assert_eq!(reopened.snapshot().unwrap().goals.len(), 1);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .ends_with("incomplete")
                == false
        );
        let _ = std::fs::remove_file(&path);
    }
}
