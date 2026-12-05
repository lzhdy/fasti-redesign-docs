//! M45.4 只读状态入口。
//!
//! 零写入、零审计事件、零网络：**不构造 Runtime、不打开任何存储端口**。
//! `FileMemoryStore` / `FileGoalStore` / `FileLearningStore` 的 `open` 路径会截断
//! 撕裂尾行并可能创建文件，因此 `status` 只做文件层只读体检，不做跨文件水位判定
//! 与压缩健康读取——那两项需要一次真实 Runtime 打开（会修复撕裂尾行），由
//! soak / 报告提供，运维按手册顺序先跑 `status` 再决定是否启动 Runtime。
//!
//! 状态文件名由组合根（`lib.rs`）传入：本模块不命名任何 `.fasti` 文件
//! （M39.5 静态边界要求状态文件只能由组合根命名）。
//!
//! 退出码：`0` 可继续；`1` 需要人工处置；`2` 状态损坏或不可读（fail-closed）。

use std::path::Path;

pub const EXIT_OK: u8 = 0;
pub const EXIT_ATTENTION: u8 = 1;
pub const EXIT_CORRUPTED: u8 = 2;

/// 学习 journal 压缩阈值与硬上界（与 `fasti-core` 同值；本模块不引入新依赖）。
pub const COMPACT_JOURNAL_LINES: u64 = 1_024;
pub const MAX_LEARNING_JOURNAL_LINES: u64 = 4_096;

/// 状态文件清单条目。`name` 与 `header_prefix` 由组合根提供。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateFileSpec {
    pub name: &'static str,
    pub header_prefix: &'static str,
    /// 旧版本 header 前缀；命中时算「需要人工处置」而不是损坏。
    pub legacy_prefix: Option<&'static str>,
    /// 需要统计的行前缀（例如学习 journal 的 `U,`）；`None` 表示不统计。
    pub row_prefix: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderState {
    Ok,
    Legacy,
    Unrecognized,
    Missing,
}

impl HeaderState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Legacy => "legacy",
            Self::Unrecognized => "unrecognized",
            Self::Missing => "missing",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileInspection {
    pub name: String,
    pub exists: bool,
    pub bytes: u64,
    pub header: String,
    pub header_state: HeaderState,
    pub torn_tail: bool,
    pub complete_lines: u64,
    pub counted_rows: u64,
}

