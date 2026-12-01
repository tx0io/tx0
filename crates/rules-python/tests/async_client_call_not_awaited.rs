mod common;

use common::example;

#[test]
fn async_client_call_not_awaited() {
    example(
        "async-client-call-not-awaited",
        r#"
import httpx
from sqlalchemy.ext.asyncio import AsyncSession, create_async_engine


async def save(session: AsyncSession, order):
    session.add(order)
    session.commit()  # want "`session.commit(...)` is a coroutine that is never awaited, so it never runs"
    await session.commit()


async def fetch(url):
    async with httpx.AsyncClient() as client:
        client.get(url)  # want "`client.get(...)` is a coroutine that is never awaited"
        response = await client.get(url)
    engine = create_async_engine("sqlite+aiosqlite://")
    engine.dispose()  # want "`engine.dispose(...)` is a coroutine that is never awaited"
    return response


def sync_code(session: AsyncSession):
    session.commit()


async def plain(client: httpx.Client, url):
    client.get(url)
"#,
    );
}
