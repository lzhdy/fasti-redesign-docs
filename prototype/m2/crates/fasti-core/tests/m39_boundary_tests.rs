//! M39.5 静态边界测试：单写者持久化边界与沙箱/躯体不持久化口径。
//!
//! 工程契约 only。本文件只做源码静态扫描：不构造 Runtime、不写任何状态文件、
//! 不发审计事件、不推进逻辑时钟，因此 ci-smoke trace hash 不应变化。
//! 它证明的是「谁被允许命名状态文件、谁被允许调用写文件 API」这条部署与代码
//! 边界可被机器复核；不证明人格、自我意识、灵魂、人格权、主观体验、真实自我、
//! 身份形而上学连续性、生物机制或门槛 8。
//!
//! 扫描口径（与 `docs/M39-WORK-ORDERS.md` §10.4 一致）：
//! - 只扫描 `crates/*/src/**/*.rs`；
//! - 跳过整行注释（`//` 开头）与文件名以 `_tests.rs` 结尾的测试模块；
//! - 跳过 `#[cfg(test)]` 区域（按花括号深度跟踪，含无花括号的单条 item）；
//! - 「写文件 API」按固定 token 集合判定，不做语义分析；
//! - 状态文件名按引号内含 `.fasti` 的字面量判定。
//!
//! 已知局限：静态扫描只覆盖「字面量命名 × 写文件 API」的交叉，不覆盖运行时
//! 动态拼接的路径（例如从配置读入的状态文件名）。该缺口由部署侧单写者约束承担，
//! 不由本测试声称覆盖。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 冻结的三个主状态文件（唯一允许的持久事实源）。
const STATE_FILES: [&str; 3] = ["memory.fasti", "goals.fasti", "learning.fasti"];

/// autonomy 基准工位使用的同族文件名（同一 state 目录族，不是第四个状态文件）。
const BENCH_STATE_FILES: [&str; 3] = [
    "bench-memory.fasti",
    "bench-goals.fasti",
    "bench-learning.fasti",
];

/// 唯一允许实现文件存储端口的三个模块。
const STORE_MODULES: [&str; 3] = [
    "crates/fasti-core/src/ports.rs",
    "crates/fasti-core/src/goal_store.rs",
    "crates/fasti-core/src/learning_store.rs",
];

/// 命名状态文件的组合根（唯一命名者）。
const COMPOSITION_ROOT: &str = "crates/fasti-autonomy/src/lib.rs";

/// Runtime 组合根：只能经存储端口写，不得自己直写文件。
const RUNTIME_MODULE: &str = "crates/fasti-core/src/runtime.rs";

const SANDBOX_MODULE: &str = "crates/fasti-core/src/sandbox.rs";
const SOMATIC_MODULE: &str = "crates/fasti-core/src/somatic.rs";

/// 写文件/改文件 API 的固定 token 集合（不做语义分析）。
const WRITE_API_TOKENS: [&str; 11] = [
    "fs::write",
    "File::create",
    "OpenOptions",
    "write_all",
    "fs::rename",
    "sync_all",
    "create_dir",
    "remove_file",
    "set_len",
    "fs::copy",
    "fs::remove_dir",
];

/// 生产区允许出现写文件 API 的文件（白名单，逐个有出处）。
///
/// - 三个存储模块：状态文件的唯一写者；
/// - `fasti-autonomy`：只 `create_dir_all` / `remove_dir_all`（自己的 bench 夹具目录），
///   不写任何文件内容；
/// - `fasti-bench`：只在 `std::env::temp_dir()` 写合成夹具（`.txt` / `.tasks`），
///   不命名任何 `.fasti` 状态文件；
/// - `fasti-maintenance` 监督器与 ctl：只写 PID / 状态 / 日志文件，不命名状态文件。
const ALLOWED_FILE_WRITERS: [&str; 7] = [
    "crates/fasti-core/src/ports.rs",
    "crates/fasti-core/src/goal_store.rs",
    "crates/fasti-core/src/learning_store.rs",
    "crates/fasti-autonomy/src/lib.rs",
    "crates/fasti-bench/src/main.rs",
    "crates/fasti-maintenance/src/supervisor.rs",
    "crates/fasti-maintenance/src/bin/fasti-maintenancectl.rs",
];

