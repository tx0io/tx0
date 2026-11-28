mod common;

use common::example;

#[test]
fn async_timeout_parameter() {
    example(
        "async-timeout-parameter",
        r#"
async def fetch(url, timeout=10):  # want "callers can bound this coroutine with a timeout scope"
    return url

def sync(url, timeout=10):
    return url
"#,
    );
}

#[test]
fn sleep_polling_in_async() {
    example(
        "sleep-polling-in-async",
        r#"
import asyncio

async def wait_ready(state):
    while not state.ready:  # want "this loop polls with `sleep`"
        await asyncio.sleep(0.1)
    while True:
        await asyncio.sleep(1)
"#,
    );
}

#[test]
fn long_sleep_instead_of_forever() {
    example(
        "long-sleep-instead-of-forever",
        r#"
import trio

async def park():
    await trio.sleep(10**9)  # want "`sleep_forever()` waits until cancelled"
    await trio.sleep(86400)  # want "`sleep_forever()`"
    await trio.sleep(5)
"#,
    );
}

#[test]
fn cancel_scope_without_await() {
    example(
        "cancel-scope-without-await",
        r#"
import asyncio
import trio

async def work(data):
    with trio.move_on_after(5):  # want "nothing in this block awaits, so the timeout cannot interrupt it"
        crunch(data)
    with trio.move_on_after(5):
        await trio.sleep(1)
    async with asyncio.timeout(1):  # want "nothing in this block awaits"
        crunch(data)
"#,
    );
}

#[test]
fn sleep_zero_checkpoint() {
    example(
        "sleep-zero-checkpoint",
        r#"
import trio
import asyncio

async def step():
    await trio.sleep(0)  # want "`trio.lowlevel.checkpoint()` yields to other tasks by name"
    await asyncio.sleep(0)
    await trio.sleep(1)
"#,
    );
}

#[test]
fn file_io_in_async() {
    example(
        "file-io-in-async",
        r#"
from pathlib import Path

async def load(path):
    with open(path) as f:  # want "this file access blocks the event loop"
        data = f.read()
    text = Path(path).read_text()  # want "this file access blocks the event loop"
    return data, text

def sync(path):
    return open(path).read()
"#,
    );
}

#[test]
fn cancellation_swallowed() {
    example(
        "cancellation-swallowed",
        r#"
import asyncio

async def run(task):
    try:
        await work()
    except asyncio.CancelledError:  # want "the cancellation is caught and not raised again"
        log("cancelled")
    try:
        await work()
    except asyncio.CancelledError:
        cleanup()
        raise
    task.cancel()
    try:
        await task
    except asyncio.CancelledError:
        pass
"#,
    );
}

#[test]
fn sync_with_async_manager() {
    example(
        "sync-with-async-manager",
        r#"
import asyncio

async def run():
    with asyncio.timeout(1):  # want "`asyncio.timeout` needs `async with`"
        await work()
    async with asyncio.timeout(1):
        await work()
    with asyncio.TaskGroup() as tg:  # want "`asyncio.TaskGroup` needs `async with`"
        tg.create_task(work())
"#,
    );
}

#[test]
fn return_contradicts_annotation() {
    example(
        "return-contradicts-annotation",
        r#"
def count(x) -> int:
    if x:
        return "0"  # want "this returns a string where the annotation promises `int`"
    return 1

def ratio() -> float:
    return 1

def nothing() -> None:
    return 3  # want "this returns a number where the annotation promises `None`"

def name() -> str:
    return None  # want "this returns `None` where the annotation promises `str`"
"#,
    );
}

#[test]
fn assignment_contradicts_annotation() {
    example(
        "assignment-contradicts-annotation",
        r#"
count: int = "0"  # want "this is a string, but the variable is annotated `int`"
ratio: float = 1
name: str = None
flag: bool = 1  # want "this is a number, but the variable is annotated `bool`"
items: list = []
"#,
    );
}

