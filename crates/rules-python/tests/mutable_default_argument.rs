mod common;

use common::example;

#[test]
fn mutable_default_argument() {
    example(
        "mutable-default-argument",
        r#"
from collections import OrderedDict as dict


def add(item, items=[]):  # want "the default `[]` is made once and shared by every call that leaves out `items`"
    items.append(item)
    return items


def configure(
    options={"debug": False},  # want "leaves out `options`"
    *,
    seen=set(),  # want "leaves out `seen`"
    flags=list(),  # want "leaves out `flags`"
    squares={n * n for n in range(3)},  # want "leaves out `squares`"
):
    return options, seen, flags, squares


def count(word, counts: list[int] = []):  # want "leaves out `counts`"
    return counts


handler = lambda event, log=[]: log.append(event)  # want "leaves out `log`"


def fine(item, items=None, size=(), name="", limit=frozenset(), table=dict()):
    return item, items, size, name, limit, table
"#,
    );
}

/// `FastAPI` copies the default of an endpoint parameter for every request.
#[test]
fn mutable_default_argument_of_fastapi_endpoints() {
    example(
        "mutable-default-argument",
        r#"
from fastapi import APIRouter, FastAPI

app = FastAPI()
router = APIRouter()


@app.get("/items")
def items(tags: list[str] = []):
    return tags


@router.post("/x")
async def x(body: dict = {}):
    return body


def helper(seen=[]):  # want "leaves out `seen`"
    return seen
"#,
    );
}
