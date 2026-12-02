mod common;

use common::example;

#[test]
fn coroutine_not_awaited() {
    example(
        "coroutine-not-awaited",
        r#"
import asyncio


async def save(record):
    await asyncio.sleep(0)


async def main(record):
    asyncio.sleep(1)  # want "`asyncio.sleep(...)` makes a coroutine that is never awaited, so it never runs"
    save(record)  # want "`save(...)` makes a coroutine that is never awaited"
    await save(record)
    await asyncio.sleep(1)
    task = asyncio.create_task(save(record))
    await task
"#,
    );
}

#[test]
fn coroutine_methods_not_awaited() {
    example(
        "coroutine-not-awaited",
        r#"
class Job:
    async def save(self, record):
        return record

    def describe(self):
        return "job"

    async def run(self, record):
        self.save(record)  # want "`self.save(...)` makes a coroutine that is never awaited, so it never runs"
        await self.save(record)
        self.describe()


class Patched:
    async def save(self, record):
        return record

    def setup(self, saver):
        self.save = saver

    async def run(self, record):
        self.save(record)


async def main(record):
    job = Job()
    job.save(record)  # want "`job.save(...)` makes a coroutine that is never awaited"
    other = make_job()
    other.save(record)
"#,
    );
}

#[test]
fn coroutine_not_awaited_subprocess() {
    example(
        "coroutine-not-awaited",
        r#"
import asyncio


async def compress(path):
    asyncio.create_subprocess_exec("gzip", path)  # want "`asyncio.create_subprocess_exec(...)` makes a coroutine that is never awaited, so it never runs"
    asyncio.to_thread(print, path)  # want "`asyncio.to_thread(...)` makes a coroutine that is never awaited"
    proc = await asyncio.create_subprocess_exec("gzip", path)
    return await proc.wait()
"#,
    );
}
