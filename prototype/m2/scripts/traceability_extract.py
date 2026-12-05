#!/usr/bin/env python3
"""M47 可追溯矩阵的**候选抽取器**：从 12 卷正本的开篇表里抽出角色行。

口径（工单 §3.2）：
  * 矩阵行不是助手发明的清单，而是**卷内开篇表的数据行**，逐行可回指到
    `docs/architecture/<卷>.md:<行号>`；
  * 每卷只取「含工程落点 / 载体 / 生产者列」的那一张开篇表；第 6 卷额外补
    「议题重排表」（人名表只有 4 行，覆盖不足）；
  * 本脚本只做**确定性抽取**，不做任何状态判断；状态与证据由
    `prototype/m2/docs/traceability/m47-components.tsv`（组件/角色词典）与
    `prototype/m2/docs/traceability/m47-roles.tsv`（卷行清单）承载，
    并由 `crates/fasti-core/tests/m47_traceability_tests.rs` 在 CI 里校验。

用法：
  python3 scripts/traceability_extract.py [--json]

输出：
  stdout 逐行 `ROW <role_id> <volume> <line> <role_name> ¦ <landing>`；
  末行 `TRACEABILITY_EXTRACT: volumes=12 rows=N landing_keys=K`；
  `--json` 时额外输出 JSON 数组（供生成器复用）。
退出码：0 抽取成功；1 任一卷缺表或行数低于下限。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

M2_DIR = Path(__file__).resolve().parent.parent
REPO_ROOT = M2_DIR.parent.parent
ARCH_DIR = REPO_ROOT / "docs" / "architecture"

# 每卷配置：卷号 -> (文件名, [(表头定位关键词, role 列, landing 列, 表名)])
# role/landing 列为 -1 表示该表没有落点列（走 ROW 级词典键）。
VOLUME_CONFIG: dict[int, tuple[str, list[tuple[str, int, int, str]]]] = {
    1: (
        "类人心智架构-第1卷-大脑组成与对应架构设计-2026-12-02.md",
        [("## 部件总览表", 0, 2, "部件总览表")],
    ),
    2: (
        "类人心智架构-第2卷-记忆系统虚件实件落点-2026-12-02.md",
        [("## 虚件→实件总览表", 0, 2, "虚件→实件总览表")],
    ),
    3: (
        "类人心智架构-第3卷-情感性格三观虚件实件落点-2026-12-02.md",
        [("## 虚件→实件总览表", 1, 2, "虚件→实件总览表")],
    ),
    4: (
        "类人心智架构-第4卷-学习注意与认知机制算法协议落点-2026-12-02.md",
        [("## 全卷协议挂载总览表", 1, 2, "全卷协议挂载总览表")],
    ),
    5: (
        "类人心智架构-第5卷-睡眠节律与适应性遗忘-2026-12-02.md",
        [("## 睡眠身体现象—程序对应总表", 0, 2, "睡眠身体现象—程序对应总表")],
    ),
    6: (
        "类人心智架构-第6卷-元认知不确定性与自我模型-2026-12-02.md",
        [
            ("### 表三·人名—工程别名—载体—边界表", 0, 2, "人名—工程别名—载体—边界表"),
            ("### 表四·议题重排表", 0, -1, "议题重排表"),
        ],
    ),
    7: (
        "类人心智架构-第7卷-记忆系统的机器实现与持续学习-2026-12-02.md",
        [("### 表二·生物约束—机器实现—FasTI 落点表", 0, 2, "生物约束—机器实现—FasTI 落点表")],
    ),
    8: (
        "类人心智架构-第8卷-语言控制面-2026-12-02.md",
        [("### 表二·语言控制面对象总表", 0, -1, "语言控制面对象总表")],
    ),
    9: (
        "类人心智架构-第9卷-他者心智与社会镜映-2026-12-02.md",
        [("### 表二·他者心智对象分层表", 0, -1, "他者心智对象分层表")],
    ),
    10: (
        "类人心智架构-第10卷-成长与矫正-2026-12-02.md",
        [("### 表二·预训练先验分类表", 0, -1, "预训练先验分类表")],
    ),
    11: (
        "类人心智架构-第11卷-决策与奖赏-2026-12-02.md",
        [("### 表三·内生价值账本表", 0, -1, "内生价值账本表")],
    ),
    12: (
        "类人心智架构-第12卷-内化与个体化-2026-12-02.md",
        [("### 表二·文化材料进入个体的通道表", 0, -1, "文化材料进入个体的通道表")],
    ),
}

MIN_ROWS = 4


def split_row(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def clean(cell: str) -> str:
    return cell.replace("**", "").strip()


def extract_volume(volume: int, filename: str, tables: list[tuple[str, int, int, str]]):
    path = ARCH_DIR / filename
    if not path.is_file():
        raise SystemExit(f"traceability_extract: missing volume file {path}")
    lines = path.read_text(encoding="utf-8").split("\n")
    rows: list[dict] = []
    for heading_key, role_col, landing_col, table_name in tables:
        start = None
        for index, line in enumerate(lines):
            if line.startswith(heading_key):
                start = index
                break
        if start is None:
            raise SystemExit(
                f"traceability_extract: volume {volume} heading not found: {heading_key}"
            )
        header = None
        for index in range(start, min(start + 20, len(lines))):
            if lines[index].startswith("|") and index + 1 < len(lines) and "---" in lines[index + 1]:
                header = index
                break
        if header is None:
            raise SystemExit(f"traceability_extract: volume {volume} table not found after {heading_key}")
        cursor = header + 2
        while cursor < len(lines) and lines[cursor].startswith("|"):
            cells = split_row(lines[cursor])
            role = clean(cells[role_col]) if role_col < len(cells) else ""
            landing = clean(cells[landing_col]) if 0 <= landing_col < len(cells) else ""
            # 跳过分组标题行（首列加粗且其余列为空）。
            if role and not role.startswith("一、") and not role.startswith("二、") and not role.startswith("三、"):
                rows.append(
                    {
                        "volume": volume,
                        "volume_file": f"docs/architecture/{filename}",
                        "volume_line": cursor + 1,
                        "source_table": table_name,
                        "role_name": role,
                        "declared_landing": landing,
                        "anchor": lines[cursor].strip()[:80],
                    }
                )
            cursor += 1
    if len(rows) < MIN_ROWS:
        raise SystemExit(
            f"traceability_extract: volume {volume} has {len(rows)} rows (< {MIN_ROWS})"
        )
    for order, row in enumerate(rows, start=1):
        row["role_id"] = f"V{volume:02d}-R{order:02d}"
    return rows


def main() -> int:
    as_json = "--json" in sys.argv[1:]
    all_rows: list[dict] = []
    for volume in sorted(VOLUME_CONFIG):
        filename, tables = VOLUME_CONFIG[volume]
        all_rows.extend(extract_volume(volume, filename, tables))

    landing_keys = sorted(
        {
            token.strip()
            for row in all_rows
            for token in row["declared_landing"].replace("、", "，").replace("＋", "，").split("，")
            if token.strip()
        }
    )

    if as_json:
        print(json.dumps(all_rows, ensure_ascii=False, indent=2))
    else:
        for row in all_rows:
            print(
                f"ROW {row['role_id']} V{row['volume']:02d} L{row['volume_line']} "
                f"{row['role_name']} ¦ {row['declared_landing'] or '-'}"
            )
    print(
        f"TRACEABILITY_EXTRACT: volumes={len(VOLUME_CONFIG)} rows={len(all_rows)} "
        f"landing_keys={len(landing_keys)}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