/// 组合根允许出现的 token：只建/删自己创建的目录，不写任何文件内容。
/// 出处：`fasti-autonomy/src/lib.rs` 的 `create_dir_all`（state 目录与 bench 子目录）
/// 与 `remove_dir_all`（只删自己创建的 `autonomy-bench-<pid>` 夹具目录）。
const ROOT_ALLOWED_TOKENS: [&str; 2] = ["create_dir", "fs::remove_dir"];

/// 明确禁止出现的第四个主状态文件名字面量。
const FORBIDDEN_STATE_FILES: [&str; 14] = [
    "identity.fasti",
    "prepared.fasti",
    "sandbox.fasti",
    "somatic.fasti",
    "body.fasti",
    "growth.fasti",
    "self.fasti",
    "other.fasti",
    "stable.fasti",
    "narrative.fasti",
    "provenance.fasti",
    "journal.fasti",
    "wal.fasti",
    "shadow.fasti",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|err| panic!("read dir {}: {err}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|err| panic!("dir entry under {}: {err}", dir.display()))
            .path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// 返回 `(相对仓库根的路径, 源码)`，按路径排序，便于失败信息稳定。
fn crate_sources() -> Vec<(String, String)> {
    let root = workspace_root();
    let crates = root.join("crates");
    let mut files = Vec::new();
    let entries =
        fs::read_dir(&crates).unwrap_or_else(|err| panic!("read {}: {err}", crates.display()));
    for entry in entries {
        let path = entry.expect("crate dir entry").path();
        let src = path.join("src");
        if src.is_dir() {
            collect_rust_files(&src, &mut files);
        }
    }
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(&root)
                .expect("source path under workspace root")
                .to_string_lossy()
                .replace('\\', "/");
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
            (relative, source)
        })
        .collect()
}

fn source_of(relative: &str) -> String {
    crate_sources()
        .into_iter()
        .find(|(path, _)| path == relative)
        .unwrap_or_else(|| panic!("{relative} not found under crates/*/src"))
        .1
}

fn is_test_module_file(relative: &str) -> bool {
    relative
        .rsplit('/')
        .next()
        .map(|name| name.ends_with("_tests.rs"))
        .unwrap_or(false)
}

