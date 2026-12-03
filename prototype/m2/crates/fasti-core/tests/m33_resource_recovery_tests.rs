//! M33 集成测试：Sleep 内部恢复、资源自持边界与故障回滚。
//!
//! 边界：Sleep 是控制动作，不产生 SandboxOutcome、不写学习样本；这里的资源和能量
//! 都是有界工程账本，不代表真实代谢、进食、电源管理或主观困倦。

use fasti_core::{
    DeterministicSandbox, DriveKind, DriveState, Goal, GoalLedgerSnapshot, GoalStorePort,
    GoalTransition, InMemoryGoalStore, InMemoryLearningStore, InMemoryStore, MemoryStorePort,
    PortError, ProgressWitness, Runtime, SandboxZoneKind, KIND_SANDBOX_EVENT, KIND_SOMATIC_CHANGED,
    KIND_WORLD_ACTION,
};

fn low_fuel_runtime() -> Runtime {
    Runtime::new(32, 512, 64).with_sandbox(DeterministicSandbox::with_levels(0, 0, 0, 0))
}

fn drain_energy_to_ten_percent<S, G, L>(runtime: &mut Runtime<S, G, L>)
where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: fasti_core::LearningStorePort,
{
    for evidence in 0..9u64 {
        runtime.inject_world_event(0.9, 600 + evidence);
        runtime.pump();
        let action = runtime
            .outputs()
            .find(|event| event.kind == KIND_WORLD_ACTION)
            .cloned()
            .expect("reflex action");
        runtime.publisher().publish(action).unwrap();
        runtime.pump();
        runtime.drain_outputs().count();
    }
    assert!((runtime.snapshot().somatic.energy - 10.0).abs() < f32::EPSILON);
}

#[test]
fn attention_sleep_recovers_energy_and_resource_without_learning_sample() {
    let mut runtime = low_fuel_runtime();
    drain_energy_to_ten_percent(&mut runtime);
    let sandbox_actions_before = runtime.stats().sandbox_actions;
    let learning_updates_before = runtime.stats().learning_updates;

    for _ in 0..2 {
        assert_eq!(
            runtime.record_progress_witness(ProgressWitness::empty()),
            fasti_core::AttentionDisposition::Continue
        );
    }
    assert_eq!(
        runtime.record_progress_witness(ProgressWitness::empty()),
        fasti_core::AttentionDisposition::Sleep
    );

    let somatic = runtime.snapshot().somatic;
    assert_eq!(somatic.energy, 35.0);
    assert_eq!(somatic.sleep_pressure, 0.0);
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Resource)
            .level_bp,
        1_500
    );
    assert_eq!(runtime.stats().sandbox_actions, sandbox_actions_before);
    assert_eq!(runtime.stats().learning_updates, learning_updates_before);
    assert!(runtime.audit().iter().any(|event| {
        event.kind == KIND_SOMATIC_CHANGED && event.payload.word(3) == 25.0f32.to_bits() as u64
    }));
    assert!(runtime.audit().iter().any(|event| {
        event.kind == KIND_SANDBOX_EVENT
            && event.payload.word(1) == 1_500
            && event.payload.word(3) == 1
    }));
}

#[test]
fn identical_m33_sleep_recovery_scripts_replay_deterministically() {
    let run = || {
        let mut runtime = low_fuel_runtime();
        drain_energy_to_ten_percent(&mut runtime);
        for _ in 0..3 {
            runtime.record_progress_witness(ProgressWitness::empty());
        }
        let snapshot = runtime.snapshot();
        let audit = runtime
            .audit()
            .iter()
            .map(|event| (event.kind, event.payload))
            .collect::<Vec<_>>();
        (snapshot, audit)
    };

    assert_eq!(run(), run());
}

#[test]
fn decision_sleep_uses_the_same_internal_recovery_path() {
    let mut runtime = low_fuel_runtime();
    drain_energy_to_ten_percent(&mut runtime);
    let sandbox_actions_before = runtime.stats().sandbox_actions;
    let learning_updates_before = runtime.stats().learning_updates;

    runtime.decide_now();
    runtime.pump();

    assert_eq!(runtime.stats().decisions_slept, 1);
    assert_eq!(runtime.snapshot().somatic.energy, 35.0);
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Resource)
            .level_bp,
        1_500
    );
    assert_eq!(runtime.stats().sandbox_actions, sandbox_actions_before);
    assert_eq!(runtime.stats().learning_updates, learning_updates_before);
    assert_eq!(runtime.drain_outputs().count(), 0);
}

#[test]
fn sleep_without_sandbox_recovers_body_but_does_not_fake_resource_event() {
    let mut runtime = Runtime::new(16, 256, 16);

    for _ in 0..3 {
        runtime.record_progress_witness(ProgressWitness::empty());
    }

    assert!(runtime.stats().attention_sleeps >= 1);
    assert!(runtime.sandbox().is_none());
    assert!(!runtime
        .audit()
        .iter()
        .any(|event| event.kind == KIND_SANDBOX_EVENT));
}

#[derive(Debug)]
struct FailOnceGoalStore {
    inner: InMemoryGoalStore,
    fail_next_resource_recovery: bool,
}

impl GoalStorePort for FailOnceGoalStore {
    fn load_goals(&mut self) -> Result<Option<GoalLedgerSnapshot>, PortError> {
        self.inner.load_goals()
    }

    fn append_goal_transition(
        &mut self,
        transition: &GoalTransition,
        goal: &Goal,
        drives: DriveState,
    ) -> Result<bool, PortError> {
        self.inner.append_goal_transition(transition, goal, drives)
    }

    fn save_drives(&mut self, drives: DriveState) -> Result<(), PortError> {
        self.inner.save_drives(drives)
    }

    fn replace_goal_snapshot(&mut self, snapshot: &GoalLedgerSnapshot) -> Result<(), PortError> {
        if self.fail_next_resource_recovery && snapshot.drives.get(DriveKind::Energy) == 8_500 {
            self.fail_next_resource_recovery = false;
            return Err(PortError::Unavailable);
        }
        self.inner.replace_goal_snapshot(snapshot)
    }
}

#[test]
fn failed_internal_resource_recovery_rolls_back_and_remains_retryable() {
    let store = FailOnceGoalStore {
        inner: InMemoryGoalStore::new(64),
        fail_next_resource_recovery: true,
    };
    let mut runtime = Runtime::with_all_stores(
        32,
        512,
        64,
        InMemoryStore::new(32),
        store,
        InMemoryLearningStore::new(),
    )
    .with_sandbox(DeterministicSandbox::with_levels(0, 0, 0, 0));
    drain_energy_to_ten_percent(&mut runtime);
    let sandbox_actions_before = runtime.stats().sandbox_actions;
    let learning_updates_before = runtime.stats().learning_updates;

    runtime.decide_now();

    assert!(runtime.stats().goal_store_failures >= 1);
    assert_eq!(runtime.snapshot().somatic.energy, 35.0);
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Resource)
            .level_bp,
        0,
        "failed durable mirror must not commit the candidate sandbox"
    );

    for _ in 0..3 {
        runtime.record_progress_witness(ProgressWitness::empty());
    }
    assert_eq!(
        runtime
            .sandbox()
            .unwrap()
            .zone(SandboxZoneKind::Resource)
            .level_bp,
        1_500,
        "the next Sleep retries internal resource recovery"
    );
    assert_eq!(runtime.stats().sandbox_actions, sandbox_actions_before);
    assert_eq!(runtime.stats().learning_updates, learning_updates_before);
}
