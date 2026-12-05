# M49 设备间迁移 · 2026-12-05

## 1. 范围

把「数据主要保存在本地，可设备间迁移」落成**导出 / 导入命令**（不是手动拷文件），带**清单校验**与**封闭拒绝原因码**。

**不在范围内**：

- 不做增量 / 合并 / 双向同步（只做整包导出与整包导入）。
- 不做静默修复：校验不匹配即拒绝，不改一个字节。
- 不覆盖目标：目标非空即拒绝。
- 不碰 `fasti-core`（见 §2.3）。
- 不带密钥、不带审计环（见 §2.4）。

## 2. 现状复核（已核实）

| # | 事实 | 出处 |
| --- | --- | --- |
| 1 | 真实状态文件名是 **`goals.fasti`**（复数） | `fasti-autonomy/src/lib.rs:521`；`scripts/backup-drill.sh` `STATE_FILES` |
| 2 | `goal.fasti`（单数）**只出现在测试夹具**里 | `m40` / `m41` / `m48_*` 等测试的 `root.join("goal.fasti")` |
| 3 | 记忆存储带一个**维护日志** `memory.fasti.tasks`（路径 = 记忆路径 + `.tasks`），存未落盘的维护任务（`task_id` + `completed`） | `ports.rs:819` `maintenance_journal_path`；`ports.rs:569` `MaintenanceJournalEntry` |
| 4 | **该日志不在任何备份脚本或 SOP 里** | `scripts/backup-drill.sh` 的 `STATE_FILES` 只有三个 `.fasti` |
| 5 | 三个存储都容忍文件缺失（`!path.exists()` → `None`） | `goal_store.rs:138` / `learning_store.rs:390` |
| 6 | 记忆文件有**盘上版本**（`on_disk_version: Option<u8>`，当前写 4） | `ports.rs:997` / `ports.rs:1178` / `ports.rs:1240` |
| 7 | 打开存储端口可能写盘（`FileMemoryStore::new` 会开日志并 `load()`；`resume_maintenance_batch` 会写） | `ports.rs:1011`；`fasti-maintenance/src/lib.rs` `MaintenanceWorker::open` |
| 8 | `status` 入口**不可**构造 Runtime、**不可**打开存储端口 | M45.4 冻结口径 |

### 2.1 导出必须带维护日志

**第 3 + 4 条合起来是一个真实缺口**：若记忆侧有已接受但未落盘的维护任务，只导 `memory.fasti` 会**丢数据**。因此 M49 的包内含 **4 个文件**：

```
memory.fasti          记忆（持久）
memory.fasti.tasks    记忆维护日志（未落盘任务）
goals.fasti           目标
learning.fasti        学习
```

`scripts/backup-drill.sh` 漏掉 `.tasks` 的问题登记为遗留（§6 第 1 条），本轮不改既有脚本。

### 2.2 为什么只做字节级、不解析行

- 解析行需要打开存储端口，而**打开端口可能写盘**（第 7 条）——导出必须是只读的。
- 复制现有解析逻辑等于第二套 parser，必然与主实现漂移。
- 因此 M49 **只做字节级复制 + 字节数 / 换行数 / 校验和**，不解析任何行。

**诚实边界**：导入只保证「字节与清单一致 + 目标为空」，**不保证行可被当前 reader 解析**——后者由既有恢复 / 状态入口负责。

### 2.3 落点：`scripts/migrate.py`（**实跑后改判，见 §9.1**）

**初版拍板**落在 `fasti-maintenance` crate。**实跑被门禁推翻**：`crates/fasti-core/tests/m39_boundary_tests.rs` 的三条冻结断言失败——

