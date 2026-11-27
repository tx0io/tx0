mod common;

use common::example;

#[test]
fn task_reference_dropped() {
    example(
        "task-reference-dropped",
        r#"
import asyncio


async def main(worker, group):
    asyncio.create_task(worker())  # want "the task from `asyncio.create_task` is not kept"
    asyncio.ensure_future(worker())  # want "the task from `asyncio.ensure_future` is not kept"
    task = asyncio.create_task(worker())
    group.create_task(worker())
    await task
"#,
    );
}
