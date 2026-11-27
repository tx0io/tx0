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