| 断言 | 冻结内容 |
| --- | --- |
| `state_file_names_appear_only_in_the_composition_root` | 状态文件名**只能**被组合根 `crates/fasti-autonomy/src/lib.rs` 命名 |
| `no_concrete_fourth_state_file_name_exists_in_sources` | 全仓 `crates/*/src` 的 `.fasti` 字面量集合必须**恰好**等于冻结集（`memory.fasti` / `goals.fasti` / `learning.fasti` + 三个 bench 同族名）；`memory.fasti.tasks` 不在其中 |
| `file_writes_stay_inside_the_authorized_writers` | 写文件 API 只允许出现在 7 个白名单文件里 |

迁移工具**必须**命名状态文件并写它们，因此**不可能**留在 `crates/*/src` 内而不削弱这条边界。

**改判**：落成 **`scripts/migrate.py`**（python3 标准库）。理由：① 该边界自己声明扫描范围是 `crates/*/src/**/*.rs`，其余交部署侧约束；② 既有 `scripts/backup-drill.sh`（M45.5）已在这个层级复制状态文件，是既有惯例；③ 不改冻结测试 = 不侵蚀边界。

**`fasti-core` 与全部 crate 生产代码本轮一个字节不改。** Rust 侧只留一个**进程级集成测试**把脚本拉进 `cargo test` 门禁（tests 目录不在扫描范围内）。

### 2.4 审计环与密钥：不带

- **审计环**（有界 8192、**易失**、不落盘；四条 trace hash 全从它算出）：不带。三个理由——① 它本来就不持久化，带过去等于把「这台设备发生过的历史」塞进另一台，归属会乱；② 里面的 id 与时间戳是设备本地的，会和 M44.4 身份 scope 跳变检测、M44.5 恢复差异检测打架；③ 只有最近 8192 条，价值低风险高。
- **密钥**：不带。密钥只在宿主侧（环境变量或系统密钥链），到新设备重新注入。

两条都以**清单内的显式声明**落盘（`declare no-secrets` / `declare no-audit-ring`），导入时必须存在，缺失即拒绝。

## 3. 清单格式（`migration-manifest.txt`）

纯文本、**行序固定**、无第三方依赖、可 diff、可审计：

```
fasti-migration-manifest 1
file memory.fasti <bytes> <lines> <fnv1a64-hex16>
file memory.fasti.tasks <bytes> <lines> <fnv1a64-hex16>
file goals.fasti <bytes> <lines> <fnv1a64-hex16>
file learning.fasti <bytes> <lines> <fnv1a64-hex16>
declare no-secrets
declare no-audit-ring
manifest-checksum <fnv1a64-hex16>
```

| 项 | 口径 |
| --- | --- |
| 版本 | `MIGRATION_MANIFEST_VERSION = 1`；未知版本 → 拒绝 |
| 文件行 | 名称必须来自**封闭白名单**且**顺序固定**；`bytes` = 字节数；`lines` = `b'\n'` 字节数；`checksum` = 字节串的 FNV-1a 64（16 位小写十六进制） |
| 缺失文件 | 记 `0 0 cbf29ce484222325`（空串的 FNV-1a 64 偏移基）；导入时**不写**该文件 |
| 声明行 | 恰好两条、固定顺序，缺失即拒绝 |
| 自校验 | `manifest-checksum` = 其**之前全部字节**（含最后一个换行）的 FNV-1a 64 |
| 总行数 | 恰好 8 行（1 头 + 4 文件 + 2 声明 + 1 自校验） |

**不记录逻辑 tick**：`M48.4-PREMISES` §3.3 原写「导出时刻逻辑 tick」，但导出在**进程外**执行，没有逻辑 tick 可读；写墙钟会引入不可重放的字段。因此改为**不记录任何时刻**，清单完全由内容决定 → 同一源导出两次得到**逐字节相同**的清单。

## 4. 契约

### 4.1 导出

```
export_state(source: &Path, bundle: &Path) -> Result<MigrationReport, MigrationRefusal>
```

