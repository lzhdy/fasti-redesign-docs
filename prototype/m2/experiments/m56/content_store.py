"""ContentStore 语义旁路 —— 按 `docs/M56.1-SIDECAR-CONTRACT-2026-12-06.md` §2 schema 实现。

实验期边界（M56.1 §1.2 拍板，勿越过）：

* **内存态、不落盘** —— 不新增第 4 个主状态文件，不碰写文件 API 白名单。
* **不进 ``crates/*/src``** —— ``l6_model.rs`` / ``l6_proposal.rs`` / ``l6_coordinator.rs``
  生产区禁 ``String``，语义文本只允许停在进程外侧。
* **不开第 11 个端口** —— 复用 ModelPort 的进程外边界承载本旁路。
* **内核 DTO 不改** —— 内核 ``MemoryRecord.content: u64`` 不改字段名、不改位宽；
  本旁路把该 u64 语义上当 ``content_ref``，自行维护 ref↔body 映射。
  **映射丢失时该 ref 在候选侧不可用，且不回写内核。**

生命周期规则（M56.1 §2.2）：

* 新解释**不覆盖**旧解释 —— 旧版置 ``Revised`` / ``Deprecated``，保留可追溯版本链
  （对应 M56「解释竞争与修订」）。
* **无 provenance 的内容不得进入候选**。
* 淘汰**不静默** —— 上界进报告自描述，被淘汰条目记审计。
* 实验期只在进程结束时清空；跨会话删除 / 持久化规则留持久化里程碑。
"""

from __future__ import annotations

import time
from dataclasses import dataclass, field, asdict
from typing import Any, Iterable

# 封闭枚举（M56.1 §2.1）。枚举值在旁路侧封闭，**不进 core 词汇表**。
CONTENT_TYPES = (
    "EventDescription",
    "Relation",
    "GoalStatement",
    "Interpretation",
    "SelfReport",
)
LIFECYCLE_STATES = ("Active", "Revised", "Deprecated")
PROVENANCE_SOURCES = ("ModelProposal", "KernelEvent", "ExternalObservation")

MAX_CONTENT_REF = (1 << 64) - 1


class ContentStoreError(Exception):
    """旁路拒绝写入 / 读取。"""


@dataclass
class Provenance:
    """来源留痕。缺失即拒绝进候选（M56.1 §2.2）。"""

    source: str  # PROVENANCE_SOURCES 之一
    source_version: str
    created_ns: int

    def __post_init__(self) -> None:
        if self.source not in PROVENANCE_SOURCES:
            raise ContentStoreError(f"provenance.source 必须属于 {PROVENANCE_SOURCES}")

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


@dataclass
class ContentEntry:
    """一条语义内容。字段与 M56.1 §2.1 一一对应。"""

    content_ref: int
    semantic_content: str
    content_type: str
    provenance: Provenance
    source_links: tuple[int, int] = (0, 0)
    version: int = 1
    lifecycle: str = "Active"
    embedding_ref: int | None = None
    supersedes: int | None = None
    created_ns: int = field(default_factory=time.time_ns)

    def __post_init__(self) -> None:
        if self.content_type not in CONTENT_TYPES:
            raise ContentStoreError(f"content_type 必须属于 {CONTENT_TYPES}")
        if self.lifecycle not in LIFECYCLE_STATES:
            raise ContentStoreError(f"lifecycle 必须属于 {LIFECYCLE_STATES}")
        if not (0 <= self.content_ref <= MAX_CONTENT_REF):
            raise ContentStoreError("content_ref 必须是 u64 范围内的整数")
        if len(self.source_links) != 2 or any(
            not isinstance(x, int) or x < 0 or x > 0xFFFFFFFF for x in self.source_links
        ):
            raise ContentStoreError("source_links 必须是两个 u32")
        if not isinstance(self.version, int) or not (0 <= self.version <= 0xFFFF):
            raise ContentStoreError("version 必须是 u16")

    def to_dict(self) -> dict[str, Any]:
        data = asdict(self)
        data["provenance"] = self.provenance.to_dict()
        data["source_links"] = list(self.source_links)
        return data


