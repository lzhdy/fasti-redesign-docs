from __future__ import annotations

from .contracts import Event, MemoryPort, MemoryRecord


class MemoryHistory:
    def __init__(self, clock, audit, publish) -> None:
        self._clock = clock
        self._audit = audit
        self._publish = publish
        self._records: list[MemoryRecord] = []
        self._next_id = 1

    def write(self, kind: str, content: str, tags: tuple[str, ...] = ()) -> MemoryRecord:
        record = MemoryRecord(
            record_id=self._next_id,
            kind=kind,
            content=content,
            tags=tuple(tags),
            created_at=self._clock.now,
            strength=0.5,
        )
        self._next_id += 1
        self._records.append(record)
        event = self._clock.make_event(
            source="MemoryHistory",
            target="BrainRoles",
            kind="memory.written",
            payload={"record_id": record.record_id, "kind": kind, "tags": list(record.tags)},
        )
        self._publish(event)
        return record

    def recall(self, query: str, limit: int = 10) -> tuple[MemoryRecord, ...]:
        if limit <= 0:
            return ()
        q = query.lower()
        matches = [r for r in self._records if q in r.content.lower() or any(q in t.lower() for t in r.tags)]
        matches.sort(key=lambda r: (r.strength, r.created_at, r.record_id), reverse=True)
        return tuple(matches[:limit])

    def replay(self, since: int = 0) -> tuple[MemoryRecord, ...]:
        return tuple(r for r in self._records if r.created_at >= since)

    def consolidate(self) -> tuple[MemoryRecord, ...]:
        consolidated: list[MemoryRecord] = []
        updated: list[MemoryRecord] = []
        for record in self._records:
            new_record = MemoryRecord(
                record_id=record.record_id,
                kind=record.kind,
                content=record.content,
                tags=record.tags,
                created_at=record.created_at,
                strength=min(1.0, record.strength + 0.1),
            )
            updated.append(new_record)
            consolidated.append(new_record)
        self._records = updated
        event = self._clock.make_event(
            source="MemoryHistory",
            target="BrainRoles",
            kind="memory.consolidated",
            payload={"record_ids": [r.record_id for r in consolidated]},
        )
        self._publish(event)
        return tuple(consolidated)
