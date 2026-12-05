//! M47 可追溯矩阵 CI 校验（工单 §3.9 / §6）。
//!
//! 纯 Rust、进程内读仓库文件：不依赖 python、不依赖 cwd（路径全部由
//! `CARGO_MANIFEST_DIR` 推导）。任何不一致都直接失败，不做跳过。
//!
//! 校验内容：
//! 1. 两份词典（组件 48 键 / ROW 52 键）结构、枚举、唯一键、非空列；
//! 2. 状态硬规则：CARRIED/PARTIAL ⇒ VERIFIED + 代码 + 测试；INTERFACE_ONLY ⇒ 端口 + 未决；
//!    NOT_CARRIED ⇒ 未决且不得给代码/测试；
//! 3. 指针存在性：代码路径文件存在、测试函数名在 `crates/**` 里存在 `fn <name>(`、
//!    端口属于冻结的 10 个端口且端口名确实出现在 `port_contracts.rs`；
//! 4. 组件键必须在 12 卷正本里出现过（不允许凭空造组件）；
//! 5. 矩阵文档与词典**独立重算**一致：落点键、聚合状态、最弱证据等级、代码/端口/测试并集；
//! 6. 矩阵完整性：12 卷都有行、role_id 唯一且形如 `Vnn-Rnn`、出处文件存在、行号在范围内、
//!    且被引用的那一行确实包含该角色名；文档汇总读数与实际行数一致；
//! 7. 禁止宣称词不出现在词典与矩阵里；任何行都不得把门槛 8 / 长期共处当承载。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const FIELDS: [&str; 9] = [
    "key",
    "status",
    "evidence_grade",
    "code_paths",
    "ports",
    "tests",
    "limits",
    "open_items",
    "basis",
];
const STATUSES: [&str; 4] = ["CARRIED", "PARTIAL", "INTERFACE_ONLY", "NOT_CARRIED"];
const GRADES: [&str; 3] = ["VERIFIED", "CLUE", "NONE"];
const PORTS: [&str; 10] = [
    "WorldPort",
    "SomaticPort",
    "NeuralPort",
    "EndocrinePort",
    "MemoryPort",
    "MotivationPort",
    "ActionPort",
    "SelfSocialPort",
    "ModelPort",
    "AuditPort",
];
const FORBIDDEN: [&str; 8] = [
    "门槛 8 成立",
    "门槛8成立",
    "自我意识",
    "灵魂",
    "人格权",
    "主观体验",
    "人格成立",
    "涌现",
];
const THRESHOLD_WORDS: [&str; 5] = ["长期共处", "共处", "人际接受度", "门槛 8", "门槛8"];
const LANDING_SEPARATORS: &str = "，、／/→·＋;；";
const MATRIX_RELATIVE: &str = "docs/TRACEABILITY-MATRIX-2026-12-05.md";

#[derive(Clone, Debug)]
struct Entry {
    key: String,
    status: String,
    grade: String,
    code_paths: Vec<String>,
    ports: Vec<String>,
    tests: Vec<String>,
    limits: String,
    open_items: String,
    basis: String,
}

#[derive(Clone, Debug)]
struct DocRow {
    volume: u32,
    role_id: String,
    role_name: String,
    landing: String,
    keys: Vec<String>,
    status: String,
    grade: String,
    code_paths: Vec<String>,
    ports: Vec<String>,
    tests: Vec<String>,
    source_path: String,
    source_line: usize,
}

fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fs::canonicalize(manifest.join("../../../..")).expect("repository root")
}

fn m2_dir() -> PathBuf {
    repo_root().join("prototype/m2")
}

fn components_path() -> PathBuf {
    m2_dir().join("docs/traceability/m47-components.tsv")
}

fn rows_path() -> PathBuf {
    m2_dir().join("docs/traceability/m47-rows.tsv")
}

fn matrix_path() -> PathBuf {
    repo_root().join(MATRIX_RELATIVE)
}

