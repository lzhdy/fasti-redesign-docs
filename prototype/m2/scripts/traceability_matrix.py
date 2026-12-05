#!/usr/bin/env python3
"""M47 可追溯矩阵生成器：卷行 × 组件/角色词典 → `docs/TRACEABILITY-MATRIX-2026-12-05.md`。

口径（工单 §3.3）：
  * 行来源 = `scripts/traceability_extract.py` 从 12 卷开篇表抽出的角色行（可回指行号）；
  * 落点键只认**第 1/2 卷总览表声明的架构组件名**；落点串里不属于组件名的片段
    （流程步骤、字段名）写进 `landing_notes`，不参与状态判定；
  * 没有任何组件可对的行必须给 **ROW 级词典键**（`ROW:<role_id>`），不允许默认放行；
  * 行状态 = 该行全部落点键状态的聚合：全 CARRIED → CARRIED；含 PARTIAL/混合 → PARTIAL；
    只含 INTERFACE_ONLY → INTERFACE_ONLY；全 NOT_CARRIED → NOT_CARRIED；
  * 证据等级取该行落点键的**最弱**等级（VERIFIED > CLUE > NONE）；
  * 本脚本**只做确定性聚合与渲染**，不做任何状态判断；指针存在性由
    `crates/fasti-core/tests/m47_traceability_tests.rs` 在 CI 里校验。

用法：
  python3 scripts/traceability_matrix.py            # 生成矩阵 + 打印汇总
  python3 scripts/traceability_matrix.py --check    # 只校验，不写文件
  python3 scripts/traceability_matrix.py --diagnose # 列出缺失词典键

退出码：0 成功；1 校验失败（缺键、未知状态、落点为空且无 ROW 键）。
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

M2_DIR = Path(__file__).resolve().parent.parent
REPO_ROOT = M2_DIR.parent.parent
COMPONENTS_TSV = M2_DIR / "docs" / "traceability" / "m47-components.tsv"
ROWS_TSV = M2_DIR / "docs" / "traceability" / "m47-rows.tsv"
OUTPUT_MD = REPO_ROOT / "docs" / "TRACEABILITY-MATRIX-2026-12-05.md"

STATUSES = ("CARRIED", "PARTIAL", "INTERFACE_ONLY", "NOT_CARRIED")
GRADES = ("VERIFIED", "CLUE", "NONE")
STATUS_ORDER = {name: index for index, name in enumerate(STATUSES)}
GRADE_ORDER = {name: index for index, name in enumerate(GRADES)}
STATUS_BADGE = {
    "CARRIED": "✅ 实物承载（CARRIED）",
    "PARTIAL": "🟡 代理/部分（PARTIAL）",
    "INTERFACE_ONLY": "🔌 接口位（INTERFACE_ONLY）",
    "NOT_CARRIED": "❌ 未承载（NOT_CARRIED）",
}
GRADE_BADGE = {"VERIFIED": "已核实（VERIFIED）", "CLUE": "线索（CLUE）", "NONE": "无命中（NONE）"}

SEPARATORS = re.compile(r"[，、／/→·＋;；]")
COMPONENT_FIELDS = [
    "key",
    "status",
    "evidence_grade",
    "code_paths",
    "ports",
    "tests",
    "limits",
    "open_items",
    "basis",
]
ROW_FIELDS = [
    "key",
    "status",
    "evidence_grade",
    "code_paths",
    "ports",
    "tests",
    "limits",
    "open_items",
    "basis",
]


def read_tsv(path: Path, fields: list[str]) -> list[dict]:
    if not path.is_file():
        raise SystemExit(f"traceability_matrix: missing {path}")
    entries: list[dict] = []
    seen: set[str] = set()
    for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), start=1):
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        if cells[0] == fields[0]:
            continue  # header
        if len(cells) != len(fields):
            raise SystemExit(
                f"traceability_matrix: {path}:{number} expected {len(fields)} columns, got {len(cells)}"
            )
        entry = dict(zip(fields, cells))
        if entry["key"] in seen:
            raise SystemExit(f"traceability_matrix: duplicate key {entry['key']} in {path}")
        seen.add(entry["key"])
        if entry["status"] not in STATUSES:
            raise SystemExit(f"traceability_matrix: bad status {entry['status']} for {entry['key']}")
        if entry["evidence_grade"] not in GRADES:
            raise SystemExit(
                f"traceability_matrix: bad evidence_grade {entry['evidence_grade']} for {entry['key']}"
            )
        entries.append(entry)
    return entries


def normalize(token: str) -> str:
    token = re.sub(r"（[^）]*）", "", token)
    token = re.sub(r"\([^)]*\)", "", token)
    return token.strip(" 。．")


def split_landing(landing: str) -> list[str]:
    return [normalize(token) for token in SEPARATORS.split(landing) if normalize(token)]


def match_component(token: str, component_keys: list[str]) -> str | None:
    """落点片段 → 组件键：取包含关系最长匹配（组件名是片段的子串）。"""
    candidates = [key for key in component_keys if key in token]
    if not candidates:
        return None
    return max(candidates, key=len)


def extract_rows() -> list[dict]:
    result = subprocess.run(
        [sys.executable, str(M2_DIR / "scripts" / "traceability_extract.py"), "--json"],
        capture_output=True,
        text=True,
        check=True,
    )
    payload = result.stdout.rsplit("TRACEABILITY_EXTRACT", 1)[0]
    return json.loads(payload)


def aggregate(statuses: list[str]) -> str:
    unique = set(statuses)
    if unique == {"CARRIED"}:
        return "CARRIED"
    if unique == {"NOT_CARRIED"}:
        return "NOT_CARRIED"
    if unique == {"INTERFACE_ONLY"}:
        return "INTERFACE_ONLY"
    if unique == {"NOT_CARRIED", "INTERFACE_ONLY"}:
        return "INTERFACE_ONLY"
    return "PARTIAL"


def weakest_grade(grades: list[str]) -> str:
    return max(grades, key=lambda grade: GRADE_ORDER[grade])


def join(values: list[str]) -> str:
    unique: list[str] = []
    for value in values:
        if value and value != "-" and value not in unique:
            unique.append(value)
    return "；".join(unique) if unique else "—"


def split_field(value: str) -> list[str]:
    if value in ("", "-"):
        return []
    return [item.strip() for item in value.split(",") if item.strip()]


def build() -> tuple[list[dict], dict]:
    components = {entry["key"]: entry for entry in read_tsv(COMPONENTS_TSV, COMPONENT_FIELDS)}
    row_entries = {entry["key"]: entry for entry in read_tsv(ROWS_TSV, ROW_FIELDS)}
    component_keys = sorted(components, key=len, reverse=True)
    rows = extract_rows()

    missing: list[str] = []
    resolved: list[dict] = []
    for row in rows:
        tokens = split_landing(row["declared_landing"])
        mapped: list[str] = []
        notes: list[str] = []
        for token in tokens:
            key = match_component(token, component_keys)
            if key is None:
                notes.append(token)
            elif key not in mapped:
                mapped.append(key)
        row_key = f"ROW:{row['role_id']}"
        if not mapped:
            if row_key not in row_entries:
                missing.append(row_key)
                continue
            mapped = [row_key]
        entries = [components[key] if key in components else row_entries[key] for key in mapped]
        status = aggregate([entry["status"] for entry in entries])
        grade = weakest_grade([entry["evidence_grade"] for entry in entries])
        resolved.append(
            {
                **row,
                "landing_keys": mapped,
                "landing_notes": notes,
                "status": status,
                "evidence_grade": grade,
                "code_paths": [path for entry in entries for path in split_field(entry["code_paths"])],
                "ports": [port for entry in entries for port in split_field(entry["ports"])],
                "tests": [test for entry in entries for test in split_field(entry["tests"])],
                "limits": join([entry["limits"] for entry in entries]),
                "open_items": join([entry["open_items"] for entry in entries]),
                "basis": join([entry["basis"] for entry in entries]),
            }
        )

    stats = {
        "rows": len(resolved),
        "volumes": len({row["volume"] for row in resolved}),
        "carried": sum(1 for row in resolved if row["status"] == "CARRIED"),
        "partial": sum(1 for row in resolved if row["status"] == "PARTIAL"),
        "interface": sum(1 for row in resolved if row["status"] == "INTERFACE_ONLY"),
        "not_carried": sum(1 for row in resolved if row["status"] == "NOT_CARRIED"),
        "missing": missing,
        "component_keys": len(components),
        "row_keys": len(row_entries),
    }
    return resolved, stats


def render(rows: list[dict], stats: dict) -> str:
    lines: list[str] = []
    lines.append("# FasTI 可追溯矩阵（12 卷正本角色 → 代码 / 端口 / 测试 / 证据）")
    lines.append("")
    lines.append("- 日期：2026-12-05（M47）")
    lines.append("- 生成器：`prototype/m2/scripts/traceability_matrix.py`（确定性聚合，勿手改本文件）")
    lines.append("- 行来源：`prototype/m2/scripts/traceability_extract.py` 从各卷开篇表抽取，逐行可回指 `卷文件:行号`")
    lines.append("- 词典：`prototype/m2/docs/traceability/m47-components.tsv`（组件/角色）、`m47-rows.tsv`（无组件可对的行）")
    lines.append("- CI 校验：`prototype/m2/crates/fasti-core/tests/m47_traceability_tests.rs`")
    lines.append("")
    lines.append("## 0. 口径（先读这段，再读表）")
    lines.append("")
    lines.append("1. **行不是助手发明的清单**：每行都是某卷开篇表的一行，`卷:行号` 与 `锚点` 可直接在正本里核对。")
    lines.append("2. **落点键只认第 1/2 卷总览表声明的架构组件名**；落点串里不属于组件名的片段（流程步骤、字段名）进 `落点备注`，不参与状态判定。")
    lines.append("3. **没有任何组件可对的行必须给 ROW 级判定**，不允许默认放行。")
    lines.append("4. **状态聚合**：全 CARRIED → CARRIED；含 PARTIAL 或混合 → PARTIAL；只含 INTERFACE_ONLY → INTERFACE_ONLY；全 NOT_CARRIED → NOT_CARRIED。")
    lines.append("5. **证据等级取该行最弱一档**：VERIFIED（代码路径与测试均可在仓库里核实）> CLUE（只有关键词或相邻实现线索）> NONE（无命中）。")
    lines.append("6. **NOT_CARRIED 不等于「设计上不做」**：它只表示当前仓库没有可指认的承载；是否做、何时做由后续里程碑拍板。")
    lines.append("7. **本矩阵不证明任何门槛**：门槛 7 仍为部分成立，门槛 8 仍无任何结论；长期共处接受度是外部纵向观察项，不由代码测试宣称完成。")
    lines.append("")
    lines.append("## 1. 汇总")
    lines.append("")
    lines.append("| 项 | 读数 |")
    lines.append("| --- | --- |")
    lines.append(f"| 卷覆盖 | {stats['volumes']}/12 |")
    lines.append(f"| 矩阵行数 | {stats['rows']} |")
    lines.append(f"| ✅ 实物承载（CARRIED） | {stats['carried']} |")
    lines.append(f"| 🟡 代理/部分（PARTIAL） | {stats['partial']} |")
    lines.append(f"| 🔌 接口位（INTERFACE_ONLY） | {stats['interface']} |")
    lines.append(f"| ❌ 未承载（NOT_CARRIED） | {stats['not_carried']} |")
    lines.append(f"| 组件/角色词典键 | {stats['component_keys']} |")
    lines.append(f"| ROW 级词典键 | {stats['row_keys']} |")
    lines.append("")
    lines.append("## 2. 逐卷矩阵")
    lines.append("")
    for volume in sorted({row["volume"] for row in rows}):
        volume_rows = [row for row in rows if row["volume"] == volume]
        lines.append(f"### 第 {volume} 卷（{len(volume_rows)} 行）")
        lines.append("")
        lines.append("| role_id | 正本角色 | 卷内声明落点 | 落点键 | 状态 | 证据 | 代码 | 端口 | 测试 | 限制 | 未决 | 出处 |")
        lines.append("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |")
        for row in volume_rows:
            lines.append(
                "| {role_id} | {role_name} | {landing} | {keys} | {status} | {grade} | {code} | {ports} | {tests} | {limits} | {open_items} | `{file}:{line}` |".format(
                    role_id=row["role_id"],
                    role_name=row["role_name"],
                    landing=row["declared_landing"] or "—",
                    keys="、".join(row["landing_keys"]),
                    status=STATUS_BADGE[row["status"]],
                    grade=GRADE_BADGE[row["evidence_grade"]],
                    code="、".join(f"`{path}`" for path in row["code_paths"]) or "—",
                    ports="、".join(row["ports"]) or "—",
                    tests="、".join(f"`{test}`" for test in row["tests"]) or "—",
                    limits=row["limits"],
                    open_items=row["open_items"],
                    file=row["volume_file"],
                    line=row["volume_line"],
                )
            )
        lines.append("")
        notes = sorted({note for row in volume_rows for note in row["landing_notes"]})
        if notes:
            lines.append(f"落点备注（不参与判定）：{'、'.join(notes)}")
            lines.append("")
    lines.append("## 3. 未承载与接口位清单（按卷）")
    lines.append("")
    lines.append("| 卷 | role_id | 正本角色 | 状态 | 未决项 |")
    lines.append("| --- | --- | --- | --- | --- |")
    for row in rows:
        if row["status"] in ("NOT_CARRIED", "INTERFACE_ONLY"):
            lines.append(
                f"| {row['volume']} | {row['role_id']} | {row['role_name']} | {STATUS_BADGE[row['status']]} | {row['open_items']} |"
            )
    lines.append("")
    lines.append("## 4. 与门槛表的关系")
    lines.append("")
    lines.append("- 门槛 1–7 的工程证据仍以 `docs/component-registry.md` §4 为准；本矩阵只补「正本角色 → 承载」的逐行可回指视图。")
    lines.append("- 门槛 8（长期共处中被当作「一个谁」）是外部纵向观察项：协议已立项（`prototype/m2/docs/M44-EXTERNAL-OBSERVATION-PROTOCOL-2026-12-05.md`），无外部平台、无自动上报、无任何观察数据；本矩阵的任何行都不得作为门槛 8 的证据。")
    lines.append("- 组件计数维持 3 ✅ / 6 🟡 / 0 ❌ / 1 🔌；本矩阵的 CARRIED/PARTIAL 行数是**卷内角色条目**计数，与组件计数口径不同，不得互相换算。")
    lines.append("")
    return "\n".join(lines) + "\n"


def main() -> int:
    check_only = "--check" in sys.argv[1:]
    diagnose = "--diagnose" in sys.argv[1:]
    rows, stats = build()
    if stats["missing"]:
        print("MISSING_KEYS: " + ",".join(stats["missing"]))
        print(
            f"TRACEABILITY: passed=false rows={stats['rows']} missing={len(stats['missing'])}"
        )
        return 1
    if diagnose:
        for row in rows:
            print(f"{row['role_id']}\t{row['status']}\t{row['evidence_grade']}\t{'、'.join(row['landing_keys'])}")
        return 0
    rendered = render(rows, stats)
    if not check_only:
        OUTPUT_MD.write_text(rendered, encoding="utf-8")
    else:
        current = OUTPUT_MD.read_text(encoding="utf-8") if OUTPUT_MD.is_file() else ""
        if current != rendered:
            print("TRACEABILITY: passed=false reason=matrix_out_of_date")
            return 1
    print(
        "TRACEABILITY: passed=true rows={rows} volumes={volumes}/12 carried={carried} "
        "partial={partial} interface={interface} not_carried={not_carried}".format(**stats)
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