1. `source` 必须是已存在目录，否则 `SourceDirMissing`。
2. `bundle` 必须是已存在目录且**完全为空**，否则 `BundleDirMissing` / `BundleNotEmpty`。
3. 逐个读取白名单文件（缺失按空记），**只读**。
4. 写 4 个文件（缺失的不写）+ 清单。

**不打开任何存储端口、不构造 Runtime、不读墙钟。**

### 4.2 导入

```
import_state(bundle: &Path, target: &Path) -> Result<MigrationReport, MigrationRefusal>
```

**先全量校验，全部通过才写**：

| 步 | 校验 | 拒绝码 |
| --- | --- | --- |
| 1 | bundle 是已存在目录 | `BundleDirMissing` |
| 2 | 清单存在 | `ManifestMissing` |
| 3 | 清单可解析且恰好 8 行 | `ManifestMalformed` |
| 4 | 版本 == 1 | `ManifestVersionUnsupported` |
| 5 | 清单自校验和匹配 | `ManifestChecksumMismatch` |
| 6 | 两条声明齐备 | `DeclarationMissing` |
| 7 | 文件名全在白名单且顺序固定 | `FileNameNotAllowed` |
| 8 | 每个声明文件在包里存在（`bytes > 0` 时） | `FileMissing` |
| 9 | 字节数匹配 | `FileBytesMismatch` |
| 10 | 换行数匹配 | `FileLinesMismatch` |
| 11 | 校验和匹配 | `FileChecksumMismatch` |
| 12 | 包内**没有**清单之外的任何文件 | `UnexpectedBundleFile` |
| 13 | target 是已存在目录 | `TargetDirMissing` |
| 14 | 4 个目标路径均**不存在或零长度** | `TargetNotEmpty` |
| 15 | 写入 | `WriteFailed` |

**封闭拒绝原因码**（`MigrationRefusal`，`code()` / `reason()` / `from_code()`，与既有封闭枚举口径一致）：

```
0  SourceDirMissing            1  BundleDirMissing          2  BundleNotEmpty
3  ManifestMissing             4  ManifestMalformed         5  ManifestVersionUnsupported
6  ManifestChecksumMismatch    7  DeclarationMissing        8  FileNameNotAllowed
9  FileMissing                 10 FileBytesMismatch         11 FileLinesMismatch
12 FileChecksumMismatch        13 UnexpectedBundleFile      14 TargetDirMissing
15 TargetNotEmpty              16 WriteFailed               17 ReadFailed
```

### 4.3 原子性边界（诚实声明）

写入顺序固定（白名单顺序）。**跨文件不是事务**：中途失败会留下部分文件，此时返回 `WriteFailed`。不做回滚（回滚等于静默修复）。清单校验阶段（步 1–14）**零写入**——绝大多数错误在写之前就被拒绝。

## 5. 命令行

```
python3 scripts/migrate.py export --state-dir <path> --bundle-dir <path>
python3 scripts/migrate.py import --bundle-dir <path> --state-dir <path>
python3 scripts/migrate.py --self-test
```

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功，stdout 打印 `MIGRATION: ok action=export files=N bytes=M absent=K` |
| 1 | 被拒绝，stderr 打印 `MIGRATION: refused action=... code=<n> reason=<name>` |
| 2 | 用法错误 |

`--self-test` 校验不需要文件系统的内部不变量：18 个拒绝码稠密且不重复、空串校验和等于 FNV-1a 64 偏移基、清单可解析且可复现、清单恰好 8 行。

## 6. 验收

`crates/fasti-maintenance/tests/m49_migration_tests.rs`（**以子进程驱动 `scripts/migrate.py`**）：