/// 一行里落在字符串与行尾注释之外的花括号增减。
fn brace_delta(line: &str) -> (i32, i32) {
    let mut opens = 0;
    let mut closes = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '/' if chars.peek() == Some(&'/') => break,
            '{' => opens += 1,
            '}' => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

/// 一行里的双引号字符串片段（不含引号本身）。
fn quoted_segments(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for ch in line.chars() {
        if in_string {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                current.push(ch);
                escaped = true;
            } else if ch == '"' {
                in_string = false;
                out.push(std::mem::take(&mut current));
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_string = true;
            current.clear();
        }
    }
    out
}

/// 该行命名了哪些 `.fasti` 文件（引号内字面量）。
fn state_literals(line: &str) -> Vec<String> {
    quoted_segments(line)
        .into_iter()
        .filter(|segment| segment.contains(".fasti"))
        .collect()
}

/// 生产区代码行：排除注释行、测试模块文件与 `#[cfg(test)]` 区域。
fn production_lines(relative: &str, source: &str) -> Vec<(usize, String)> {
    if is_test_module_file(relative) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut in_test = false;
    let mut depth: i32 = 0;
    let mut saw_open = false;
    for (index, raw) in source.lines().enumerate() {
        let trimmed = raw.trim_start();
        if !in_test {
            if trimmed.starts_with("#[cfg(test)]") {
                in_test = true;
                depth = 0;
                saw_open = false;
                let (opens, closes) = brace_delta(raw);
                if opens > 0 {
                    saw_open = true;
                }
                depth += opens - closes;
                if saw_open && depth <= 0 {
                    in_test = false;
                } else if !saw_open && trimmed.contains(';') {
                    in_test = false;
                }
                continue;
            }
            if trimmed.starts_with("//") {
                continue;
            }
            out.push((index + 1, raw.to_string()));
            continue;
        }
        let (opens, closes) = brace_delta(raw);
        if opens > 0 {
            saw_open = true;
        }
        depth += opens - closes;
        if saw_open && depth <= 0 {
            in_test = false;
        } else if !saw_open && trimmed.ends_with(';') {
            in_test = false;
        }
    }
    out
}

fn is_store_port_impl(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("impl") && trimmed.contains("StorePort for")
}

#[test]
fn state_file_names_appear_only_in_the_composition_root() {
    let mut named_in: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut offenders = Vec::new();
    for (relative, source) in crate_sources() {
        for (number, line) in production_lines(&relative, &source) {
            for literal in state_literals(&line) {
                let frozen = STATE_FILES.contains(&literal.as_str())
                    || BENCH_STATE_FILES.contains(&literal.as_str());
                if !frozen {
                    offenders.push(format!("{relative}:{number} names {literal}"));
                }
                named_in
                    .entry(literal)
                    .or_default()
                    .insert(relative.clone());
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "production code names a state file outside the frozen set: {offenders:#?}"
    );
    for name in STATE_FILES.iter().chain(BENCH_STATE_FILES.iter()) {
        let files = named_in
            .get(*name)
            .unwrap_or_else(|| panic!("{name} is no longer named anywhere in production code"));
        assert!(
            files.len() == 1 && files.contains(COMPOSITION_ROOT),
            "{name} must be named only by the composition root {COMPOSITION_ROOT}, found {files:?}"
        );
    }
}

#[test]
fn no_concrete_fourth_state_file_name_exists_in_sources() {
    let mut forbidden = Vec::new();
    let mut concrete = BTreeSet::new();
    for (relative, source) in crate_sources() {
        for (index, raw) in source.lines().enumerate() {
            for name in FORBIDDEN_STATE_FILES {
                if raw.contains(name) {
                    forbidden.push(format!("{relative}:{} mentions {name}", index + 1));
                }
            }
            for literal in state_literals(raw) {
                // 测试夹具用 `format!` 占位符命名（含 `{`），不是真实文件名。
                if !literal.contains('{') {
                    concrete.insert(literal);
                }
            }
        }
    }
    assert!(
        forbidden.is_empty(),
        "a forbidden fourth state file name appears in sources: {forbidden:#?}"
    );
    let allowed: BTreeSet<String> = STATE_FILES
        .iter()
        .chain(BENCH_STATE_FILES.iter())
        .map(|name| name.to_string())
        .collect();
    assert_eq!(
        concrete, allowed,
        "concrete .fasti file names must stay exactly the frozen set"
    );
}

#[test]
fn file_writes_stay_inside_the_authorized_writers() {
    let mut writers: BTreeSet<String> = BTreeSet::new();
    let mut offenders = Vec::new();
    let mut root_tokens = Vec::new();
    for (relative, source) in crate_sources() {
        for (number, line) in production_lines(&relative, &source) {
            let tokens: Vec<&str> = WRITE_API_TOKENS
                .iter()
                .copied()
                .filter(|token| line.contains(token))
                .collect();
            if tokens.is_empty() {
                continue;
            }
            if !ALLOWED_FILE_WRITERS.contains(&relative.as_str()) {
                offenders.push(format!("{relative}:{number} uses {tokens:?}"));
                continue;
            }
            writers.insert(relative.clone());
            if relative == COMPOSITION_ROOT {
                root_tokens.extend(tokens.iter().map(|token| token.to_string()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "production code outside the authorized writer whitelist calls a file-write API: {offenders:#?}"
    );
    for module in STORE_MODULES {
        assert!(
            writers.contains(module),
            "{module} must remain a file writer (state files would lose their only writer)"
        );
    }
    for token in root_tokens {
        assert!(
            ROOT_ALLOWED_TOKENS.contains(&token.as_str()),
            "the composition root may only create/remove its own directories, found {token}"
        );
    }
}

#[test]
fn runtime_never_writes_files_directly() {
    let source = source_of(RUNTIME_MODULE);
    for (number, line) in production_lines(RUNTIME_MODULE, &source) {
        for token in WRITE_API_TOKENS {
            assert!(
                !line.contains(token),
                "{RUNTIME_MODULE}:{number} must delegate writes to the store ports, found {token}"
            );
        }
        assert!(
            state_literals(&line).is_empty(),
            "{RUNTIME_MODULE}:{number} must not name a state file"
        );
    }
}

#[test]
fn store_port_implementations_live_in_the_three_store_modules() {
    let mut offenders = Vec::new();
    let mut found = BTreeSet::new();
    for (relative, source) in crate_sources() {
        for (index, raw) in source.lines().enumerate() {
            if is_store_port_impl(raw) {
                found.insert(relative.clone());
                if !STORE_MODULES.contains(&relative.as_str()) {
                    offenders.push(format!("{relative}:{} {raw}", index + 1));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a store port implementation appeared outside the three store modules: {offenders:#?}"
    );
    for module in STORE_MODULES {
        assert!(
            found.contains(module),
            "{module} no longer implements a store port"
        );
    }
}

#[test]
fn sandbox_and_somatic_never_reach_disk() {
    for module in [SANDBOX_MODULE, SOMATIC_MODULE] {
        let source = source_of(module);
        for (number, line) in production_lines(module, &source) {
            for token in WRITE_API_TOKENS {
                assert!(
                    !line.contains(token),
                    "{module}:{number} must stay in memory, found {token}"
                );
            }
            assert!(
                state_literals(&line).is_empty(),
                "{module}:{number} must not name a state file"
            );
        }
        for (index, raw) in source.lines().enumerate() {
            assert!(
                !is_store_port_impl(raw),
                "{module}:{} must not implement a store port",
                index + 1
            );
        }
    }
    let sandbox = source_of(SANDBOX_MODULE);
    assert!(
        sandbox.contains("pub fn with_levels("),
        "the fixed-rebuild anchor `DeterministicSandbox::with_levels` disappeared"
    );
}

#[test]
fn leaf_and_adapter_modules_hold_no_write_handles() {
    let mut checked = 0;
    let mut offenders = Vec::new();
    for (relative, source) in crate_sources() {
        if !relative.starts_with("crates/fasti-core/src/") {
            continue;
        }
        if STORE_MODULES.contains(&relative.as_str())
            || relative == RUNTIME_MODULE
            || relative.ends_with("/lib.rs")
            || is_test_module_file(&relative)
        {
            continue;
        }
        checked += 1;
        for (number, line) in production_lines(&relative, &source) {
            for token in WRITE_API_TOKENS {
                if line.contains(token) {
                    offenders.push(format!("{relative}:{number} uses {token}"));
                }
            }
            for literal in state_literals(&line) {
                offenders.push(format!("{relative}:{number} names {literal}"));
            }
            if is_store_port_impl(&line) {
                offenders.push(format!("{relative}:{number} implements a store port"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a leaf/adapter module reached disk or a store port: {offenders:#?}"
    );
    assert!(
        checked >= 30,
        "expected the full fasti-core module set, only checked {checked}"
    );
}

#[test]
fn scanner_separates_production_from_cfg_test_regions() {
    let runtime = source_of(RUNTIME_MODULE);
    let runtime_production: Vec<String> = production_lines(RUNTIME_MODULE, &runtime)
        .into_iter()
        .map(|(_, line)| line)
        .collect();
    assert!(
        runtime_production
            .iter()
            .all(|line| state_literals(line).is_empty()),
        "runtime production code must not name a state file"
    );
    assert!(
        runtime.contains("m42c-runtime-growth-{}.fasti"),
        "the cfg(test) fixture anchor drifted; update this self-check"
    );

    let root = source_of(COMPOSITION_ROOT);
    assert!(
        production_lines(COMPOSITION_ROOT, &root)
            .iter()
            .any(|(_, line)| line.contains("\"memory.fasti\"")),
        "the composition root must name memory.fasti in production code"
    );

    let ports = source_of("crates/fasti-core/src/ports.rs");
    let ports_production = production_lines("crates/fasti-core/src/ports.rs", &ports);
    assert!(
        ports_production
            .iter()
            .any(|(_, line)| line.contains("impl MemoryStorePort for FileMemoryStore")),
        "the file memory store implementation must stay in production code"
    );
    assert!(
        ports_production
            .iter()
            .any(|(_, line)| line.contains("impl MemoryStorePort for FaultingStore")),
        "the faulting store implementation must stay in production code"
    );
    assert!(
        ports_production
            .iter()
            .all(|(_, line)| !line.contains("register_synthetic_prior_for_test")),
        "a cfg(test) item leaked into the production scan"
    );
}
