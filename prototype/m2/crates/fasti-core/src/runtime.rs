use std::collections::VecDeque;

use crate::action::{ActionCandidate, ActionGate};
use crate::attention::{
    Appraisal, AttentionCandidate, AttentionConfig, AttentionDecision, AttentionDecisionKind,
    AttentionDisposition, AttentionManager, AttentionSource, ProgressWitness,
};
use crate::audit::AuditRing;
use crate::bus::{bounded_channel, PublishError, Publisher, Subscriber};
use crate::clock::LogicalClock;
use crate::drive::{DriveError, DriveKind, DriveState};
use crate::endocrine::{EndocrineChannel, EndocrineState};
use crate::event::{
    Event, Payload, KIND_ACTION_AUTHORIZATION, KIND_ATTENTION_DECISION, KIND_ATTENTION_SLEEP,
    KIND_AUDIT_FAULT, KIND_DRIVE_CHANGED, KIND_ENDOCRINE_TRIGGERED, KIND_GOAL_PROPOSED,
    KIND_GOAL_RESTORED, KIND_GOAL_TRANSITION, KIND_MEMORY_CONSOLIDATED, KIND_MEMORY_RECALLED,
    KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN, KIND_MOTIVATION_INTERRUPT,
    KIND_PROGRESS_WITNESS, KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_ACTION, MODULE_ATTENTION,
    MODULE_AUDIT, MODULE_BRAIN, MODULE_ENDOCRINE, MODULE_GOAL, MODULE_MEMORY, MODULE_MOTIVATION,
    MODULE_NEURAL, MODULE_SOMATIC, MODULE_WORLD,
};
use crate::goal::{
    GoalDraft, GoalError, GoalLedger, GoalLedgerSnapshot, GoalTransition, GoalTransitionKind,
};
use crate::goal_store::{GoalStorePort, InMemoryGoalStore};
use crate::memory::{MemoryHistory, MemoryRecord};
use crate::motivation::MotivationState;
use crate::ports::{
    InMemoryStore, MaintenanceOutcome, MaintenanceResumeOutcome, MemoryStorePort, PortError,
};
use crate::scheduler::{LaneId, MultiRateScheduler};
use crate::somatic::{SomaticField, SomaticSnapshot, SomaticState};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeSnapshot {
    pub time_ns: u64,
    pub somatic: SomaticSnapshot,
    pub hpa: f64,
    pub motivation_pressure: f32,
    pub memory_len: usize,
    pub output_len: usize,
    pub audit_len: usize,
    pub goal_len: usize,
    pub active_goal_len: usize,
    pub goal_transition_len: usize,
    pub drive_total_pressure: u32,
    pub attention_focus_len: usize,
    pub attention_queue_len: usize,
    pub attention_no_progress_cycles: u32,
}

