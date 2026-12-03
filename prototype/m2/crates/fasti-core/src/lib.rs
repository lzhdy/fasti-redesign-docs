pub mod action;
pub mod attention;
pub mod audit;
pub mod bus;
pub mod clock;
pub mod drive;
pub mod endocrine;
pub mod event;
pub mod goal;
pub mod goal_store;
pub mod memory;
pub mod motivation;
pub mod ports;
pub mod runtime;
pub mod scheduler;
pub mod somatic;

pub use action::{ActionCandidate, ActionGate};
pub use attention::{
    Appraisal, AttentionCandidate, AttentionConfig, AttentionDecision, AttentionDecisionKind,
    AttentionDisposition, AttentionManager, AttentionReason, AttentionSource, AttentionStats,
    ProgressWitness, DEFAULT_FOCUS_CAPACITY, DEFAULT_QUEUE_CAPACITY,
};
pub use audit::AuditRing;
pub use bus::{bounded_channel, PublishError, Publisher, Subscriber};
pub use clock::LogicalClock;
pub use drive::{DriveError, DriveKind, DriveState};
pub use endocrine::{EndocrineChannel, EndocrineSnapshot, EndocrineState};
pub use event::{
    Event, Payload, KIND_ACTION_AUTHORIZATION, KIND_ATTENTION_DECISION, KIND_ATTENTION_SLEEP,
    KIND_AUDIT_FAULT, KIND_DRIVE_CHANGED, KIND_ENDOCRINE_TRIGGERED, KIND_GOAL_PROPOSED,
    KIND_GOAL_RESTORED, KIND_GOAL_TRANSITION, KIND_MEMORY_CONSOLIDATED, KIND_MEMORY_RECALLED,
    KIND_MEMORY_REPLAYED, KIND_MEMORY_RESTORED, KIND_MEMORY_WRITTEN, KIND_MOTIVATION_INTERRUPT,
    KIND_PROGRESS_WITNESS, KIND_SOMATIC_CHANGED, KIND_WORLD_ACTION, KIND_WORLD_EVENT,
    MODULE_ACTION, MODULE_ATTENTION, MODULE_AUDIT, MODULE_BRAIN, MODULE_ENDOCRINE, MODULE_GOAL,
    MODULE_MEMORY, MODULE_MOTIVATION, MODULE_NEURAL, MODULE_SOMATIC, MODULE_WORLD,
};
pub use goal::{
    Goal, GoalDraft, GoalError, GoalKind, GoalLedger, GoalLedgerSnapshot, GoalOrigin, GoalStatus,
    GoalTransition, GoalTransitionKind,
};
pub use goal_store::{FileGoalStore, GoalStorePort, InMemoryGoalStore};
pub use memory::{MemoryHistory, MemoryRecord, MemoryRestoreError};
pub use motivation::MotivationState;
pub use ports::{
    FaultMode, FaultingStore, FileMemoryStore, InMemoryStore, MaintenanceOutcome,
    MaintenanceResumeOutcome, MemoryStorePort, PortError,
};
pub use runtime::{
    Runtime, RuntimeGoalError, RuntimeSnapshot, RuntimeStats, TickReport, DEFAULT_GOAL_CAPACITY,
    DEFAULT_GOAL_HISTORY_CAPACITY, DEFAULT_PUMP_BATCH, OVERLOAD_HIGH_WATERMARK_PERCENT,
};
pub use scheduler::{LaneId, MultiRateScheduler};
pub use somatic::{SomaticField, SomaticSnapshot, SomaticState};