class ContentStore:
    """内存态语义旁路。

    ``capacity`` 是拍板上界（M56.1 §2.2：淘汰不静默、上界进报告自描述）。
    淘汰策略用 LRU —— 与内核 ``memory.rs`` 「满容量先扔最老、与强度无关」不同，
    旁路语义体淘汰必须可解释：最近未用的先走，且**逐条记审计**。
    """

    def __init__(self, capacity: int = 256) -> None:
        if capacity <= 0:
            raise ContentStoreError("capacity 必须为正")
        self.capacity = capacity
        self._entries: dict[int, ContentEntry] = {}
        self._order: list[int] = []  # LRU：尾部最新
        self._next_ref: int = 1
        self.audit: list[dict[str, Any]] = []
        self.evicted: list[dict[str, Any]] = []

    # --- 写入 ---
    def put(
        self,
        semantic_content: str,
        content_type: str,
        provenance: Provenance,
        source_links: tuple[int, int] = (0, 0),
        embedding_ref: int | None = None,
        supersedes: int | None = None,
    ) -> ContentEntry:
        """写入一条内容，返回分配了 ``content_ref`` 的条目。

        ``supersedes`` 非空时走修订路径：**不覆盖**旧条目，旧条目置 ``Revised``。
        """
        if not semantic_content or not semantic_content.strip():
            raise ContentStoreError("semantic_content 不得为空")
        if provenance is None:
            raise ContentStoreError("provenance 缺失 —— 无来源内容不得进入旁路")

        entry = ContentEntry(
            content_ref=self._allocate_ref(),
            semantic_content=semantic_content,
            content_type=content_type,
            provenance=provenance,
            source_links=source_links,
            embedding_ref=embedding_ref,
            supersedes=supersedes,
        )

        if supersedes is not None:
            old = self._entries.get(supersedes)
            if old is None:
                raise ContentStoreError(f"supersedes={supersedes} 不存在，无法建立版本链")
            if old.lifecycle == "Active":
                old.lifecycle = "Revised"
                self._audit("revise", old.content_ref, f"被 {entry.content_ref} 修订")
            entry.version = min(old.version + 1, 0xFFFF)

        self._evict_if_needed()
        self._entries[entry.content_ref] = entry
        self._order.append(entry.content_ref)
        self._audit("put", entry.content_ref, f"type={content_type} v{entry.version}")
        return entry

    def deprecate(self, content_ref: int, reason: str) -> None:
        entry = self._entries.get(content_ref)
        if entry is None:
            raise ContentStoreError(f"content_ref={content_ref} 不存在")
        entry.lifecycle = "Deprecated"
        self._audit("deprecate", content_ref, reason)

    # --- 读取 ---
    def get(self, content_ref: int) -> ContentEntry | None:
        """按 ref 取。映射缺失返回 ``None`` —— 调用方必须视为「候选侧不可用」，
        且**不得回写内核**（M56.1 §2.2）。"""
        entry = self._entries.get(content_ref)
        if entry is None:
            self._audit("miss", content_ref, "映射缺失")
            return None
        self._touch(content_ref)
        return entry

    def candidates(self) -> list[ContentEntry]:
        """可进入候选的条目：**Active 且 provenance 完整**（M56.1 §2.2）。"""
        return [
            e
            for e in self._entries.values()
            if e.lifecycle == "Active" and e.provenance is not None
        ]

    def by_type(self, content_type: str) -> list[ContentEntry]:
        if content_type not in CONTENT_TYPES:
            raise ContentStoreError(f"content_type 必须属于 {CONTENT_TYPES}")
        return [e for e in self.candidates() if e.content_type == content_type]

    def version_chain(self, content_ref: int) -> list[ContentEntry]:
        """沿 ``supersedes`` 回溯版本链（不覆盖旧解释的证据）。"""
        chain: list[ContentEntry] = []
        cursor = self._entries.get(content_ref)
        seen: set[int] = set()
        while cursor is not None and cursor.content_ref not in seen:
            seen.add(cursor.content_ref)
            chain.append(cursor)
            cursor = (
                self._entries.get(cursor.supersedes)
                if cursor.supersedes is not None
                else None
            )
        return chain

    # --- 自描述上界与审计 ---
    def describe_bounds(self) -> dict[str, Any]:
        """上界自描述（M56.1 §2.2 + M39.6 同类做法：脚本只做显式复核）。"""
        return {
            "bound_capacity": self.capacity,
            "current_len": len(self._entries),
            "evicted_total": len(self.evicted),
            "audit_len": len(self.audit),
        }

    def snapshot(self) -> dict[str, Any]:
        return {
            "bounds": self.describe_bounds(),
            "entries": [e.to_dict() for e in self._entries.values()],
            "audit": list(self.audit),
            "evicted": list(self.evicted),
        }

    def clear(self) -> None:
        """实验期只在进程结束时清空；不落盘、不留痕为持久状态。"""
        self._entries.clear()
        self._order.clear()
        self.audit.clear()
        self.evicted.clear()
        self._next_ref = 1

    # --- 内部 ---
    def _allocate_ref(self) -> int:
        ref = self._next_ref
        self._next_ref += 1
        if ref > MAX_CONTENT_REF:
            raise ContentStoreError("content_ref 空间耗尽")
        return ref

    def _touch(self, content_ref: int) -> None:
        if content_ref in self._order:
            self._order.remove(content_ref)
            self._order.append(content_ref)

    def _evict_if_needed(self) -> None:
        while len(self._entries) >= self.capacity and self._order:
            victim_ref = self._pick_victim()
            if victim_ref is None:
                return
            self._order.remove(victim_ref)
            victim = self._entries.pop(victim_ref, None)
            if victim is None:
                continue
            # 淘汰不静默：逐条记审计 + 留存被淘汰内容摘要。
            record = victim.to_dict()
            record["evicted_reason"] = "capacity_priority_lru"
            self.evicted.append(record)
            self._audit(
                "evict",
                victim_ref,
                f"capacity={self.capacity} lifecycle={victim.lifecycle}",
            )

    def _pick_victim(self) -> int | None:
        """淘汰顺序：**非 Active 优先于 Active**，同类内取最久未用。

        拍板理由：``Active`` 是当前可用候选集，``Revised`` / ``Deprecated`` 是历史证据。
        若一律按 LRU，修订链会被最先淘汰，「多解释并存 + 来源留痕」将失去证据。
        因此历史条目先走、当前候选后走；两类淘汰都逐条记审计，不静默。
        """
        stale = [
            ref
            for ref in self._order
            if (entry := self._entries.get(ref)) is not None and entry.lifecycle != "Active"
        ]
        if stale:
            return stale[0]
        return self._order[0] if self._order else None

    def _audit(self, action: str, content_ref: int, detail: str) -> None:
        self.audit.append(
            {
                "action": action,
                "content_ref": content_ref,
                "detail": detail,
                "at_ns": time.time_ns(),
            }
        )


def entries_to_prompt_block(entries: Iterable[ContentEntry]) -> str:
    """把候选条目渲染成上下文块（对应可达性机制①「上下文选择」）。

    只输出**结构化事实**：ref / 类型 / 版本 / 来源 / 正文。
    不附加任何表演性措辞；激素内感受表征由调用方另行以封闭码表注入。
    """
    lines = []
    for entry in entries:
        lines.append(
            f"[ref={entry.content_ref} type={entry.content_type} "
            f"v{entry.version} src={entry.provenance.source}] "
            f"{entry.semantic_content}"
        )
    return "\n".join(lines)