impl Default for HeaderState {
    fn default() -> Self {
        Self::Missing
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportSummary {
    pub passed: bool,
    pub trace_hash: u64,
    pub audit_faults: u64,
    pub memory_write_failures: u64,
    pub goal_store_failures: u64,
    pub learning_store_failures: u64,
    pub self_model_faults: u64,
    pub other_model_faults: u64,
    pub social_mirror_faults: u64,
    pub max_compaction_failures: u64,
    pub max_learning_journal_lines: u64,
    pub learning_at_hard_bound: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusReport {
    pub state_dir: String,
    pub files: Vec<FileInspection>,
    pub learning_journal_rows: u64,
    pub report: Option<ReportSummary>,
    pub attention: Vec<String>,
    pub corrupted: Vec<String>,
    pub exit_code: u8,
}

/// header 分类：当前版本 → `Ok`；旧版本 → `Legacy`；其余 → `Unrecognized`。
pub fn classify_header(header: &str, spec: &StateFileSpec) -> HeaderState {
    if header.starts_with(spec.header_prefix) {
        HeaderState::Ok
    } else if spec
        .legacy_prefix
        .is_some_and(|prefix| header.starts_with(prefix))
    {
        HeaderState::Legacy
    } else {
        HeaderState::Unrecognized
    }
}

/// 纯函数：把一份文件的字节内容转成体检结果（不触碰文件系统）。
pub fn inspect_bytes(spec: &StateFileSpec, bytes: &[u8]) -> FileInspection {
    let header_end = bytes
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(bytes.len());
    let header_raw = String::from_utf8_lossy(&bytes[..header_end]);
    let header: String = header_raw.chars().take(200).collect();
    let header_state = if bytes.is_empty() {
        HeaderState::Missing
    } else {
        classify_header(&header_raw, spec)
    };
    let torn_tail = !bytes.is_empty() && bytes[bytes.len() - 1] != b'\n';
    let complete_lines = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
    let counted_rows = match spec.row_prefix {
        Some(prefix) => bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| line.starts_with(prefix.as_bytes()))
            .count() as u64,
        None => 0,
    };
    FileInspection {
        name: spec.name.to_string(),
        exists: true,
        bytes: bytes.len() as u64,
        header,
        header_state,
        torn_tail,
        complete_lines,
        counted_rows,
    }
}

fn missing_file(spec: &StateFileSpec) -> FileInspection {
    FileInspection {
        name: spec.name.to_string(),
        exists: false,
        header_state: HeaderState::Missing,
        ..FileInspection::default()
    }
}

/// 从本工位自己产出的报告 JSON 里取一个无符号整数键。
/// 报告由 `AutonomyReport::to_json` 生成（无空白、键名固定），因此用定点扫描即可，
/// 不引入 JSON 依赖；不适用于外部生成的报告。
pub fn extract_u64(text: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\":");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

pub fn extract_bool(text: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\":");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// 解析报告摘要；缺 `passed` 或 `trace_hash` 视为不可解析。
pub fn summarize_report(text: &str) -> Option<ReportSummary> {
    Some(ReportSummary {
        passed: extract_bool(text, "passed")?,
        trace_hash: extract_u64(text, "trace_hash")?,
        audit_faults: extract_u64(text, "audit_faults").unwrap_or(0),
        memory_write_failures: extract_u64(text, "memory_write_failures").unwrap_or(0),
        goal_store_failures: extract_u64(text, "goal_store_failures").unwrap_or(0),
        learning_store_failures: extract_u64(text, "learning_store_failures").unwrap_or(0),
        self_model_faults: extract_u64(text, "self_model_faults").unwrap_or(0),
        other_model_faults: extract_u64(text, "other_model_faults").unwrap_or(0),
        social_mirror_faults: extract_u64(text, "social_mirror_faults").unwrap_or(0),
        max_compaction_failures: extract_u64(text, "max_compaction_failures").unwrap_or(0),
        max_learning_journal_lines: extract_u64(text, "max_learning_journal_lines").unwrap_or(0),
        learning_at_hard_bound: extract_bool(text, "learning_at_hard_bound").unwrap_or(false),
    })
}

/// 纯函数：由体检结果与报告摘要算出处置原因与退出码。
pub fn evaluate(
    state_dir: &str,
    files: Vec<FileInspection>,
    report: Option<ReportSummary>,
) -> StatusReport {
    let mut attention = Vec::new();
    let mut corrupted = Vec::new();
    let mut learning_journal_rows = 0;

    for file in &files {
        if !file.exists {
            attention.push(format!("{} missing", file.name));
            continue;
        }
        match file.header_state {
            HeaderState::Ok => {}
            HeaderState::Legacy => {
                attention.push(format!("{} header is a legacy version", file.name))
            }
            HeaderState::Unrecognized => {
                corrupted.push(format!("{} header is unrecognized", file.name))
            }
            HeaderState::Missing => attention.push(format!("{} is empty", file.name)),
        }
        if file.torn_tail {
            attention.push(format!(
                "{} has an incomplete final line (torn tail)",
                file.name
            ));
        }
        if file.counted_rows > 0 {
            learning_journal_rows = file.counted_rows;
        }
    }

    if learning_journal_rows >= MAX_LEARNING_JOURNAL_LINES {
        attention.push(format!(
            "learning journal rows {learning_journal_rows} reached the hard bound {MAX_LEARNING_JOURNAL_LINES}"
        ));
    } else if learning_journal_rows >= COMPACT_JOURNAL_LINES {
        attention.push(format!(
            "learning journal rows {learning_journal_rows} reached the compaction threshold {COMPACT_JOURNAL_LINES}"
        ));
    }

    if let Some(summary) = &report {
        if !summary.passed {
            attention.push("last report passed=false".to_string());
        }
        if summary.learning_at_hard_bound {
            attention.push("last report learning_at_hard_bound=true".to_string());
        }
        for (name, value) in [
            ("audit_faults", summary.audit_faults),
            ("memory_write_failures", summary.memory_write_failures),
            ("goal_store_failures", summary.goal_store_failures),
            ("learning_store_failures", summary.learning_store_failures),
            ("self_model_faults", summary.self_model_faults),
            ("other_model_faults", summary.other_model_faults),
            ("social_mirror_faults", summary.social_mirror_faults),
            ("max_compaction_failures", summary.max_compaction_failures),
        ] {
            if value != 0 {
                attention.push(format!("last report {name}={value}"));
            }
        }
    }

    let exit_code = if !corrupted.is_empty() {
        EXIT_CORRUPTED
    } else if !attention.is_empty() {
        EXIT_ATTENTION
    } else {
        EXIT_OK
    };

    StatusReport {
        state_dir: state_dir.to_string(),
        files,
        learning_journal_rows,
        report,
        attention,
        corrupted,
        exit_code,
    }
}

/// 薄 IO 层：只读状态目录与可选报告文件。
pub fn inspect(
    state_dir: &Path,
    specs: &[StateFileSpec],
    report_path: Option<&Path>,
) -> StatusReport {
    let mut files = Vec::with_capacity(specs.len());
    let mut corrupted = Vec::new();
    if !state_dir.is_dir() {
        corrupted.push(format!(
            "state dir {} is not a directory",
            state_dir.display()
        ));
    }
    for spec in specs {
        let path = state_dir.join(spec.name);
        match std::fs::read(&path) {
            Ok(bytes) => files.push(inspect_bytes(spec, &bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                files.push(missing_file(spec))
            }
            Err(error) => {
                files.push(missing_file(spec));
                corrupted.push(format!("{} unreadable: {error}", spec.name));
            }
        }
    }

    let report = match report_path {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => match summarize_report(&text) {
                Some(summary) => Some(summary),
                None => {
                    corrupted.push(format!(
                        "report {} is not a fasti-autonomy report",
                        path.display()
                    ));
                    None
                }
            },
            Err(error) => {
                corrupted.push(format!("report {} unreadable: {error}", path.display()));
                None
            }
        },
        None => None,
    };

    let mut status = evaluate(&state_dir.display().to_string(), files, report);
    if !corrupted.is_empty() {
        status.corrupted.extend(corrupted);
        status.exit_code = EXIT_CORRUPTED;
    }
    status
}

impl StatusReport {
    pub fn to_json(&self) -> String {
        let files = self
            .files
            .iter()
            .map(|file| {
                format!(
                    "{{\"name\":\"{}\",\"exists\":{},\"bytes\":{},\"header\":\"{}\",\"header_state\":\"{}\",\"torn_tail\":{},\"complete_lines\":{},\"counted_rows\":{}}}",
                    crate::json_escape(&file.name),
                    file.exists,
                    file.bytes,
                    crate::json_escape(&file.header),
                    file.header_state.as_str(),
                    file.torn_tail,
                    file.complete_lines,
                    file.counted_rows
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let report = match &self.report {
            Some(summary) => format!(
                "{{\"passed\":{},\"trace_hash\":{},\"audit_faults\":{},\"memory_write_failures\":{},\"goal_store_failures\":{},\"learning_store_failures\":{},\"self_model_faults\":{},\"other_model_faults\":{},\"social_mirror_faults\":{},\"max_compaction_failures\":{},\"max_learning_journal_lines\":{},\"learning_at_hard_bound\":{}}}",
                summary.passed,
                summary.trace_hash,
                summary.audit_faults,
                summary.memory_write_failures,
                summary.goal_store_failures,
                summary.learning_store_failures,
                summary.self_model_faults,
                summary.other_model_faults,
                summary.social_mirror_faults,
                summary.max_compaction_failures,
                summary.max_learning_journal_lines,
                summary.learning_at_hard_bound
            ),
            None => "null".to_string(),
        };
        let attention = self
            .attention
            .iter()
            .map(|reason| format!("\"{}\"", crate::json_escape(reason)))
            .collect::<Vec<_>>()
            .join(",");
        let corrupted = self
            .corrupted
            .iter()
            .map(|reason| format!("\"{}\"", crate::json_escape(reason)))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"state_dir\":\"{}\",\"files\":[{}],\"learning_journal_rows\":{},\"compact_journal_lines\":{},\"max_learning_journal_lines\":{},\"report\":{},\"attention\":[{}],\"corrupted\":[{}],\"exit_code\":{}}}",
            crate::json_escape(&self.state_dir),
            files,
            self.learning_journal_rows,
            COMPACT_JOURNAL_LINES,
            MAX_LEARNING_JOURNAL_LINES,
            report,
            attention,
            corrupted,
            self.exit_code
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(
        name: &'static str,
        header_prefix: &'static str,
        row_prefix: Option<&'static str>,
    ) -> StateFileSpec {
        StateFileSpec {
            name,
            header_prefix,
            legacy_prefix: None,
            row_prefix,
        }
    }

    #[test]
    fn header_classification_distinguishes_ok_legacy_and_unrecognized() {
        let current = StateFileSpec {
            name: "state-a",
            header_prefix: "HDR-V4,",
            legacy_prefix: Some("HDR-V3,"),
            row_prefix: None,
        };
        assert_eq!(classify_header("HDR-V4,1,2", &current), HeaderState::Ok);
        assert_eq!(classify_header("HDR-V3,1", &current), HeaderState::Legacy);
        assert_eq!(
            classify_header("SOMETHING-ELSE", &current),
            HeaderState::Unrecognized
        );
    }

    #[test]
    fn inspect_bytes_detects_torn_tail_and_counts_rows() {
        let learning = spec("state-c", "HDR-V1", Some("U,"));
        let clean = b"HDR-V1\nE,1\nU,2\nU,3\n";
        let inspection = inspect_bytes(&learning, clean);
        assert_eq!(inspection.header_state, HeaderState::Ok);
        assert!(!inspection.torn_tail);
        assert_eq!(inspection.complete_lines, 4);
        assert_eq!(inspection.counted_rows, 2);

        let torn = b"HDR-V1\nU,2\nU,3";
        let inspection = inspect_bytes(&learning, torn);
        assert!(inspection.torn_tail);
        assert_eq!(inspection.counted_rows, 2);
    }

    #[test]
    fn empty_file_is_reported_as_missing_header() {
        let memory = spec("state-a", "HDR-V4,", None);
        let inspection = inspect_bytes(&memory, b"");
        assert_eq!(inspection.header_state, HeaderState::Missing);
        assert!(!inspection.torn_tail);
        assert_eq!(inspection.bytes, 0);
    }

    #[test]
    fn report_summary_extracts_fixed_keys() {
        let text = "{\"ticks\":10,\"passed\":true,\"trace_hash\":42,\"audit_faults\":0,\"memory_write_failures\":1,\"learning_at_hard_bound\":false,\"bound_learning_journal_lines\":1024,\"max_learning_journal_lines\":7}";
        let summary = summarize_report(text).unwrap();
        assert!(summary.passed);
        assert_eq!(summary.trace_hash, 42);
        assert_eq!(summary.memory_write_failures, 1);
        assert_eq!(summary.max_learning_journal_lines, 7);
        assert!(!summary.learning_at_hard_bound);
        assert!(summarize_report("{\"ticks\":1}").is_none());
    }

    #[test]
    fn evaluate_maps_conditions_to_exit_codes() {
        let ok_file = FileInspection {
            name: "state-a".to_string(),
            exists: true,
            bytes: 10,
            header: "HDR-V4,1".to_string(),
            header_state: HeaderState::Ok,
            torn_tail: false,
            complete_lines: 2,
            counted_rows: 0,
        };
        let clean = evaluate("/tmp/state", vec![ok_file.clone()], None);
        assert_eq!(clean.exit_code, EXIT_OK);
        assert!(clean.attention.is_empty());

        let missing = evaluate(
            "/tmp/state",
            vec![FileInspection {
                name: "state-b".to_string(),
                ..FileInspection::default()
            }],
            None,
        );
        assert_eq!(missing.exit_code, EXIT_ATTENTION);

        let torn = evaluate(
            "/tmp/state",
            vec![FileInspection {
                torn_tail: true,
                ..ok_file.clone()
            }],
            None,
        );
        assert_eq!(torn.exit_code, EXIT_ATTENTION);

        let corrupted = evaluate(
            "/tmp/state",
            vec![FileInspection {
                header_state: HeaderState::Unrecognized,
                ..ok_file.clone()
            }],
            None,
        );
        assert_eq!(corrupted.exit_code, EXIT_CORRUPTED);

        let journal = evaluate(
            "/tmp/state",
            vec![FileInspection {
                counted_rows: COMPACT_JOURNAL_LINES,
                ..ok_file.clone()
            }],
            None,
        );
        assert_eq!(journal.exit_code, EXIT_ATTENTION);
        assert_eq!(journal.learning_journal_rows, COMPACT_JOURNAL_LINES);

        let failed_report = evaluate(
            "/tmp/state",
            vec![ok_file],
            Some(ReportSummary {
                passed: false,
                trace_hash: 1,
                ..ReportSummary::default()
            }),
        );
        assert_eq!(failed_report.exit_code, EXIT_ATTENTION);
    }

    #[test]
    fn status_json_is_parseable_and_carries_exit_code() {
        let status = evaluate(
            "/tmp/state",
            vec![FileInspection {
                name: "state-a".to_string(),
                exists: true,
                bytes: 4,
                header: "HDR-V4,1".to_string(),
                header_state: HeaderState::Ok,
                torn_tail: false,
                complete_lines: 1,
                counted_rows: 0,
            }],
            None,
        );
        let json = status.to_json();
        assert!(json.contains("\"exit_code\":0"));
        assert!(json.contains("\"state_dir\":\"/tmp/state\""));
        assert!(json.contains("\"report\":null"));
    }
}