pub const DEFAULT_PUMP_BATCH: usize = 1_024;
pub const OVERLOAD_HIGH_WATERMARK_PERCENT: usize = 75;
pub const DEFAULT_GOAL_CAPACITY: usize = 64;
pub const DEFAULT_GOAL_HISTORY_CAPACITY: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickReport {
    pub due_lanes: [Option<LaneId>; 7],
    pub lane: Option<LaneId>,
    pub budget: usize,
    pub handled: usize,
    pub queue_len_before: usize,
    pub queue_len_after: usize,
    pub degraded: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeStats {
    pub world_events_injected: u64,
    pub world_events_enqueued: u64,
    pub world_events_dropped: u64,
    pub events_handled: u64,
    pub actions_enqueued: u64,
    pub actions_dropped: u64,
    pub outputs_dropped: u64,
    pub scheduler_ticks: u64,
    pub overload_ticks: u64,
    pub memory_writes: u64,
    pub memory_write_failures: u64,
    pub memory_recalls: u64,
    pub memory_replays: u64,
    pub memory_replay_failures: u64,
    pub memory_restores: u64,
    pub memory_restore_failures: u64,
    pub memory_consolidations: u64,
    pub memory_consolidation_failures: u64,
    pub memory_consolidation_duplicates: u64,
    pub memory_consolidation_batches: u64,
    pub memory_consolidation_batch_failures: u64,
    pub memory_maintenance_journal_failures: u64,
    pub drive_updates: u64,
    pub drive_update_failures: u64,
    pub goal_proposals: u64,
    pub goal_transitions: u64,
    pub goal_restores: u64,
    pub goal_restore_failures: u64,
    pub goal_store_failures: u64,
    pub attention_submitted: u64,
    pub attention_admitted: u64,
    pub attention_preempted: u64,
    pub attention_queued: u64,
    pub attention_degraded: u64,
    pub attention_dropped: u64,
    pub attention_expired: u64,
    pub attention_starvation_promotions: u64,
    pub attention_sleeps: u64,
    pub attention_shelved: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeGoalError {
    Drive(DriveError),
    Goal(GoalError),
    Store(PortError),
}

impl From<DriveError> for RuntimeGoalError {
    fn from(error: DriveError) -> Self {
        Self::Drive(error)
    }
}

impl From<GoalError> for RuntimeGoalError {
    fn from(error: GoalError) -> Self {
        Self::Goal(error)
    }
}

impl From<PortError> for RuntimeGoalError {
    fn from(error: PortError) -> Self {
        Self::Store(error)
    }
}

#[derive(Debug)]
pub struct Runtime<S: MemoryStorePort = InMemoryStore, G: GoalStorePort = InMemoryGoalStore> {
    clock: LogicalClock,
    publisher: Publisher,
    subscriber: Subscriber,
    somatic: SomaticState,
    endocrine: EndocrineState,
    motivation: MotivationState,
    memory: MemoryHistory,
    memory_store: S,
    goals: GoalLedger,
    goal_store: G,
    attention: AttentionManager,
    audit: AuditRing,
    action_gate: ActionGate,
    outputs: VecDeque<Event>,
    output_capacity: usize,
    progress_witness_generation: u64,
    stats: RuntimeStats,
    next_action_id: u32,
    scheduler: MultiRateScheduler,
}

impl Runtime {
    pub fn new(bus_capacity: usize, audit_capacity: usize, memory_capacity: usize) -> Self {
        Runtime::<InMemoryStore, InMemoryGoalStore>::with_stores(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            InMemoryStore::new(memory_capacity),
            InMemoryGoalStore::new(DEFAULT_GOAL_HISTORY_CAPACITY),
        )
    }
}

impl<S: MemoryStorePort> Runtime<S, InMemoryGoalStore> {
    pub fn with_store(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
    ) -> Self {
        Self::with_stores(
            bus_capacity,
            audit_capacity,
            memory_capacity,
            memory_store,
            InMemoryGoalStore::new(DEFAULT_GOAL_HISTORY_CAPACITY),
        )
    }
}

impl<S: MemoryStorePort, G: GoalStorePort> Runtime<S, G> {
    pub fn with_stores(
        bus_capacity: usize,
        audit_capacity: usize,
        memory_capacity: usize,
        memory_store: S,
        goal_store: G,
    ) -> Self {
        let (publisher, subscriber) = bounded_channel(bus_capacity);
        Runtime {
            clock: LogicalClock::new(),
            publisher,
            subscriber,
            somatic: SomaticState::default(),
            endocrine: EndocrineState::default(),
            motivation: MotivationState::default(),
            memory: MemoryHistory::new(memory_capacity),
            memory_store,
            goals: GoalLedger::new(DEFAULT_GOAL_CAPACITY, DEFAULT_GOAL_HISTORY_CAPACITY),
            goal_store,
            attention: AttentionManager::default(),
            audit: AuditRing::new(audit_capacity),
            action_gate: ActionGate,
            outputs: VecDeque::with_capacity(bus_capacity),
            output_capacity: bus_capacity,
            stats: RuntimeStats::default(),
            progress_witness_generation: 0,
            next_action_id: 1,
            scheduler: MultiRateScheduler::default(),
        }
    }

    pub fn with_attention_config(mut self, config: AttentionConfig) -> Self {
        self.attention = AttentionManager::new(config);
        self
    }

    pub fn publisher(&self) -> Publisher {
        self.publisher.clone()
    }

    pub fn clock(&self) -> &LogicalClock {
        &self.clock
    }

    pub fn audit(&self) -> &AuditRing {
        &self.audit
    }

    pub fn outputs(&self) -> impl Iterator<Item = &Event> {
        self.outputs.iter()
    }

    pub fn drain_outputs(&mut self) -> impl Iterator<Item = Event> + '_ {
        self.outputs.drain(..)
    }

    pub fn output_capacity(&self) -> usize {
        self.output_capacity
    }

    pub fn stats(&self) -> RuntimeStats {
        self.stats
    }

    pub fn goals(&self) -> &GoalLedger {
        &self.goals
    }

    pub fn drives(&self) -> DriveState {
        self.goals.drives()
    }

    pub fn attention(&self) -> &AttentionManager {
        &self.attention
    }

    pub fn submit_attention_candidate(
        &mut self,
        candidate: AttentionCandidate,
    ) -> AttentionDecision {
        let decision = self.attention.submit(candidate, self.clock.now_ns());
        self.stats.attention_submitted += 1;
        self.record_attention_decision(decision, 0);
        decision
    }

    pub fn maintain_attention(&mut self) -> Vec<AttentionDecision> {
        self.maintain_attention_at(self.clock.now_ns())
    }

    fn maintain_attention_at(&mut self, now_ns: u64) -> Vec<AttentionDecision> {
        let decisions = self.attention.maintain(now_ns);
        for decision in &decisions {
            self.record_attention_decision(*decision, 0);
        }
        decisions
    }

    pub fn record_progress_witness(&mut self, witness: ProgressWitness) -> AttentionDisposition {
        self.record_progress_witness_at(witness, self.clock.now_ns())
    }

    fn record_progress_witness_at(
        &mut self,
        witness: ProgressWitness,
        now_ns: u64,
    ) -> AttentionDisposition {
        if !witness.is_empty() {
            self.progress_witness_generation = self.progress_witness_generation.wrapping_add(1);
        }
        let disposition = self.attention.record_witness(witness, now_ns);
        let event = self.clock.make_event(
            MODULE_ATTENTION,
            MODULE_AUDIT,
            KIND_PROGRESS_WITNESS,
            Payload::new(
                witness.bits() as u64,
                self.attention.stats().no_progress_cycles as u64,
                disposition as u64,
                0,
            ),
        );
        self.audit.push(event);
        if disposition == AttentionDisposition::Sleep {
            self.stats.attention_sleeps += 1;
            let sleep = self.clock.make_event(
                MODULE_ATTENTION,
                MODULE_AUDIT,
                KIND_ATTENTION_SLEEP,
                Payload::new(0, 0, 0, 0),
            );
            self.audit.push(sleep);
        }
        disposition
    }

    pub fn set_drive(&mut self, kind: DriveKind, value_bp: u16) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        next.set(kind, value_bp)?;
        let delta = value_bp as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(next.get(kind))
    }

    pub fn add_drive(&mut self, kind: DriveKind, amount_bp: u16) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        let value = next.add(kind, amount_bp);
        let delta = value as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(value)
    }

    pub fn subtract_drive(
        &mut self,
        kind: DriveKind,
        amount_bp: u16,
    ) -> Result<u16, RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        let value = next.subtract(kind, amount_bp);
        let delta = value as i64 - previous.get(kind) as i64;
        self.persist_drive_state(previous, next, kind.code() as u64, delta)?;
        Ok(value)
    }

    pub fn decay_drives(&mut self, decay_bp: u16) -> Result<(), RuntimeGoalError> {
        let previous = self.goals.drives();
        let mut next = previous;
        next.decay_all(decay_bp);
        let delta = next.total_pressure() as i64 - previous.total_pressure() as i64;
        self.persist_drive_state(previous, next, DriveKind::COUNT as u64, delta)?;
        Ok(())
    }

    pub fn propose_goal(&mut self, draft: GoalDraft) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.propose(draft, time_ns))
    }

    pub fn activate_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.activate(goal_id, time_ns, reason_code, evidence))
    }

    pub fn suspend_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.suspend(goal_id, time_ns, reason_code, evidence))
    }

    pub fn resume_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.resume(goal_id, time_ns, reason_code, evidence))
    }

    pub fn record_goal_progress(
        &mut self,
        goal_id: u64,
        delta_bp: u16,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| {
            ledger.record_progress(goal_id, delta_bp, time_ns, reason_code, evidence)
        })
    }

    pub fn complete_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.complete(goal_id, time_ns, reason_code, evidence))
    }

    pub fn abandon_goal(
        &mut self,
        goal_id: u64,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| ledger.abandon(goal_id, time_ns, reason_code, evidence))
    }

    pub fn reprioritize_goal(
        &mut self,
        goal_id: u64,
        priority_bp: u16,
        reason_code: u16,
        evidence: u64,
    ) -> Result<GoalTransition, RuntimeGoalError> {
        let time_ns = self.clock.now_ns();
        self.apply_goal_mutation(|ledger| {
            ledger.reprioritize(goal_id, priority_bp, time_ns, reason_code, evidence)
        })
    }

    pub fn restore_goals(&mut self) -> Result<usize, PortError> {
        self.stats.goal_restores += 1;
        let snapshot = match self.goal_store.load_goals() {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Ok(0),
            Err(error) => {
                self.stats.goal_restore_failures += 1;
                self.stats.goal_store_failures += 1;
                self.record_goal_fault(error, 0, 0);
                return Err(error);
            }
        };
        match self.goals.restore(snapshot) {
            Ok(count) => {
                let event = self.clock.make_event(
                    MODULE_GOAL,
                    MODULE_AUDIT,
                    KIND_GOAL_RESTORED,
                    Payload::new(count as u64, 0, 0, 0),
                );
                self.audit.push(event);
                Ok(count)
            }
            Err(_) => {
                let error = PortError::Corrupted;
                self.stats.goal_restore_failures += 1;
                self.record_goal_fault(error, 0, 0);
                Err(error)
            }
        }
    }

    pub fn compact_goals(&mut self) -> Result<(), PortError> {
        let snapshot = self.goals.snapshot();
        if let Err(error) = self.goal_store.replace_goal_snapshot(&snapshot) {
            self.stats.goal_store_failures += 1;
            self.record_goal_fault(error, 0, 0);
            return Err(error);
        }
        Ok(())
    }

    pub fn goal_snapshot(&self) -> GoalLedgerSnapshot {
        self.goals.snapshot()
    }

    pub fn recall_memory(&mut self, kind: u16, since_ns: u64, limit: usize) -> Vec<MemoryRecord> {
        self.stats.memory_recalls += 1;
        let records = self.memory.recall(kind, since_ns, limit);
        let event = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_MEMORY_RECALLED,
            Payload::new(kind as u64, since_ns, limit as u64, records.len() as u64),
        );
        self.audit.push(event);
        records
    }

    pub fn replay_memory(
        &mut self,
        task_id: u64,
        since_ns: u64,
    ) -> Result<Vec<MemoryRecord>, PortError> {
        self.stats.memory_replays += 1;
        if task_id == 0 {
            self.stats.memory_replay_failures += 1;
            self.record_memory_fault(PortError::InvalidTask, 0, 0, 0);
            return Err(PortError::InvalidTask);
        }
        match self.memory_store.replay(since_ns) {
            Ok(records) => {
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_REPLAYED,
                    Payload::new(task_id, since_ns, records.len() as u64, 0),
                );
                self.audit.push(event);
                Ok(records)
            }
            Err(error) => {
                self.stats.memory_replay_failures += 1;
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    pub fn restore_memory(&mut self) -> Result<usize, PortError> {
        self.stats.memory_restores += 1;
        let records = match self.memory_store.replay(0) {
            Ok(records) => records,
            Err(error) => {
                self.stats.memory_restore_failures += 1;
                self.record_memory_fault(error, 0, 0, 0);
                return Err(error);
            }
        };
        match self.memory.restore(records) {
            Ok(count) => {
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_RESTORED,
                    Payload::new(count as u64, 0, 0, 0),
                );
                self.audit.push(event);
                Ok(count)
            }
            Err(_) => {
                let error = PortError::Corrupted;
                self.stats.memory_restore_failures += 1;
                self.record_memory_fault(error, 0, 0, 0);
                Err(error)
            }
        }
    }

    pub fn consolidate_memory(&mut self, task_id: u64) -> Result<MaintenanceOutcome, PortError> {
        self.stats.memory_consolidations += 1;
        match self.memory_store.consolidate(task_id) {
            Ok(outcome) => {
                if outcome.duplicate {
                    self.stats.memory_consolidation_duplicates += 1;
                } else {
                    self.memory.consolidate();
                }
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_CONSOLIDATED,
                    Payload::new(
                        task_id,
                        outcome.records as u64,
                        self.memory.len() as u64,
                        outcome.duplicate as u64,
                    ),
                );
                self.audit.push(event);
                Ok(outcome)
            }
            Err(error) => {
                self.stats.memory_consolidation_failures += 1;
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    pub fn consolidate_memory_batch(
        &mut self,
        task_ids: &[u64],
    ) -> Result<Vec<MaintenanceOutcome>, PortError> {
        if task_ids.is_empty() {
            return Ok(Vec::new());
        }
        self.stats.memory_consolidation_batches += 1;
        self.stats.memory_consolidations += task_ids.len() as u64;
        match self.memory_store.consolidate_batch(task_ids) {
            Ok(outcomes) => {
                let applied = outcomes.iter().filter(|outcome| !outcome.duplicate).count();
                let duplicates = outcomes.len() - applied;
                if applied > 0 {
                    self.memory.consolidate_by(applied);
                }
                self.stats.memory_consolidation_duplicates += duplicates as u64;
                for outcome in &outcomes {
                    let event = self.clock.make_event(
                        MODULE_MEMORY,
                        MODULE_AUDIT,
                        KIND_MEMORY_CONSOLIDATED,
                        Payload::new(
                            outcome.task_id,
                            outcome.records as u64,
                            self.memory.len() as u64,
                            outcome.duplicate as u64,
                        ),
                    );
                    self.audit.push(event);
                }
                Ok(outcomes)
            }
            Err(error) => {
                self.stats.memory_consolidation_batch_failures += 1;
                self.stats.memory_consolidation_failures += task_ids.len() as u64;
                let task_id = task_ids.iter().copied().max().unwrap_or(0);
                self.record_memory_fault(error, 0, task_id, 0);
                Err(error)
            }
        }
    }

    /// Accepts maintenance task IDs in the injected store's durable journal.
    pub fn accept_maintenance_batch(&mut self, task_ids: &[u64]) -> Result<(), PortError> {
        self.memory_store.accept_maintenance_batch(task_ids)
    }

    /// Returns accepted maintenance task IDs still awaiting durable completion.
    pub fn pending_maintenance_tasks(&self) -> Vec<u64> {
        self.memory_store.pending_maintenance_tasks()
    }

    /// Resumes pending maintenance and updates hot memory only for newly applied tasks.
    pub fn resume_maintenance_batch(&mut self) -> Result<MaintenanceResumeOutcome, PortError> {
        let pending = self.memory_store.pending_maintenance_tasks();
        let resumed = match self.memory_store.resume_maintenance_batch() {
            Ok(resumed) => resumed,
            Err(error) => {
                self.stats.memory_consolidation_batch_failures += 1;
                self.stats.memory_consolidation_failures += pending.len() as u64;
                let task_id = pending.iter().copied().max().unwrap_or(0);
                self.record_memory_fault(error, 0, task_id, 0);
                return Err(error);
            }
        };
        if !resumed.outcomes.is_empty() {
            self.stats.memory_consolidation_batches += 1;
            self.stats.memory_consolidations += resumed.outcomes.len() as u64;
            let applied = resumed
                .outcomes
                .iter()
                .filter(|outcome| !outcome.duplicate)
                .count();
            let duplicates = resumed.outcomes.len() - applied;
            if applied > 0 {
                self.memory.consolidate_by(applied);
            }
            self.stats.memory_consolidation_duplicates += duplicates as u64;
            for outcome in &resumed.outcomes {
                let event = self.clock.make_event(
                    MODULE_MEMORY,
                    MODULE_AUDIT,
                    KIND_MEMORY_CONSOLIDATED,
                    Payload::new(
                        outcome.task_id,
                        outcome.records as u64,
                        self.memory.len() as u64,
                        outcome.duplicate as u64,
                    ),
                );
                self.audit.push(event);
            }
        }
        if let Some(error) = resumed.journal_error {
            self.stats.memory_maintenance_journal_failures += 1;
            let task_id = resumed
                .outcomes
                .iter()
                .map(|outcome| outcome.task_id)
                .max()
                .unwrap_or(0);
            self.record_memory_fault(error, 0, task_id, 0);
        }
        Ok(resumed)
    }

    pub fn queue_len(&self) -> usize {
        self.subscriber.len()
    }

    pub fn queue_capacity(&self) -> usize {
        self.publisher.capacity()
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot {
            time_ns: self.clock.now_ns(),
            somatic: self.somatic.snapshot(),
            hpa: self.endocrine.snapshot().hpa,
            motivation_pressure: self.motivation.pressure(),
            memory_len: self.memory.len(),
            output_len: self.outputs.len(),
            audit_len: self.audit.len(),
            goal_len: self.goals.len(),
            active_goal_len: self.goals.active_len(),
            goal_transition_len: self.goals.transitions().count(),
            drive_total_pressure: self.goals.drives().total_pressure(),
            attention_focus_len: self.attention.focus_len(),
            attention_queue_len: self.attention.queue_len(),
            attention_no_progress_cycles: self.attention.stats().no_progress_cycles,
        }
    }

    pub fn inject_world_event(&mut self, threat: f64, content: u64) -> Event {
        match self.try_inject_world_event(threat, content) {
            Ok(event) => event,
            Err(PublishError::Full(event) | PublishError::Disconnected(event)) => event,
        }
    }

    pub fn try_inject_world_event(
        &mut self,
        threat: f64,
        content: u64,
    ) -> Result<Event, PublishError> {
        let event = self.clock.make_event(
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            Payload::new(threat.to_bits(), content, 0, 0),
        );
        self.stats.world_events_injected += 1;
        let result = self.publisher.publish(event);
        match &result {
            Ok(_) => self.stats.world_events_enqueued += 1,
            Err(_) => self.stats.world_events_dropped += 1,
        }
        self.audit.push(event);
        result.map(|_| event)
    }

    pub fn advance_ns(&mut self, delta_ns: u64) {
        self.clock.advance_ns(delta_ns);
        self.endocrine
            .advance_ticks((delta_ns / 100_000_000).max(1));
    }

    pub fn consume_energy(&mut self, amount: f32) {
        if self.somatic.consume_energy(amount).is_ok() {
            let event = self.clock.make_event(
                MODULE_SOMATIC,
                MODULE_BRAIN,
                crate::event::KIND_SOMATIC_CHANGED,
                Payload::new(
                    (SomaticField::Energy as u64) << 32 | amount.to_bits() as u64,
                    0,
                    0,
                    0,
                ),
            );
            self.audit.push(event);
        }
    }

    pub fn tick(&mut self, now_ns: u64) -> TickReport {
        let due_lanes = self.scheduler.poll(now_ns);
        let lane = due_lanes.iter().flatten().next().copied();
        let queue_len_before = self.queue_len();
        let mut budget = match lane {
            Some(LaneId::L0Reflex) => 256,
            Some(LaneId::L1Neural) => 128,
            Some(LaneId::L2Cognitive) => 64,
            Some(_) => 16,
            None => 0,
        };
        let degraded = budget > 0
            && queue_len_before.saturating_mul(100)
                >= self
                    .queue_capacity()
                    .saturating_mul(OVERLOAD_HIGH_WATERMARK_PERCENT);
        if degraded {
            budget = (budget / 4).max(1);
            self.stats.overload_ticks += 1;
        }
        let witness_generation_before = self.progress_witness_generation;
        let handled = if budget == 0 {
            0
        } else {
            self.pump_batch(budget)
        };
        self.stats.scheduler_ticks += 1;
        let attention_now = now_ns.max(self.clock.now_ns());
        let attention_decisions = self.maintain_attention_at(attention_now);
        if self.progress_witness_generation == witness_generation_before {
            let witness = if attention_decisions.iter().any(|decision| {
                matches!(
                    decision.kind,
                    AttentionDecisionKind::Admit | AttentionDecisionKind::Preempt
                )
            }) {
                ProgressWitness::EFFECTIVE_DECISION
            } else {
                ProgressWitness::empty()
            };
            self.record_progress_witness_at(witness, attention_now);
        }
        TickReport {
            due_lanes,
            lane,
            budget,
            handled,
            queue_len_before,
            queue_len_after: self.queue_len(),
            degraded,
        }
    }

    pub fn pump(&mut self) -> usize {
        self.pump_batch(DEFAULT_PUMP_BATCH)
    }

    pub fn pump_batch(&mut self, max_events: usize) -> usize {
        let mut handled = 0;
        while handled < max_events {
            let event = match self.subscriber.try_receive() {
                Ok(event) => event,
                Err(_) => break,
            };
            self.handle(event);
            handled += 1;
        }
        self.stats.events_handled += handled as u64;
        handled
    }

    fn handle(&mut self, event: Event) {
        match event.kind {
            KIND_WORLD_EVENT => self.handle_world_event(event),
            KIND_WORLD_ACTION => {
                if self.output_capacity == 0 {
                    self.stats.outputs_dropped += 1;
                    return;
                }
                if self.outputs.len() >= self.output_capacity {
                    self.outputs.pop_front();
                    self.stats.outputs_dropped += 1;
                }
                self.outputs.push_back(event);
            }
            _ => {}
        }
    }

    fn persist_drive_state(
        &mut self,
        previous: DriveState,
        next: DriveState,
        kind_code: u64,
        delta: i64,
    ) -> Result<(), RuntimeGoalError> {
        if let Err(error) = self.goal_store.save_drives(next) {
            *self.goals.drives_mut() = previous;
            self.stats.drive_update_failures += 1;
            self.stats.goal_store_failures += 1;
            self.record_goal_fault(error, 0, kind_code);
            return Err(RuntimeGoalError::Store(error));
        }
        *self.goals.drives_mut() = next;
        self.stats.drive_updates += 1;
        let current = DriveKind::from_code(kind_code as u16)
            .map(|kind| next.get(kind) as u64)
            .unwrap_or_else(|| next.total_pressure() as u64);
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            KIND_DRIVE_CHANGED,
            Payload::new(
                kind_code,
                delta as u64,
                current,
                previous.total_pressure() as u64,
            ),
        );
        self.audit.push(event);
        Ok(())
    }

    fn apply_goal_mutation<F>(&mut self, mutate: F) -> Result<GoalTransition, RuntimeGoalError>
    where
        F: FnOnce(&mut GoalLedger) -> Result<GoalTransition, GoalError>,
    {
        let previous = self.goals.clone();
        let transition = mutate(&mut self.goals)?;
        let goal = self
            .goals
            .goal(transition.goal_id)
            .cloned()
            .ok_or(GoalError::NotFound(transition.goal_id))?;
        let drives = self.goals.drives();
        match self
            .goal_store
            .append_goal_transition(&transition, &goal, drives)
        {
            Ok(_) => {
                if transition.kind == GoalTransitionKind::Proposed {
                    self.stats.goal_proposals += 1;
                } else {
                    self.stats.goal_transitions += 1;
                }
                self.record_goal_event(&transition);
                Ok(transition)
            }
            Err(error) => {
                self.goals = previous;
                self.stats.goal_store_failures += 1;
                self.record_goal_fault(error, transition.goal_id, transition.id);
                Err(RuntimeGoalError::Store(error))
            }
        }
    }

    fn record_attention_decision(&mut self, decision: AttentionDecision, parent_id: u32) {
        match decision.kind {
            AttentionDecisionKind::Admit => self.stats.attention_admitted += 1,
            AttentionDecisionKind::Preempt => self.stats.attention_preempted += 1,
            AttentionDecisionKind::Queue => self.stats.attention_queued += 1,
            AttentionDecisionKind::Degrade => self.stats.attention_degraded += 1,
            AttentionDecisionKind::Drop => self.stats.attention_dropped += 1,
            AttentionDecisionKind::Shelve => self.stats.attention_shelved += 1,
        }
        if decision.reason == crate::attention::AttentionReason::Starvation {
            self.stats.attention_starvation_promotions += 1;
        }
        if decision.reason == crate::attention::AttentionReason::Expired {
            self.stats.attention_expired += 1;
        }
        let mut event = self.clock.make_event(
            MODULE_ATTENTION,
            MODULE_AUDIT,
            KIND_ATTENTION_DECISION,
            Payload::new(
                decision.candidate_id,
                decision.kind.code() as u64 | ((decision.reason.code() as u64) << 16),
                decision.salience_bp as u64,
                decision.displaced_id.unwrap_or(0),
            ),
        );
        if parent_id != 0 {
            event = event.with_parent(parent_id);
        }
        self.audit.push(event);
    }

    fn record_goal_event(&mut self, transition: &GoalTransition) {
        let kind = if transition.kind == GoalTransitionKind::Proposed {
            KIND_GOAL_PROPOSED
        } else {
            KIND_GOAL_TRANSITION
        };
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            kind,
            Payload::new(
                transition.goal_id,
                transition.id,
                transition.kind.code() as u64,
                transition.reason_code as u64,
            ),
        );
        self.audit.push(event);
    }

    fn record_goal_fault(&mut self, error: PortError, goal_id: u64, content: u64) {
        let event = self.clock.make_event(
            MODULE_GOAL,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(goal_id, error.code(), content, 0),
        );
        self.audit.push(event);
    }

    fn record_port_fault(&mut self, error: PortError, parent_id: u32, record: MemoryRecord) {
        self.stats.memory_write_failures += 1;
        self.record_memory_fault(error, parent_id, record.id as u64, record.content);
    }

    fn record_memory_fault(
        &mut self,
        error: PortError,
        parent_id: u32,
        record_id: u64,
        content: u64,
    ) {
        let mut fault = self.clock.make_event(
            MODULE_MEMORY,
            MODULE_AUDIT,
            KIND_AUDIT_FAULT,
            Payload::new(record_id, error.code(), content, 0),
        );
        if parent_id != 0 {
            fault = fault.with_parent(parent_id);
        }
        self.audit.push(fault);
    }

    fn handle_world_event(&mut self, event: Event) {
        let threat = f64::from_bits(event.payload.word(0));
        let content = event.payload.word(1);
        let now_ns = self.clock.now_ns();
        let threat_bp = if threat.is_finite() {
            (threat.clamp(0.0, 1.0) * 10_000.0).round() as u16
        } else {
            0
        };
        let novelty_bp = if self.memory.contains_content(content) {
            0
        } else {
            10_000
        };
        let appraisal = Appraisal::new(threat_bp, novelty_bp, 0, 0, 10_000, 1_000);
        let candidate = AttentionCandidate {
            id: event.id as u64,
            source: AttentionSource::WorldEvent,
            goal_id: None,
            appraisal,
            created_at_ns: now_ns,
            expires_at_ns: now_ns.saturating_add(self.attention.config().ttl_ns),
            reason_code: event.kind,
            evidence: content,
        };
        self.stats.attention_submitted += 1;
        let attention_decision = self.attention.submit(candidate, now_ns);
        self.record_attention_decision(attention_decision, event.id);
        let mut witness = ProgressWitness::NEW_EVIDENCE;
        if matches!(
            attention_decision.kind,
            AttentionDecisionKind::Admit | AttentionDecisionKind::Preempt
        ) {
            witness = witness.union(ProgressWitness::EFFECTIVE_DECISION);
        }
        let memory_event = self
            .clock
            .make_event(
                MODULE_BRAIN,
                MODULE_MEMORY,
                KIND_MEMORY_WRITTEN,
                Payload::new(content, 0, 0, 0),
            )
            .with_parent(event.id);
        let record = self
            .memory
            .write(self.clock.now_ns(), memory_event.kind as u16, content);
        self.stats.memory_writes += 1;
        self.audit.push(memory_event);
        if let Err(error) = self.memory_store.write(record) {
            self.record_port_fault(error, memory_event.id, record);
        }

        if threat > 0.0 {
            witness = witness.union(ProgressWitness::STATE_CHANGE);
            let _ = self.endocrine.trigger(EndocrineChannel::Hpa, threat);
            let endocrine_event = self
                .clock
                .make_event(
                    MODULE_BRAIN,
                    MODULE_ENDOCRINE,
                    KIND_ENDOCRINE_TRIGGERED,
                    Payload::new(EndocrineChannel::Hpa as u64, threat.to_bits(), 0, 0),
                )
                .with_parent(event.id);
            self.audit.push(endocrine_event);

            let _ = self.motivation.add_pressure(threat as f32);
            if self
                .motivation
                .propose_interrupt(threat as f32)
                .unwrap_or(false)
            {
                let motivation_event = self
                    .clock
                    .make_event(
                        MODULE_MOTIVATION,
                        MODULE_BRAIN,
                        KIND_MOTIVATION_INTERRUPT,
                        Payload::new(threat.to_bits(), 0, 0, 0),
                    )
                    .with_parent(event.id);
                self.audit.push(motivation_event);
            }
        }

        let candidate = ActionCandidate::new(self.next_action_id, "observe", 0.05, true);
        self.next_action_id = self.next_action_id.wrapping_add(1);
        let authorized = self.action_gate.authorize(candidate);
        let authorization = self
            .clock
            .make_event(
                MODULE_ACTION,
                MODULE_AUDIT,
                KIND_ACTION_AUTHORIZATION,
                Payload::new(
                    candidate.id as u64,
                    candidate.risk.to_bits() as u64,
                    authorized as u64,
                    0,
                ),
            )
            .with_parent(event.id);
        self.audit.push(authorization);

        if authorized {
            let action = self
                .clock
                .make_event(
                    MODULE_ACTION,
                    MODULE_WORLD,
                    KIND_WORLD_ACTION,
                    Payload::new(candidate.id as u64, candidate.risk.to_bits() as u64, 0, 0),
                )
                .with_parent(event.id);
            match self.publisher.publish(action) {
                Ok(_) => self.stats.actions_enqueued += 1,
                Err(_) => self.stats.actions_dropped += 1,
            }
            self.audit.push(action);
        }
        self.record_progress_witness(witness);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_event_runs_minimal_closed_loop() {
        let mut runtime = Runtime::new(16, 64, 16);
        runtime.inject_world_event(0.6, 42);
        let handled = runtime.pump();
        let snapshot = runtime.snapshot();

        assert_eq!(handled, 2);
        assert_eq!(snapshot.memory_len, 1);
        assert_eq!(snapshot.output_len, 1);
        assert!(snapshot.hpa > 0.1);
        assert!(snapshot.motivation_pressure > 0.0);
    }

    #[test]
    fn same_script_is_deterministic() {
        let run = || {
            let mut runtime = Runtime::new(16, 64, 16);
            runtime.inject_world_event(0.2, 1);
            runtime.pump();
            runtime.advance_ns(1_000_000_000);
            runtime.inject_world_event(0.4, 2);
            runtime.pump();
            runtime.snapshot()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn tick_uses_l0_budget_and_reports_queue_depth() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let publisher = runtime.publisher();
        for id in 0..300 {
            publisher
                .publish(Event::new(
                    id,
                    0,
                    MODULE_WORLD,
                    MODULE_NEURAL,
                    KIND_WORLD_ACTION,
                    Payload::default(),
                ))
                .unwrap();
        }

        let report = runtime.tick(0);
        assert_eq!(report.lane, Some(LaneId::L0Reflex));
        assert_eq!(report.budget, 256);
        assert_eq!(report.handled, 256);
        assert_eq!(report.queue_len_before, 300);
        assert_eq!(report.queue_len_after, 44);
        assert!(!report.degraded);
        assert_eq!(runtime.stats().scheduler_ticks, 1);
    }

    #[test]
    fn tick_degrades_budget_above_high_watermark() {
        let mut runtime = Runtime::new(1_024, 64, 16);
        let publisher = runtime.publisher();
        for id in 0..800 {
            publisher
                .publish(Event::new(
                    id,
                    0,
                    MODULE_WORLD,
                    MODULE_NEURAL,
                    KIND_WORLD_ACTION,
                    Payload::default(),
                ))
                .unwrap();
        }

        let report = runtime.tick(0);
        assert!(report.degraded);
        assert_eq!(report.budget, 64);
        assert_eq!(report.handled, 64);
        assert_eq!(report.queue_len_before, 800);
        assert_eq!(report.queue_len_after, 736);
        assert_eq!(runtime.stats().overload_ticks, 1);
    }
}
