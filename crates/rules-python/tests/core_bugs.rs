mod common;

use common::example;
use tx0_python_rules::pack_with;
use tx0_rule::testing::check_example;

/// Checks a rule whose findings depend on comments, which the variants of `example` add.
fn exact(name: &str, text: &str) {
    let text = text.replace("# want \"", "# // want \"");
    check_example(&pack_with(Vec::new()), common::rule(name).as_ref(), &text);
}

#[test]
fn repeated_unary_sign() {
    example(
        "repeated-unary-sign",
        r#"
def bump(count, other):
    ++count  # want "`++` is two unary plus signs, not an increment"
    x = --other  # want "`--` is two minus signs"
    y = - -other
    z = -other
    return count, x, y, z
"#,
    );
}

#[test]
fn float_literal_equality() {
    example(
        "float-literal-equality",
        r#"
def check(total, ratio):
    if total == 0.3:  # want "this float literal is rarely matched exactly"
        return 1
    if ratio != 0.1:  # want "this float literal is rarely matched exactly"
        return 2
    if ratio == 0.5 or total == 2.0 or total == 0.25:
        return 3
    return total < 0.3
"#,
    );
}

#[test]
fn parameter_overwritten() {
    example(
        "parameter-overwritten",
        r#"
def load(path, mode):
    path = "/etc/config"  # want "the parameter is assigned before it is read"
    return open(path, mode)

def normalize(items, key=None):
    items = list(items)
    key = key or str
    return sorted(items, key=key)

def later(value):
    print(value)
    value = 3
    return value
"#,
    );
}

#[test]
fn repeated_branch_body() {
    example(
        "repeated-branch-body",
        r#"
def kind(x):
    if x == 1:
        log("one")
        return "small"
    elif x == 2:
        log("two")
        return "medium"
    elif x == 3:
        log("one")  # want "this branch does the same as an earlier one"
        return "small"
    else:
        return "large"

def simple(x):
    if x == 1:
        pass
    elif x == 2:
        return None
    elif x == 3:
        pass
"#,
    );
}

#[test]
fn unconditional_recursion() {
    example(
        "unconditional-recursion",
        r#"
def forever(n):
    return forever(n - 1)  # want "this call recurses every time"

def fine(n):
    if n == 0:
        return 0
    return fine(n - 1)

class Box:
    @property
    def size(self):
        return self.size  # want "this call recurses every time"

    def area(self):
        total = self.area()  # want "this call recurses every time"
        return total

    def pick(self, a):
        return a and self.pick(a - 1)
"#,
    );
}

#[test]
fn same_literal_every_return() {
    example(
        "same-literal-every-return",
        r#"
def check(x):  # want "every `return` of this function gives the same value"
    if x > 1:
        return True
    if x < 0:
        return True
    return True

def varies(x):
    if x > 1:
        return 1
    if x < 0:
        return 2
    return 1

def nothing(x):
    if x:
        return None
    if not x:
        return None
    return None
"#,
    );
}

#[test]
fn none_result_used() {
    example(
        "none-result-used",
        r#"
def log(message):
    print(message)

def compute(x):
    return x * 2

def stub():
    pass

result = log("hello")  # want "this function never returns a value"
value = compute(3)
log("plain")
other = stub()
if log("x"):  # want "this function never returns a value"
    pass
"#,
    );
}

#[test]
fn iterating_non_iterable() {
    example(
        "iterating-non-iterable",
        r#"
def run():
    for i in 10:  # want "a number cannot be iterated"
        print(i)
    a, b = None  # want "`None` cannot be iterated"
    xs = [x for x in True]  # want "a boolean cannot be iterated"
    for i in range(10):
        print(i)
    c, d = 1, 2
    return a, b, xs, c, d
"#,
    );
}

#[test]
fn dead_private_class() {
    example(
        "dead-private-class",
        r#"
class _Helper:  # want "nothing in this file uses this private class"
    pass

class _Used:
    pass

class Public:
    pass

def make():
    return _Used()
"#,
    );
}

#[test]
fn overwritten_item() {
    example(
        "overwritten-item",
        r#"
def fill(config, obj):
    config["mode"] = "fast"
    config["mode"] = "slow"  # want "this overwrites the value the previous statement just assigned"
    obj.size = 1
    obj.size = obj.size + 1
    config["a"] = 1
    config["b"] = 2
"#,
    );
}

#[test]
fn unused_local_definition() {
    example(
        "unused-local-definition",
        r#"
def outer(x):
    def helper(y):  # want "this local definition is never used"
        return y

    def used(y):
        return y + 1

    @register
    def hook():
        pass

    return used(x)
"#,
    );
}

#[test]
fn standalone_assignment_expression() {
    example(
        "standalone-assignment-expression",
        r#"
def run(data):
    (n := len(data))  # want "a statement-level `:=` is an ordinary assignment"
    if (m := len(data)) > 3:
        return m
    return n
"#,
    );
}

#[test]
fn exit_reraises_exception() {
    example(
        "exit-reraises-exception",
        r#"
class Resource:
    def __exit__(self, exc_type, exc_value, traceback):
        self.close()
        if exc_value is not None:
            raise exc_value  # want "returning a false value lets the exception propagate"
        return False

class Other:
    def __exit__(self, *args):
        raise RuntimeError("closing failed")
"#,
    );
}

