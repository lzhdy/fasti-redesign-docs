//! M39.4 集成测试：三状态文件真实子进程 SIGKILL drill 与跨文件水位只读检测。
//!
//! 边界：确定性沙箱 + 真实文件存储，不接大模型、自然语言、网络、真实机器人或多智能体。
//! 只断言工程上可引用、可审计、可重放、可回滚的契约；不证明任何脑事实。
//!
//! 三类崩溃时点（工单 §4.3）：
//! 1. `candidate`：学习候选行已落盘、目标未提交（候选 N 窗口）；
//! 2. `goal-committed`：目标已提交、学习 apply 未完成（水位差窗口）；
//! 3. `torn-*` / `corrupt-*`：三文件写入过程中撕裂（torn tail）与损坏（fail-closed）。
//!
//! 撕裂尾行由子进程写入半行后被 SIGKILL 构造：磁盘状态与真实撕裂一致，
//! 但**不是**中断真实 write 系统调用所得，如实标注。

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use fasti_core::{
    DeterministicSandbox, DriveState, FileGoalStore, FileLearningStore, FileMemoryStore, Goal,
    GoalDraft, GoalKind, GoalLedgerSnapshot, GoalOrigin, GoalStatus, GoalStorePort, GoalTransition,
    GoalTransitionKind, LearningJournalRow, LearningSnapshot, LearningStorePort, LearningUpdate,
    MemoryKind, MemoryRecord, MemoryStorePort, PortError, Runtime,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

type FileRuntime = Runtime<FileMemoryStore, FileGoalStore, FileLearningStore>;

fn draft(target_bp: u16) -> GoalDraft {
    GoalDraft {
        kind: GoalKind::Resource,
        origin: GoalOrigin::InternalDrive,
        priority_bp: 8_000,
        target_bp,
        review_at_ns: 1_000,
        abandon_after_ns: 100_000,
        cost_budget_bp: 100,
        parent_goal_id: None,
        reason_code: 21,
        evidence: 7,
    }
}

fn record() -> MemoryRecord {
    MemoryRecord {
        id: 1,
        time_ns: 0,
        kind: MemoryKind::Semantic,
        content: 10,
        strength_bp: 5_000,
        evidence_id: 101,
        parent_event_id: 11,
        relation_key: 0,
    }
}

fn state_dir(stage: &str) -> (PathBuf, PathBuf) {
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "fasti-m394-{stage}-{}-{counter}",
        std::process::id()
    ));
    let ready = std::env::temp_dir().join(format!(
        "fasti-m394-{stage}-{}-{counter}.ready",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&ready);
    (dir, ready)
}

fn cleanup(dir: &Path, ready: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_file(ready);
}