| # | 测试 | 断言 |
| --- | --- | --- |
| 1 | `the_script_self_test_passes` | `--self-test` 退出 0 且报 `refusals=18` |
| 2 | `an_export_round_trips_byte_for_byte` | 导出 → 导入到空目录 → 4 个文件逐字节等于源；清单不进状态目录 |
| 3 | `the_manifest_is_deterministic_and_self_verifying` | 同源导出两次清单逐字节相同；8 行结构固定；自校验和可独立复算 |
| 4 | `an_absent_file_is_recorded_as_empty_and_not_restored` | 源缺 `.tasks` → 清单记 `0 0 cbf29ce484222325`；导入后目标仍无该文件 |
| 5 | `a_tampered_bundle_file_is_refused_without_writing` | 同长度改 1 字节 → `file-checksum-mismatch`（12），**零写入** |
| 6 | `a_tampered_manifest_is_refused_without_writing` | 改声明的换行数（仍可解析）→ `manifest-checksum-mismatch`（6），零写入 |
| 7 | `a_missing_declaration_is_refused` | 重建自校验和有效但声明被换掉的清单 → `declaration-missing`（7），零写入 |
| 8 | `an_unknown_manifest_version_is_refused` | 版本改 2 → `manifest-version-unsupported`（5） |
| 9 | `anything_outside_the_allowlist_is_refused` | 包内多一个文件 → `unexpected-bundle-file`（13）；清单写非白名单名 → `file-name-not-allowed`（8） |
| 10 | `a_non_empty_target_is_refused_and_left_alone` | 目标已有非空文件 → `target-not-empty`（15），目标零改动；零长度目标可导入 |
| 11 | `a_missing_directory_is_refused` | 源 / 包 / 目标缺失与重复导出各自命中正确拒绝码（0 / 1 / 2 / 3 / 14） |
| 12 | `migration_stays_outside_the_frozen_crate_boundary` | 静态：脚本**导入白名单**恰好 `__future__` / `argparse` / `os` / `sys`（无时钟、无网络、无子进程）；不含存储端口 / `Runtime` / 密钥标识符；无任何 crate 源码知道迁移；白名单 4 文件且目标名是复数 `goals.fasti`；`.tasks` 确为记忆路径 + `.tasks`；端口 10 / placeholder 不变 / 依赖为空 / 事件种类最大仍 55 |

## 7. 范围纪律（不变量）

- **全部 crate 生产代码零改动**（`fasti-core` / `fasti-autonomy` / `fasti-bench` / `fasti-maintenance`）；不新增端口（仍 10）、placeholder 仍 `["SelfSocialPort", "ModelPort"]`、依赖仍为空。
- **不改 `m39_boundary_tests.rs`**：落点改到 `scripts/` 是为了**不侵蚀**该边界，不是为了绕过它。
- 不新增审计事件种类（最大仍 55）；不改四条 trace hash 的算法与字段顺序。
- 不新增第四个主状态文件——**导出包是产物，不是运行时状态**；清单写在包目录里，不进状态目录。
- 不读墙钟、不引第三方依赖。
- 不做静默修复、不覆盖、不合并、不回滚。

## 8. 文档回写

- `docs/architecture-design-spec.md`：升 v0.62 + `SPEC-OPS-01` 设备间迁移契约 + M49 实现状态/证据边界 + §9 索引行 + §10 变更记录行
- `docs/component-registry.md`：§3.24
- `docs/M26-ROADMAP-2026-12-03.md`：M49 三行（登记 → 冻结 → 收口）
- `docs/MAINTENANCE-OPERATIONS.md`：§30（怎么导、怎么导回、拒绝码对照表、边界）

## 9. 实施回写

（收口时填写）

## 9. 实施回写（2026-12-05 收口）

### 9.1 落点改判（本轮最重要的拍板）

**初版**落 `crates/fasti-maintenance/src/migration.rs` + 新 bin `fasti-migration.rs`：功能正确（7 项自测全绿、CLI 往返逐字节一致），但**全量门禁抓到 3 项 `m39_boundary_tests.rs` 失败**（见 §2.3 表）。读 `m39_boundary_tests.rs` 后确认边界写得很死且**明确**：扫描范围 = `crates/*/src/**/*.rs`（`crate_sources()` 只收每个 crate 的 `src`；tests 目录与 `scripts/` 都在范围外），状态文件名**只能**被组合根命名，具体 `.fasti` 字面量集合必须**恰好**等于冻结集，写文件 API 只允许出现在 7 项封闭白名单。

