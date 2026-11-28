mod common;

use common::example;

#[test]
fn async_without_await() {
    example(
        "async-without-await",
        r#"
import asyncio


async def load(path):  # want "`load` is `async` but never awaits"
    return open(path).read()


async def fetch(client):
    return await client.get()


async def stream(items):
    for item in items:
        yield item


async def stub():
    ...


async def iterate(source):
    async for item in source:
        return item
"#,
    );
}
