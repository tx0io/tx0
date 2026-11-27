mod common;

use common::example;

#[test]
fn nested_event_loop() {
    example(
        "nested-event-loop",
        r#"
import asyncio


async def handler(job):
    return asyncio.run(job())  # want "`asyncio.run` inside a coroutine raises `RuntimeError`, since a loop is already running"


def main(job):
    return asyncio.run(job())
"#,
    );
}