`memory.fasti.tasks` 不在冻结集内，且迁移必然要写文件 → **Rust 落点无法在不削弱冻结边界的前提下存在**。

**改判**：落 `scripts/migrate.py`（python3 标准库）。理由：① 边界自述扫描范围为 crate 源码、其余交部署侧约束；② `scripts/backup-drill.sh`（M45.5）已在此层级复制状态文件，是既有惯例；③ 不改冻结测试 = 不侵蚀边界。已撤回 `migration.rs` / `fasti-migration.rs` 并还原 `fasti-maintenance/src/lib.rs`。

**大白话利弊**：

| | 落 crate（初版） | 落 scripts（改判） |
| --- | --- | --- |
| 好处 | 类型安全、与核心代码同语言 | 不碰冻结边界；与既有备份脚本同层；改动面极小 |
| 代价 | **必须削弱或改写 M39 冻结测试**——等于把「单写者」这条已收口的契约撬松，牵动 M39.5 / M45.5 一整条链 | 迁移逻辑不在 Rust 类型系统内，靠 12 项进程级测试 + 脚本自检兜住 |
| 判定 | 不可接受（为一个小工具动已冻结边界，收益比极差） | **采纳** |

### 9.2 实跑修正 2 条

1. **「导出时刻逻辑 tick」删除**（登记时口径）：导出在进程外执行，**没有逻辑 tick 可读**；写墙钟会引入不可重放字段 → 清单**不记录任何时刻**，是内容的纯函数，同源导出两次逐字节相同（由 `the_manifest_is_deterministic_and_self_verifying` 断言）。
2. **包内是 4 个文件不是 3 个**：核实发现维护日志 `memory.fasti.tasks`（`ports.rs:819` `journal_name.push(".tasks")`，存 `task_id` + `completed` 的**已接受未落盘**维护任务）**不在任何既有备份脚本或 SOP 里**（`backup-drill.sh` 的 `STATE_FILES` 只有三个 `.fasti`）→ 只导 `memory.fasti` 会**丢数据**。

### 9.3 验收对账（12 项全绿）

`crates/fasti-maintenance/tests/m49_migration_tests.rs`（以子进程驱动脚本，tests 目录不在 M39 扫描范围内）：

| # | 测试 | 覆盖 |
| --- | --- | --- |
| 1 | `the_script_self_test_passes` | 18 码稠密不重复、空串校验和、清单可解析可复现、恰好 8 行 |
| 2 | `an_export_round_trips_byte_for_byte` | 4 文件逐字节一致；清单不进状态目录 |
| 3 | `the_manifest_is_deterministic_and_self_verifying` | 两次导出逐字节相同；8 行结构；自校验和可独立复算 |
| 4 | `an_absent_file_is_recorded_as_empty_and_not_restored` | 缺 `.tasks` → 记 `0 0 cbf29ce484222325`，导入后仍无该文件 |
| 5 | `a_tampered_bundle_file_is_refused_without_writing` | 同长度改 1 字节 → `file-checksum-mismatch`(12)，**零写入** |
| 6 | `a_tampered_manifest_is_refused_without_writing` | 改声明的换行数（仍可解析）→ `manifest-checksum-mismatch`(6) |
| 7 | `a_missing_declaration_is_refused` | 重建自校验和有效但声明被换 → `declaration-missing`(7) |
| 8 | `an_unknown_manifest_version_is_refused` | 版本 2 → `manifest-version-unsupported`(5) |
| 9 | `anything_outside_the_allowlist_is_refused` | 包内夹带 → `unexpected-bundle-file`(13)；清单写越界名 → `file-name-not-allowed`(8) |
| 10 | `a_non_empty_target_is_refused_and_left_alone` | `target-not-empty`(15)，目标零改动；零长度目标可导入 |
| 11 | `a_missing_directory_is_refused` | 命中码 1 / 0 / 3 / 3 / 1 / 14 / 2 |
| 12 | `migration_stays_outside_the_frozen_crate_boundary` | 静态：脚本导入白名单恰好 `__future__`/`argparse`/`os`/`sys`；无存储端口 / `Runtime` / 密钥标识符；无 crate 源码知道迁移；白名单 4 文件且为复数 `goals.fasti`；`.tasks` 确为记忆路径 + `.tasks`；端口 10 / placeholder 不变 / 依赖为空 / 事件种类最大 55 |