/// 写 ready 文件后永久挂起，等父进程 SIGKILL。
fn freeze(ready: &Path) -> ! {
    std::fs::write(ready, "ready").expect("write ready file");
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

fn append_raw(path: &Path, text: &str) {
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open state file for raw append");
    file.write_all(text.as_bytes()).expect("raw append");
    file.sync_data().expect("sync raw append");
}

fn wait_until_ready(child: &mut Child, ready: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !ready.exists() {
        if let Some(status) = child.try_wait().expect("poll child") {
            panic!("crash-drill child exited before ready: {status}");
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("timed out waiting for crash-drill child ready file");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn kill_child(stage: &str, dir: &Path, ready: &Path) {
    let mut child = Command::new(std::env::current_exe().expect("current test executable"))
        .args(["--exact", "m39_crash_drill_child", "--nocapture"])
        .env("FASTI_M39_STAGE", stage)
        .env("FASTI_M39_DIR", dir)
        .env("FASTI_M39_READY", ready)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn crash-drill child");
    wait_until_ready(&mut child, ready);
    child.kill().expect("kill crash-drill child");
    let status = child.wait().expect("wait for crash-drill child");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(9), "expected SIGKILL on Linux");
    }
    #[cfg(not(unix))]
    assert!(!status.success(), "expected forced child termination");
}

/// 候选行落盘后立刻挂起：制造「学习候选已落盘、目标未提交」的候选 N 窗口。
struct FreezeLearningStore {
    inner: FileLearningStore,
    ready: PathBuf,
    armed: Arc<AtomicBool>,
}

impl LearningStorePort for FreezeLearningStore {
    fn load_learning(&mut self) -> Result<Option<LearningSnapshot>, PortError> {
        self.inner.load_learning()
    }

    fn append_learning_update(&mut self, update: &LearningUpdate) -> Result<bool, PortError> {
        let appended = self.inner.append_learning_update(update)?;
        if appended && self.armed.load(Ordering::SeqCst) {
            freeze(&self.ready);
        }
        Ok(appended)
    }

    fn replace_learning_snapshot(&mut self, snapshot: &LearningSnapshot) -> Result<(), PortError> {
        self.inner.replace_learning_snapshot(snapshot)
    }

    fn learning_journal_rows(&self) -> Result<Vec<LearningJournalRow>, PortError> {
        self.inner.learning_journal_rows()
    }
}

/// 目标快照替换成功后立刻挂起：制造「目标已提交、学习 apply 未完成」的水位差窗口。
struct FreezeGoalStore {
    inner: FileGoalStore,
    ready: PathBuf,
    armed: Arc<AtomicBool>,
}

impl GoalStorePort for FreezeGoalStore {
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
        self.inner.replace_goal_snapshot(snapshot)?;
        if self.armed.load(Ordering::SeqCst) {
            freeze(&self.ready);
        }
        Ok(())
    }
}

fn sandbox() -> DeterministicSandbox {
    DeterministicSandbox::with_levels(10_000, 0, 0, 0)
}

fn open_runtime(dir: &Path) -> FileRuntime {
    let mut runtime = Runtime::with_all_stores(
        16,
        256,
        16,
        FileMemoryStore::new(dir.join("memory.fasti")).expect("open memory store"),
        FileGoalStore::new(dir.join("goals.fasti")).expect("open goal store"),
        FileLearningStore::new(dir.join("learning.fasti")).expect("open learning store"),
    )
    .with_sandbox(sandbox());
    runtime.restore_memory().expect("restore memory");
    runtime.restore_goals().expect("restore goals");
    runtime.restore_learning().expect("restore learning");
    runtime
}

fn count_transitions(runtime: &FileRuntime, kind: GoalTransitionKind) -> usize {
    runtime
        .goals()
        .transitions()
        .filter(|transition| transition.kind == kind)
        .count()
}

#[test]
fn m39_crash_drill_child() {
    let stage = match std::env::var("FASTI_M39_STAGE") {
        Ok(stage) => stage,
        Err(_) => return,
    };
    let dir = PathBuf::from(std::env::var_os("FASTI_M39_DIR").expect("drill dir"));
    let ready = PathBuf::from(std::env::var_os("FASTI_M39_READY").expect("drill ready"));
    std::fs::create_dir_all(&dir).expect("create drill dir");
    let memory_path = dir.join("memory.fasti");
    let goal_path = dir.join("goals.fasti");
    let learning_path = dir.join("learning.fasti");

    // 目标达标即完成：用于「不双完成」断言。
    let target_bp = if stage == "goal-committed" {
        2_500
    } else {
        10_000
    };

    // 先用独立句柄写一条记忆记录，再交给 Runtime，避免同一文件并发写。
    {
        let mut store = FileMemoryStore::new(&memory_path).expect("pre-open memory store");
        store.write(record()).expect("pre-write memory record");
    }

    let armed = Arc::new(AtomicBool::new(false));
    match stage.as_str() {
        "candidate" => {
            let mut runtime = Runtime::with_all_stores(
                16,
                256,
                16,
                FileMemoryStore::new(&memory_path).expect("open memory store"),
                FileGoalStore::new(&goal_path).expect("open goal store"),
                FreezeLearningStore {
                    inner: FileLearningStore::new(&learning_path).expect("open learning store"),
                    ready: ready.clone(),
                    armed: Arc::clone(&armed),
                },
            )
            .with_sandbox(sandbox());
            drive_until_armed_crash(&mut runtime, target_bp, &armed);
            panic!("drill did not reach the armed crash point for stage candidate");
        }
        "goal-committed" => {
            let mut runtime = Runtime::with_all_stores(
                16,
                256,
                16,
                FileMemoryStore::new(&memory_path).expect("open memory store"),
                FreezeGoalStore {
                    inner: FileGoalStore::new(&goal_path).expect("open goal store"),
                    ready: ready.clone(),
                    armed: Arc::clone(&armed),
                },
                FileLearningStore::new(&learning_path).expect("open learning store"),
            )
            .with_sandbox(sandbox());
            drive_until_armed_crash(&mut runtime, target_bp, &armed);
            panic!("drill did not reach the armed crash point for stage goal-committed");
        }
        "torn-learning" | "torn-goals" | "torn-memory" | "corrupt-learning" | "corrupt-goals"
        | "corrupt-memory" => {
            let mut runtime = Runtime::with_all_stores(
                16,
                256,
                16,
                FileMemoryStore::new(&memory_path).expect("open memory store"),
                FileGoalStore::new(&goal_path).expect("open goal store"),
                FileLearningStore::new(&learning_path).expect("open learning store"),
            )
            .with_sandbox(sandbox());
            drive_until_armed_crash(&mut runtime, target_bp, &armed);
            match stage.as_str() {
                "torn-learning" => {
                    append_raw(&learning_path, "U,2,1000,1,0,0,0,0,0,800,1,800,0,0,1");
                }
                "torn-goals" => append_raw(&goal_path, "T,3,1,4,1,1,1,7,1000,1"),
                "torn-memory" => append_raw(&memory_path, "M,999,7,1,10,5000"),
                "corrupt-learning" => append_raw(&learning_path, "U,not-a-number\n"),
                "corrupt-goals" => append_raw(&goal_path, "X,1,2\n"),
                _ => append_raw(&memory_path, "M,abc\n"),
            }
            freeze(&ready);
        }
        other => panic!("unknown crash-drill stage: {other}"),
    }
}

/// 建目标、装填崩溃点、驱动一次动作。装填后若动作没有走到崩溃点，调用方会 panic。
fn drive_until_armed_crash<S, G, L>(
    runtime: &mut Runtime<S, G, L>,
    target_bp: u16,
    armed: &Arc<AtomicBool>,
) where
    S: MemoryStorePort,
    G: GoalStorePort,
    L: LearningStorePort,
{
    runtime.restore_memory().expect("restore memory");
    runtime.restore_goals().expect("restore goals");
    runtime.restore_learning().expect("restore learning");
    runtime
        .propose_goal(draft(target_bp))
        .expect("propose goal");
    runtime.activate_goal(1, 22, 43).expect("activate goal");
    armed.store(true, Ordering::SeqCst);
    runtime.decide_now();
    runtime.pump();
}

#[test]
fn a_crash_in_the_candidate_window_leaves_learning_ahead_and_is_detected() {
    let (dir, ready) = state_dir("candidate");
    kill_child("candidate", &dir, &ready);

    let mut runtime = open_runtime(&dir);
    // 学习侧已承认候选 1；目标侧没有进度、没有完成。
    assert_eq!(runtime.learning().last_outcome_id(), 1);
    assert_eq!(runtime.learning().len(), 1, "候选效果已进账本");
    let goal = runtime.goals().goal(1).expect("goal 1");
    assert_eq!(goal.progress_bp, 0, "目标未提交");
    assert_eq!(goal.status, GoalStatus::Active);
    assert_eq!(
        count_transitions(&runtime, GoalTransitionKind::Progressed),
        0
    );

    // 跨文件水位只读检测必须报出这个不一致。
    let report = runtime.cross_file_watermark_report().expect("report");
    assert!(report.learning_ahead_of_goals, "学习侧领先目标侧");
    assert_eq!(report.orphaned_outcome_id, 1);
    assert_eq!(report.checked_rows, 1);
    assert_eq!(report.unverifiable_rows, 0);
    assert_eq!(report.aborted_rows, 0);

    // 重试同一动作：新编号 2，只推进一次，不双学、不双完成。
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();
    assert_eq!(runtime.stats().sandbox_actions, 1);
    assert_eq!(runtime.stats().learning_updates, 1, "重试只应用一次");
    assert_eq!(runtime.stats().learning_duplicates, 0, "不双学");
    assert_eq!(runtime.learning().last_outcome_id(), 2, "编号不复用");
    assert_eq!(
        count_transitions(&runtime, GoalTransitionKind::Completed),
        0
    );
    assert!(
        runtime.goals().goal(1).expect("goal 1").progress_bp <= 2_500,
        "只推进一次动作的进度"
    );

    // 孤儿编号 1 的目标迁移永远不会出现：检测必须持续可见，而不是一次性告警。
    let report = runtime.cross_file_watermark_report().expect("report");
    assert!(report.learning_ahead_of_goals);
    assert_eq!(report.orphaned_outcome_id, 1);
    assert_eq!(report.learning_journal_rows, 2);

    // 文件内每个编号只有一行 U：撕裂/重复写入都没有发生。
    let store = FileLearningStore::new(dir.join("learning.fasti")).expect("reopen learning");
    let rows = store.learning_journal_rows().expect("journal rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].outcome_id, 1);
    assert_eq!(rows[1].outcome_id, 2);

    cleanup(&dir, &ready);
}

#[test]
fn a_crash_after_the_goal_commit_does_not_double_complete_or_double_learn() {
    let (dir, ready) = state_dir("goal-committed");
    kill_child("goal-committed", &dir, &ready);

    let mut runtime = open_runtime(&dir);
    let goal = runtime.goals().goal(1).expect("goal 1");
    assert_eq!(goal.status, GoalStatus::Completed, "目标已提交并完成一次");
    assert_eq!(goal.progress_bp, 2_500);
    assert_eq!(
        count_transitions(&runtime, GoalTransitionKind::Completed),
        1
    );
    assert_eq!(runtime.learning().last_outcome_id(), 1);
    assert_eq!(runtime.learning().len(), 1);

    // 两边都已落盘：跨文件一致，不应误报。
    let report = runtime.cross_file_watermark_report().expect("report");
    assert!(!report.learning_ahead_of_goals);
    assert_eq!(report.orphaned_outcome_id, 0);
    assert_eq!(report.checked_rows, 1);
    assert_eq!(report.unverifiable_rows, 0);

    // 重试同一动作：目标已非 Active，必须被拒——不产生第二次完成、不产生新学习行。
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();
    assert_eq!(
        count_transitions(&runtime, GoalTransitionKind::Completed),
        1,
        "不双完成"
    );
    assert_eq!(runtime.learning().last_outcome_id(), 1, "不双学");
    assert_eq!(runtime.stats().sandbox_actions, 0);

    // 重放一致：再开一次，账本逐项相同。
    let reopened = open_runtime(&dir);
    assert_eq!(
        reopened.learning().snapshot(),
        runtime.learning().snapshot(),
        "学习账本重放一致"
    );
    assert_eq!(
        reopened.goals().snapshot(),
        runtime.goals().snapshot(),
        "目标账本重放一致"
    );

    cleanup(&dir, &ready);
}

#[test]
fn torn_tails_are_truncated_and_the_next_append_reuses_the_number() {
    // 学习：撕裂尾行被截断，编号 2 未落盘，下一次追加复用该编号且只写一行。
    {
        let (dir, ready) = state_dir("torn-learning");
        kill_child("torn-learning", &dir, &ready);
        let path = dir.join("learning.fasti");
        let raw = std::fs::read(&path).expect("read learning file");
        assert_ne!(raw.last(), Some(&b'\n'), "子进程留下了未完成的尾行");

        let store = FileLearningStore::new(&path).expect("reopen learning store");
        assert_eq!(
            store.snapshot().expect("snapshot").last_outcome_id,
            1,
            "撕裂行按未落盘处理"
        );
        let repaired = std::fs::read_to_string(&path).expect("read repaired file");
        assert!(
            !repaired.contains("U,2,1000,1,0,0,0,0,0,800,1,800,0,0,1"),
            "撕裂尾行已截断"
        );
        assert!(repaired.ends_with('\n'));
        let again = FileLearningStore::new(&path).expect("reopen twice");
        assert_eq!(again.snapshot(), store.snapshot(), "重放稳定");

        let mut runtime = open_runtime(&dir);
        runtime.advance_ns(1_000_000);
        runtime.decide_now();
        runtime.pump();
        assert_eq!(runtime.learning().last_outcome_id(), 2, "编号 2 复用");
        let rows = FileLearningStore::new(&path)
            .expect("reopen after append")
            .learning_journal_rows()
            .expect("rows");
        assert_eq!(rows.len(), 2, "每个编号只有一行");
        assert_eq!(rows[1].outcome_id, 2);
        assert_eq!(runtime.stats().learning_duplicates, 0, "不双学");
        cleanup(&dir, &ready);
    }

    // 目标：撕裂尾行被截断，迁移历史完整保留。
    {
        let (dir, ready) = state_dir("torn-goals");
        kill_child("torn-goals", &dir, &ready);
        let path = dir.join("goals.fasti");
        let raw = std::fs::read_to_string(&path).expect("read goal file");
        assert!(
            raw.ends_with("T,3,1,4,1,1,1,7,1000,1"),
            "子进程留下了未完成的尾行"
        );
        let store = FileGoalStore::new(&path).expect("reopen goal store");
        let first = store.snapshot().expect("snapshot").clone();
        assert!(!first.transitions.is_empty(), "完整迁移保留");
        let repaired = std::fs::read_to_string(&path).expect("read repaired file");
        assert!(
            !repaired.contains("T,3,1,4,1,1,1,7,1000,1"),
            "撕裂尾行已截断"
        );
        assert!(repaired.ends_with('\n'));
        let second = FileGoalStore::new(&path)
            .expect("reopen twice")
            .snapshot()
            .expect("snapshot")
            .clone();
        assert_eq!(first, second, "重放稳定");
        cleanup(&dir, &ready);
    }

    // 记忆：撕裂尾行被截断，已完成记录可重放。
    {
        let (dir, ready) = state_dir("torn-memory");
        kill_child("torn-memory", &dir, &ready);
        let path = dir.join("memory.fasti");
        let raw = std::fs::read_to_string(&path).expect("read memory file");
        assert!(
            raw.ends_with("M,999,7,1,10,5000"),
            "子进程留下了未完成的尾行"
        );

        let store = FileMemoryStore::new(&path).expect("reopen memory store");
        let records = store.replay(0).expect("replay");
        assert!(!records.is_empty(), "完整记录保留");
        assert!(
            records.iter().all(|item| item.id != 999),
            "撕裂行按未落盘处理，不计入"
        );
        let repaired = std::fs::read_to_string(&path).expect("read repaired file");
        assert!(!repaired.contains("M,999,"), "撕裂尾行已截断");
        assert!(repaired.ends_with('\n'));
        let again = FileMemoryStore::new(&path).expect("reopen twice");
        assert_eq!(again.replay(0).expect("replay"), records, "重放稳定");
        cleanup(&dir, &ready);
    }
}

#[test]
fn corrupt_state_files_fail_closed_without_silent_repair() {
    // 学习：完整但无法解析的行 -> Corrupted，且不静默改写文件。
    {
        let (dir, ready) = state_dir("corrupt-learning");
        kill_child("corrupt-learning", &dir, &ready);
        let path = dir.join("learning.fasti");
        let before = std::fs::read(&path).expect("read");
        assert!(matches!(
            FileLearningStore::new(&path),
            Err(PortError::Corrupted)
        ));
        assert_eq!(std::fs::read(&path).expect("read"), before, "不静默修复");
        cleanup(&dir, &ready);
    }

    // 目标：未知行前缀 -> Corrupted。
    {
        let (dir, ready) = state_dir("corrupt-goals");
        kill_child("corrupt-goals", &dir, &ready);
        let path = dir.join("goals.fasti");
        let before = std::fs::read(&path).expect("read");
        assert!(matches!(
            FileGoalStore::new(&path),
            Err(PortError::Corrupted)
        ));
        assert_eq!(std::fs::read(&path).expect("read"), before, "不静默修复");
        cleanup(&dir, &ready);
    }

    // 记忆：完整但无法解析的记录行 -> Corrupted。
    {
        let (dir, ready) = state_dir("corrupt-memory");
        kill_child("corrupt-memory", &dir, &ready);
        let path = dir.join("memory.fasti");
        let before = std::fs::read(&path).expect("read");
        assert!(matches!(
            FileMemoryStore::new(&path),
            Err(PortError::Corrupted)
        ));
        assert_eq!(std::fs::read(&path).expect("read"), before, "不静默修复");
        cleanup(&dir, &ready);
    }
}

#[test]
fn a_healthy_run_reports_no_cross_file_inconsistency() {
    let (dir, ready) = state_dir("healthy");
    let mut runtime = open_runtime(&dir);
    runtime.propose_goal(draft(10_000)).expect("propose goal");
    runtime.activate_goal(1, 22, 43).expect("activate goal");
    runtime.decide_now();
    runtime.pump();
    runtime.advance_ns(1_000_000);
    runtime.decide_now();
    runtime.pump();

    let report = runtime.cross_file_watermark_report().expect("report");
    assert!(!report.learning_ahead_of_goals, "健康路径不误报");
    assert_eq!(report.orphaned_outcome_id, 0);
    assert!(report.checked_rows >= 1, "至少校验了一行");
    assert_eq!(report.unverifiable_rows, 0);
    assert_eq!(report.aborted_rows, 0);
    assert_eq!(
        report.goal_transitions_retained as usize,
        runtime.goals().transitions().count()
    );

    // 只读且确定：再读一次，报告、审计环与统计完全不变。
    let audit_len = runtime.audit().len();
    let stats = runtime.stats();
    let again = runtime.cross_file_watermark_report().expect("report");
    assert_eq!(again, report);
    assert_eq!(runtime.audit().len(), audit_len, "不发审计事件");
    assert_eq!(runtime.stats(), stats, "不改统计");

    cleanup(&dir, &ready);
}