fn read_text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn split_list(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return Vec::new();
    }
    trimmed
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn read_dictionary(path: &Path) -> Vec<Entry> {
    let text = read_text(path);
    let mut lines = text
        .split('\n')
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'));
    let header = lines.next().expect("dictionary header");
    assert_eq!(
        header,
        FIELDS.join("\t"),
        "unexpected header in {}",
        path.display()
    );
    let mut entries = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(
            cells.len(),
            FIELDS.len(),
            "column count in {}: {line}",
            path.display()
        );
        let status = cells[1].to_string();
        assert!(
            STATUSES.contains(&status.as_str()),
            "unknown status {status} in {}",
            path.display()
        );
        let grade = cells[2].to_string();
        assert!(
            GRADES.contains(&grade.as_str()),
            "unknown evidence grade {grade} in {}",
            path.display()
        );
        entries.push(Entry {
            key: cells[0].to_string(),
            status,
            grade,
            code_paths: split_list(cells[3]),
            ports: split_list(cells[4]),
            tests: split_list(cells[5]),
            limits: cells[6].to_string(),
            open_items: cells[7].to_string(),
            basis: cells[8].to_string(),
        });
    }
    entries
}

fn scan_fn_names(line: &str, out: &mut BTreeSet<String>) {
    let bytes = line.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(found) = line[index..].find("fn ") else {
            break;
        };
        let start = index + found + 3;
        let mut end = start;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        if end > start {
            let mut cursor = end;
            while cursor < bytes.len() && bytes[cursor] == b' ' {
                cursor += 1;
            }
            if cursor < bytes.len() && (bytes[cursor] == b'(' || bytes[cursor] == b'<') {
                out.insert(line[start..end].to_string());
            }
        }
        index = end.max(start + 1);
    }
}

fn collect_fn_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut stack = vec![m2_dir().join("crates")];
    while let Some(dir) = stack.pop() {
        let listing =
            fs::read_dir(&dir).unwrap_or_else(|err| panic!("read dir {}: {err}", dir.display()));
        for item in listing {
            let path = item.expect("directory entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                for line in read_text(&path).split('\n') {
                    scan_fn_names(line, &mut names);
                }
            }
        }
    }
    names
}

fn architecture_files() -> Vec<PathBuf> {
    let dir = repo_root().join("docs/architecture");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("read dir {}: {err}", dir.display()))
        .filter_map(|item| item.ok())
        .map(|item| item.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("md"))
        .collect();
    files.sort();
    files
}