**实跑中修掉的 1 条测试设计错误**：初版禁「`audit` / `secret` / `time`」等**裸词**，把模块文档注释与声明字面量误判为违规——这是**检查词汇而非检查能力**。改为查**导入白名单**（无时钟、无网络、无子进程）+ 存储端口 / `Runtime` / 密钥标识符，才是真的能力边界。

### 9.4 读数

- workspace：856 → **868 passed / 0 failed / 0 ignored**（59 → **60 块**）；
- ci-smoke 四条链**未漂移**：`trace_hash 10618009838705198424` / `trace_hash_v2 5998511994638005331` / `trace_hash_outbound 18391255480883862255` / `trace_hash_semantic 11971205482456072460`；
- 矩阵未变：`passed=true rows=131 volumes=12/12 carried=4 partial=95 interface=1 not_carried=31`；
- 门禁全绿：fmt / `check --workspace --all-targets` / test workspace / ci-smoke / `git diff --check` / 矩阵 `--check`（`/tmp/m49_gates.log`）；
- 端口 10、placeholder `["SelfSocialPort","ModelPort"]`、`fasti-core` 依赖空、事件种类最大 55 —— 全部未变。

### 9.5 文档回写

- 总纲 `docs/architecture-design-spec.md`：**v0.61 → v0.62**；新增 `SPEC-OPS-01`（迁移只做字节级 / 封闭白名单 / 自校验清单 / 不记录时刻 / 先全量校验才写 / 不覆盖不合并不静默修复不回滚 / 密钥与审计环不跨设备 / 不保证行可解析 / 实现不得进入 `crates/*/src`）；M49 实现状态 + 证据边界；§9 索引行；§10 变更记录行。
- `docs/component-registry.md`：**§3.24**（部署侧运维契约，不计入脑角色端口计数）。
- `prototype/m2/docs/M26-ROADMAP-2026-12-03.md`：M49 行由「尚未开工」改为「冻结落点并收口」，并记录落点改判与两条实跑修正。
- `prototype/m2/docs/MAINTENANCE-OPERATIONS.md`：**§30**（三条命令 / 4 文件为什么 / 为什么落脚本 / 为什么只做字节级 / 清单格式 / 18 码拒绝表 / 排障口径 / 边界与门槛）。

### 9.6 遗留

1. **`scripts/backup-drill.sh` 的 `STATE_FILES` 仍漏 `memory.fasti.tasks`**（本轮只新增迁移工具，不改既有脚本）；备份 SOP 与迁移白名单目前不一致，属真实缺口。
2. **导入不做「行可被当前 reader 解析」预检**（只做字节级；打开端口可能写盘）：行可解析性交既有恢复 / 状态入口。此边界已在工单 §2.2 与手册 §30.4 写为诚实边界，**用户未逐项确认**。
3. **导入跨文件非事务**：中途失败返回 `write-failed` 并留下部分文件，**不回滚**（回滚等于静默修复）；**用户未确认是否可接受**。
4. M48.4 本体（真实模型进程外宿主接入）仍挂起；M48.4.0 / M48.5 遗留与 M45.5 备份口径缺口见各自工单。

### 9.7 Git / CI 收口

见本轮交接件 `HANDOFF-2026-12-05-M49.md`。
