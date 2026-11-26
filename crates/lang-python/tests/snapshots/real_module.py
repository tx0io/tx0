"""A small task queue, written the way modules usually are."""

from __future__ import annotations

import asyncio
import logging
from collections.abc import Awaitable, Callable, Iterable
from dataclasses import dataclass, field
from typing import Any, Generic, TypeVar

log = logging.getLogger(__name__)

T = TypeVar("T")
MAX_RETRIES = 3


class QueueClosed(Exception):
    """Raised when a task is added to a closed queue."""


@dataclass(order=True)
class Task(Generic[T]):
    priority: int
    name: str = field(compare=False)
    action: Callable[[], Awaitable[T]] = field(compare=False, repr=False)
    retries: int = 0

    def describe(self) -> str:
        return f"{self.name} (priority {self.priority}, {self.retries} retries)"


class TaskQueue:
    def __init__(self, workers: int = 4, *, name: str | None = None) -> None:
        self._queue: asyncio.PriorityQueue[Task[Any]] = asyncio.PriorityQueue()
        self._workers = workers
        self._closed = False
        self.name = name or f"queue-{id(self):x}"
        self.results: dict[str, Any] = {}

    def add(self, task: Task[Any]) -> None:
        if self._closed:
            raise QueueClosed(self.name)
        self._queue.put_nowait(task)

    def add_all(self, tasks: Iterable[Task[Any]]) -> int:
        count = 0
        for task in sorted(tasks):
            self.add(task)
            count += 1
        return count

    async def _worker(self, index: int) -> None:
        while not self._queue.empty():
            task = await self._queue.get()
            try:
                self.results[task.name] = await task.action()
            except Exception as error:  # noqa: BLE001
                if task.retries < MAX_RETRIES:
                    task.retries += 1
                    self._queue.put_nowait(task)
                else:
                    log.warning("worker %d gave up on %s: %r", index, task.describe(), error)
            finally:
                self._queue.task_done()

    async def run(self) -> dict[str, Any]:
        self._closed = True
        async with asyncio.TaskGroup() as group:
            for index in range(self._workers):
                group.create_task(self._worker(index))
        failed = [name for name, value in self.results.items() if value is None]
        match failed:
            case []:
                log.info("all tasks done")
            case [single]:
                log.info("one task failed: %s", single)
            case [first, *rest]:
                log.info("%s and %d more failed", first, len(rest))
        return {key: value for key, value in self.results.items() if value is not None}