fn normalize_token(token: &str) -> String {
    let mut out = String::new();
    let mut chars = token.chars();
    while let Some(ch) = chars.next() {
        if ch == '（' {
            for next in chars.by_ref() {
                if next == '）' {
                    break;
                }
            }
            continue;
        }
        if ch == '(' {
            for next in chars.by_ref() {
                if next == ')' {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out.trim_matches(|ch| ch == ' ' || ch == '。' || ch == '．')
        .to_string()
}

fn split_landing(landing: &str) -> Vec<String> {
    landing
        .split(|ch| LANDING_SEPARATORS.contains(ch))
        .map(normalize_token)
        .filter(|token| !token.is_empty())
        .collect()
}

fn match_component(token: &str, keys: &[String]) -> Option<String> {
    keys.iter()
        .find(|key| token.contains(key.as_str()))
        .cloned()
}

fn aggregate(statuses: &[String]) -> String {
    let unique: BTreeSet<&str> = statuses.iter().map(|item| item.as_str()).collect();
    if unique.len() == 1 {
        return unique
            .into_iter()
            .next()
            .expect("single status")
            .to_string();
    }
    if unique.len() == 2 && unique.contains("NOT_CARRIED") && unique.contains("INTERFACE_ONLY") {
        return "INTERFACE_ONLY".to_string();
    }
    "PARTIAL".to_string()
}

fn weakest_grade(grades: &[String]) -> String {
    grades
        .iter()
        .max_by_key(|grade| {
            GRADES
                .iter()
                .position(|candidate| *candidate == grade.as_str())
                .expect("known grade")
        })
        .expect("at least one grade")
        .clone()
}

fn status_from_badge(badge: &str) -> String {
    // 必须匹配带括号的完整标记：`NOT_CARRIED` 里含有 `CARRIED`，裸子串匹配会误判。
    STATUSES
        .iter()
        .find(|name| badge.contains(&format!("（{name}）")))
        .unwrap_or_else(|| panic!("unknown status badge {badge}"))
        .to_string()
}

fn grade_from_badge(badge: &str) -> String {
    GRADES
        .iter()
        .find(|name| badge.contains(&format!("（{name}）")))
        .unwrap_or_else(|| panic!("unknown evidence badge {badge}"))
        .to_string()
}

fn parse_cell_list(cell: &str) -> Vec<String> {
    let trimmed = cell.trim();
    if trimmed.is_empty() || trimmed == "—" {
        return Vec::new();
    }
    trimmed
        .split('、')
        .map(|item| item.trim().trim_matches('`').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn parse_matrix() -> (Vec<DocRow>, String) {
    let text = read_text(&matrix_path());
    let mut volume = 0u32;
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("### 第 ") {
            if let Some(end) = rest.find(" 卷") {
                volume = rest[..end].trim().parse().expect("volume number");
            }
            continue;
        }
        if !trimmed.starts_with("| V") {
            continue;
        }
        let cells: Vec<String> = trimmed
            .split('|')
            .map(|cell| cell.trim().to_string())
            .collect();
        assert_eq!(cells.len(), 14, "unexpected column count in row: {trimmed}");
        let source = cells[12].trim_matches('`').to_string();
        let (source_path, source_line) = source
            .rsplit_once(':')
            .unwrap_or_else(|| panic!("source cell without line number: {source}"));
        rows.push(DocRow {
            volume,
            role_id: cells[1].clone(),
            role_name: cells[2].clone(),
            landing: cells[3].clone(),
            keys: parse_cell_list(&cells[4]),
            status: status_from_badge(&cells[5]),
            grade: grade_from_badge(&cells[6]),
            code_paths: parse_cell_list(&cells[7]),
            ports: parse_cell_list(&cells[8]),
            tests: parse_cell_list(&cells[9]),
            source_path: source_path.to_string(),
            source_line: source_line.parse().expect("source line number"),
        });
    }
    (rows, text)
}

fn summary_number(text: &str, label: &str) -> usize {
    let line = text
        .split('\n')
        .find(|line| line.contains(label))
        .unwrap_or_else(|| panic!("summary row not found: {label}"));
    let cells: Vec<&str> = line.split('|').map(|cell| cell.trim()).collect();
    cells[2]
        .parse()
        .unwrap_or_else(|_| panic!("summary value for {label}: {}", cells[2]))
}

fn dictionary_maps() -> (BTreeMap<String, Entry>, Vec<String>) {
    let components = read_dictionary(&components_path());
    let rows = read_dictionary(&rows_path());
    let mut map = BTreeMap::new();
    for entry in components.iter().chain(rows.iter()) {
        let key = entry.key.clone();
        assert!(!key.is_empty(), "empty dictionary key");
        assert!(
            map.insert(key.clone(), entry.clone()).is_none(),
            "duplicate dictionary key {key}"
        );
    }
    let mut component_keys: Vec<String> =
        components.iter().map(|entry| entry.key.clone()).collect();
    component_keys.sort_by(|left, right| right.len().cmp(&left.len()));
    (map, component_keys)
}

#[test]
fn m47_dictionaries_are_well_formed() {
    let components = read_dictionary(&components_path());
    let rows = read_dictionary(&rows_path());
    assert!(!components.is_empty(), "component dictionary is empty");
    assert!(!rows.is_empty(), "row dictionary is empty");
    for entry in &components {
        assert!(
            !entry.key.starts_with("ROW:"),
            "component dictionary must not hold ROW keys: {}",
            entry.key
        );
        assert!(
            entry.key.chars().count() >= 2,
            "component key too short: {}",
            entry.key
        );
    }
    for entry in &rows {
        assert!(
            entry.key.starts_with("ROW:V"),
            "row key must look like ROW:Vnn-Rnn: {}",
            entry.key
        );
        assert!(
            entry.key.contains("-R"),
            "row key must carry a role id: {}",
            entry.key
        );
    }
    for entry in components.iter().chain(rows.iter()) {
        assert!(
            !entry.limits.trim().is_empty() && entry.limits.trim() != "-",
            "limits must be written for {}",
            entry.key
        );
        assert!(
            !entry.open_items.trim().is_empty() && entry.open_items.trim() != "-",
            "open items must be written for {}",
            entry.key
        );
        assert!(
            !entry.basis.trim().is_empty() && entry.basis.trim() != "-",
            "basis must be written for {}",
            entry.key
        );
    }
}

#[test]
fn m47_status_rules_hold() {
    for entry in read_dictionary(&components_path())
        .into_iter()
        .chain(read_dictionary(&rows_path()))
    {
        match entry.status.as_str() {
            "CARRIED" | "PARTIAL" => {
                assert_eq!(
                    entry.grade, "VERIFIED",
                    "{} claims {} without verified evidence",
                    entry.key, entry.status
                );
                assert!(
                    !entry.code_paths.is_empty(),
                    "{} claims {} without a code path",
                    entry.key,
                    entry.status
                );
                assert!(
                    !entry.tests.is_empty(),
                    "{} claims {} without a test",
                    entry.key,
                    entry.status
                );
            }
            "INTERFACE_ONLY" => {
                assert!(
                    !entry.ports.is_empty(),
                    "{} is an interface slot without a port",
                    entry.key
                );
            }
            "NOT_CARRIED" => {
                assert!(
                    entry.code_paths.is_empty() && entry.tests.is_empty(),
                    "{} is not carried yet points at code or tests",
                    entry.key
                );
            }
            other => panic!("unexpected status {other}"),
        }
    }
}

#[test]
fn m47_pointers_exist() {
    let names = collect_fn_names();
    let port_contract_source = read_text(&m2_dir().join("crates/fasti-core/src/port_contracts.rs"));
    for port in PORTS {
        assert!(
            port_contract_source.contains(port),
            "frozen port {port} disappeared from port_contracts.rs"
        );
    }
    for entry in read_dictionary(&components_path())
        .into_iter()
        .chain(read_dictionary(&rows_path()))
    {
        for path in &entry.code_paths {
            assert!(
                repo_root().join(path).is_file(),
                "{} points at a missing file {path}",
                entry.key
            );
        }
        for test in &entry.tests {
            assert!(
                names.contains(test),
                "{} points at a missing test function {test}",
                entry.key
            );
        }
        for port in &entry.ports {
            assert!(
                PORTS.contains(&port.as_str()),
                "{} points at an unknown port {port}",
                entry.key
            );
        }
    }
}

#[test]
fn m47_component_keys_are_declared_in_the_volumes() {
    let mut corpus = String::new();
    for path in architecture_files() {
        corpus.push_str(&read_text(&path));
        corpus.push('\n');
    }
    for entry in read_dictionary(&components_path()) {
        assert!(
            corpus.contains(&entry.key),
            "component key {} is not declared anywhere in the 12 volumes",
            entry.key
        );
    }
}

#[test]
fn m47_matrix_document_matches_the_dictionaries() {
    let (dictionary, component_keys) = dictionary_maps();
    let (rows, _) = parse_matrix();
    assert!(!rows.is_empty(), "matrix document has no rows");
    for row in &rows {
        let tokens = split_landing(&row.landing);
        let mut mapped: Vec<String> = Vec::new();
        for token in &tokens {
            if let Some(key) = match_component(token, &component_keys) {
                if !mapped.contains(&key) {
                    mapped.push(key);
                }
            }
        }
        if mapped.is_empty() {
            mapped.push(format!("ROW:{}", row.role_id));
        }
        assert_eq!(
            mapped, row.keys,
            "landing keys for {} do not match the frozen matching rule",
            row.role_id
        );
        let entries: Vec<&Entry> = mapped
            .iter()
            .map(|key| {
                dictionary
                    .get(key)
                    .unwrap_or_else(|| panic!("{} references unknown key {key}", row.role_id))
            })
            .collect();
        let statuses: Vec<String> = entries.iter().map(|entry| entry.status.clone()).collect();
        let grades: Vec<String> = entries.iter().map(|entry| entry.grade.clone()).collect();
        assert_eq!(
            aggregate(&statuses),
            row.status,
            "aggregated status for {} does not match the document",
            row.role_id
        );
        assert_eq!(
            weakest_grade(&grades),
            row.grade,
            "aggregated evidence grade for {} does not match the document",
            row.role_id
        );
        let expected_code: BTreeSet<String> = entries
            .iter()
            .flat_map(|entry| entry.code_paths.clone())
            .collect();
        let expected_ports: BTreeSet<String> = entries
            .iter()
            .flat_map(|entry| entry.ports.clone())
            .collect();
        let expected_tests: BTreeSet<String> = entries
            .iter()
            .flat_map(|entry| entry.tests.clone())
            .collect();
        assert_eq!(
            expected_code,
            row.code_paths.iter().cloned().collect::<BTreeSet<String>>(),
            "code paths for {} do not match the dictionary",
            row.role_id
        );
        assert_eq!(
            expected_ports,
            row.ports.iter().cloned().collect::<BTreeSet<String>>(),
            "ports for {} do not match the dictionary",
            row.role_id
        );
        assert_eq!(
            expected_tests,
            row.tests.iter().cloned().collect::<BTreeSet<String>>(),
            "tests for {} do not match the dictionary",
            row.role_id
        );
    }
}

#[test]
fn m47_matrix_document_is_complete_and_anchor_verified() {
    let (rows, text) = parse_matrix();
    let mut seen = BTreeSet::new();
    let mut per_volume: BTreeMap<u32, usize> = BTreeMap::new();
    for row in &rows {
        assert!(
            seen.insert(row.role_id.clone()),
            "duplicate role id {} in the matrix",
            row.role_id
        );
        assert!(
            row.role_id.starts_with('V') && row.role_id.contains("-R"),
            "malformed role id {}",
            row.role_id
        );
        *per_volume.entry(row.volume).or_insert(0) += 1;
        let path = repo_root().join(&row.source_path);
        assert!(path.is_file(), "missing source volume {}", row.source_path);
        let source_text = read_text(&path);
        let lines: Vec<&str> = source_text.split('\n').collect();
        assert!(
            row.source_line >= 1 && row.source_line <= lines.len(),
            "source line {} out of range for {}",
            row.source_line,
            row.source_path
        );
        let anchor = lines[row.source_line - 1];
        assert!(
            anchor.contains(&row.role_name),
            "anchor {}:{} does not contain role {}",
            row.source_path,
            row.source_line,
            row.role_name
        );
    }
    for volume in 1..=12u32 {
        let count = per_volume.get(&volume).copied().unwrap_or(0);
        assert!(count >= 4, "volume {volume} has only {count} rows");
    }
    for entry in read_dictionary(&rows_path()) {
        let role_id = entry.key.trim_start_matches("ROW:").to_string();
        assert!(
            seen.contains(&role_id),
            "row dictionary key {} has no matrix row",
            entry.key
        );
    }
    assert_eq!(
        summary_number(&text, "矩阵行数"),
        rows.len(),
        "summary row count drifted"
    );
    assert_eq!(
        summary_number(&text, "组件/角色词典键"),
        read_dictionary(&components_path()).len(),
        "summary component key count drifted"
    );
    assert_eq!(
        summary_number(&text, "ROW 级词典键"),
        read_dictionary(&rows_path()).len(),
        "summary row key count drifted"
    );
    assert_eq!(
        summary_number(&text, "实物承载（CARRIED）"),
        rows.iter().filter(|row| row.status == "CARRIED").count(),
        "summary CARRIED count drifted"
    );
    assert_eq!(
        summary_number(&text, "代理/部分（PARTIAL）"),
        rows.iter().filter(|row| row.status == "PARTIAL").count(),
        "summary PARTIAL count drifted"
    );
    assert_eq!(
        summary_number(&text, "接口位（INTERFACE_ONLY）"),
        rows.iter()
            .filter(|row| row.status == "INTERFACE_ONLY")
            .count(),
        "summary INTERFACE_ONLY count drifted"
    );
    assert_eq!(
        summary_number(&text, "未承载（NOT_CARRIED）"),
        rows.iter()
            .filter(|row| row.status == "NOT_CARRIED")
            .count(),
        "summary NOT_CARRIED count drifted"
    );
}

#[test]
fn m47_no_forbidden_claims_and_threshold_eight_is_not_claimed() {
    let mut corpus = read_text(&matrix_path());
    corpus.push_str(&read_text(&components_path()));
    corpus.push_str(&read_text(&rows_path()));
    for word in FORBIDDEN {
        assert!(
            !corpus.contains(word),
            "forbidden claim {word} appears in the traceability artifacts"
        );
    }
    let (rows, text) = parse_matrix();
    for row in &rows {
        for word in THRESHOLD_WORDS {
            assert!(
                !row.role_name.contains(word) && !row.landing.contains(word),
                "row {} claims threshold-eight territory via {word}",
                row.role_id
            );
        }
    }
    assert!(
        text.contains("门槛 8 仍无任何结论"),
        "the matrix must state that threshold 8 has no conclusion"
    );
    assert!(
        text.contains("不得作为门槛 8 的证据"),
        "the matrix must state that no row is threshold-eight evidence"
    );
    assert!(
        text.contains("M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md"),
        "the matrix must point at the external observation protocol"
    );
}