#[test]
fn bare_raise_outside_handler() {
    example(
        "bare-raise-outside-handler",
        r#"
def check(x):
    if x:
        raise  # want "this bare `raise` works only while an exception is being handled"
    try:
        run()
    except ValueError:
        raise

raise  # want "there is no exception to raise again outside an `except` block"
"#,
    );
}

#[test]
fn items_part_unused() {
    example(
        "items-part-unused",
        r#"
def show(d):
    for k, v in d.items():  # want "the values are never used; iterate the dict itself"
        print(k)
    for k, v in d.items():  # want "the keys are never used; iterate `.values()`"
        print(v)
    for k, v in d.items():
        print(k, v)
    for _, v in d.items():
        print(v)
"#,
    );
}

#[test]
fn single_task_group() {
    example(
        "single-task-group",
        r#"
import asyncio

async def main():
    async with asyncio.TaskGroup() as tg:  # want "a group that starts one task is the same as awaiting it"
        tg.create_task(work())
    async with asyncio.TaskGroup() as tg:
        tg.create_task(work())
        tg.create_task(work())
"#,
    );
}

#[test]
fn jump_out_of_task_group() {
    example(
        "jump-out-of-task-group",
        r#"
import asyncio

async def main(items):
    async with asyncio.TaskGroup() as tg:
        for item in items:
            if item is None:
                return  # want "leaving the task group still waits for all of its tasks"
            if item == 0:
                break
            tg.create_task(work(item))
    for item in items:
        async with asyncio.TaskGroup() as tg:
            tg.create_task(work(item))
            continue  # want "leaving the task group still waits"
"#,
    );
}

#[test]
fn returned_tuple_lengths_differ() {
    example(
        "returned-tuple-lengths-differ",
        r#"
def split(x):
    if x:
        return 1, 2
    return 1, 2, 3  # want "this returns 3 items where another `return` gives 2"

def same(x):
    if x:
        return 1, 2
    return 3, 4
"#,
    );
}

#[test]
fn special_method_wrong_literal() {
    example(
        "special-method-wrong-literal",
        r#"
class Thing:
    def __bool__(self):
        return 1  # want "`__bool__` must return bool, not this int"

    def __len__(self):
        if self.empty:
            return -1  # want "`__len__` must return int, not this negative int"
        return "3"  # want "`__len__` must return int, not this str"

    def __str__(self):
        return None  # want "`__str__` must return str, not this None"

    def __repr__(self):
        return "Thing()"

    def __hash__(self):
        return -1
"#,
    );
}

#[test]
fn first_parameter_name() {
    example(
        "first-parameter-name",
        r#"
class Shape:
    def area(this):  # want "the first parameter is conventionally named `self`"
        return 0

    @classmethod
    def make(klass):  # want "the first parameter is conventionally named `cls`"
        return klass()

    @staticmethod
    def helper(x):
        return x

    def ok(self):
        return 1

class Meta(type):
    def __call__(mcs, *args):
        return super().__call__(*args)
"#,
    );
}

#[test]
fn sentinel_compared_by_value() {
    example(
        "sentinel-compared-by-value",
        r#"
_MISSING = object()

def get(d, key, default=_MISSING):
    value = d.get(key, _MISSING)
    if value == _MISSING:  # want "a sentinel object is compared with `==`"
        return default
    if value is _MISSING:
        return None
    return value
"#,
    );
}

#[test]
fn reversed_unordered() {
    example(
        "reversed-unordered",
        r#"
def run(xs):
    a = reversed({1, 2, 3})  # want "this has no order, and `reversed` raises `TypeError` on it"
    b = reversed(x for x in xs)  # want "this has no order"
    c = reversed(set(xs))  # want "this has no order"
    d = reversed([1, 2, 3])
    e = reversed(sorted(xs))
    return a, b, c, d, e
"#,
    );
}

#[test]
fn empty_block() {
    exact(
        "empty-block",
        r#"
def run(x):
    if x:  # want "this block does nothing and says not why"
        pass
    for i in x:
        # nothing to do yet
        pass
    while x:  # want "this block does nothing"
        pass
    try:
        run(x)
    except ValueError:
        pass
"#,
    );
}

#[test]
fn empty_function() {
    exact(
        "empty-function",
        r#"
from abc import abstractmethod

def todo():  # want "this function does nothing and says not why"
    pass

def documented():
    """Does nothing on purpose."""

def commented():
    # a hook for subclasses
    pass

class Base:
    @abstractmethod
    def run(self):
        pass
"#,
    );
}

#[test]
fn unused_parameter() {
    example(
        "unused-parameter",
        r#"
def area(width, height, unit):  # want "this parameter is never used"
    return width * height

def handler(_event, context):
    return context

def stub(x):
    raise NotImplementedError

class Shape:
    def area(self, scale):
        return 1
"#,
    );
}

#[test]
fn statement_without_effect() {
    example(
        "statement-without-effect",
        r#"
def run(x, total):
    x == 1  # want "this comparison is computed and thrown away"
    total + 1  # want "this arithmetic is computed and thrown away"
    42  # want "this number is computed and thrown away"
    x and run(x, total)
    "docstring-like"
    ...
    x
    f(x) == 1
"#,
    );
}

#[test]
fn with_inside_with() {
    example(
        "with-inside-with",
        r#"
def copy(a, b):
    with open(a) as src:  # want "this `with` holds only another `with`"
        with open(b, "w") as dst:
            dst.write(src.read())
    with open(a) as src:
        data = src.read()
        with open(b, "w") as dst:
            dst.write(data)
"#,
    );
}
