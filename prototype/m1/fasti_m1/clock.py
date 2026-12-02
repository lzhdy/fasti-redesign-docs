from __future__ import annotations

from .contracts import Event


class LogicalClock:
    def __init__(self) -> None:
        self._now = 0
        self._sequence = 0

    @property
    def now(self) -> int:
        return self._now

    @property
    def sequence(self) -> int:
        return self._sequence

    def advance(self, ticks: int) -> None:
        if ticks < 0:
            raise ValueError("ticks must be non-negative")
        self._now += ticks

    def next_event_id(self) -> int:
        self._sequence += 1
        return self._sequence

    def make_event(
        self,
        source: str,
        target: str,
        kind: str,
        payload: dict[str, object] | None = None,
        parents: tuple[int, ...] = (),
    ) -> Event:
        return Event(
            event_id=self.next_event_id(),
            time=self._now,
            source=source,
            target=target,
            kind=kind,
            payload={} if payload is None else payload,
            parents=parents,
        )