#[test]
fn bare_generic_annotation() {
    example(
        "bare-generic-annotation",
        r#"
def total(items: list) -> int:  # want "this generic annotation does not say what the collection holds"
    return {}

def good(items: list[int]) -> dict[str, int]:
    return {}

names: set = set()  # want "this generic annotation"
"#,
    );
}

#[test]
fn generic_base_class() {
    example(
        "generic-base-class",
        r#"
from typing import Generic, TypeVar

T = TypeVar("T")

class Box(Generic[T]):  # want "type parameters can be declared as `class Name[T]:`"
    pass

class New[T]:
    pass
"#,
    );
}

#[test]
fn type_alias_annotation() {
    example(
        "type-alias-annotation",
        r#"
from typing import TypeAlias

Vector: TypeAlias = list[float]  # want "the `type` statement declares this alias directly"
type Matrix = list[Vector]
"#,
    );
}

#[test]
fn old_typevar_in_alias() {
    example(
        "old-typevar-in-alias",
        r#"
from typing import TypeVar

T = TypeVar("T")

type Pair = tuple[T, T]  # want "this `TypeVar` is not a parameter of the alias"
type Good[U] = tuple[U, U]
"#,
    );
}

#[test]
fn typevar_function_signature() {
    example(
        "typevar-function-signature",
        r#"
from typing import TypeVar

T = TypeVar("T")

def first(xs: list[T]) -> T:  # want "type parameters can be declared as `def name[T](...)`"
    return xs[0]

def last[U](xs: list[U]) -> U:
    return xs[-1]
"#,
    );
}

#[test]
fn inconsistent_base_order() {
    example(
        "inconsistent-base-order",
        r#"
class Base:
    pass

class Derived(Base):
    pass

class Wrong(Base, Derived):  # want "a later base derives from this one"
    pass

class Right(Derived, Base):
    pass

class Odd(object, Base):  # want "a later base derives from this one"
    pass
"#,
    );
}

#[test]
fn dataclass_field_unannotated() {
    example(
        "dataclass-field-unannotated",
        r#"
from dataclasses import dataclass, field

@dataclass
class Order:
    items = field(default_factory=list)  # want "a dataclass field needs an annotation"
    tags: list = field(default_factory=list)
    count = 0
"#,
    );
}

#[test]
fn strftime_hour_marker_mismatch() {
    example(
        "strftime-hour-marker-mismatch",
        r#"
from datetime import datetime

def show(now):
    a = now.strftime("%I:%M")  # want "`%I` counts hours from 1 to 12, but no `%p`"
    b = now.strftime("%H:%M %p")  # want "`%H` already counts 24 hours"
    c = now.strftime("%I:%M %p")
    d = datetime.strptime("10:30", "%I:%M")  # want "`%I` counts hours"
    return a, b, c, d
"#,
    );
}

#[test]
fn pytz_timezone_used() {
    example(
        "pytz-timezone-used",
        r#"
import pytz
from zoneinfo import ZoneInfo

a = pytz.timezone("Europe/Berlin")  # want "`zoneinfo.ZoneInfo` gives this time zone"
b = ZoneInfo("Europe/Berlin")
"#,
    );
}

#[test]
fn compression_module_location() {
    example(
        "compression-module-location",
        r#"
import zlib  # want "`zlib` lives under `compression` since Python 3.14"
from lzma import compress  # want "`lzma` lives under `compression`"
from compression import gzip
import json
"#,
    );
}

#[test]
fn tstring_plus_str() {
    example(
        "tstring-plus-str",
        r#"
def greet(name):
    a = t"Hello {name}" + "!"  # want "a template and a string cannot be joined with `+`"
    b = f"Hello {name}" + "!"
    return a, b
"#,
    );
}

#[test]
fn tstring_printed_raw() {
    example(
        "tstring-printed-raw",
        r#"
def greet(name):
    print(t"Hello {name}")  # want "`print` shows the template object, not the rendered text"
    print(f"Hello {name}")
    return render(t"Hello {name}")
"#,
    );
}
