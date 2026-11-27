mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

fn fixes(name: &str, cases: &[(&str, &str)], applicability: Applicability) {
    for (before, after) in cases {
        let text = format!("{before}\n");
        assert_eq!(fixed(name, &text), (format!("{after}\n"), vec![applicability]), "{before}");
    }
}

#[test]
fn copying_comprehension() {
    example(
        "copying-comprehension",
        r#"
def copy(items, pairs):
    a = [x for x in items]  # want "this comprehension only copies its iterable; `list(items)` says the same"
    b = {x for x in items}  # want "`set(items)` says the same"
    c = [x for x in items if x]
    d = [x * 2 for x in items]
    e = [y for x in items for y in x]
    f = [k for k, v in pairs]
    return a, b, c, d, e, f
"#,
    );
    fixes("copying-comprehension", &[("a = [x for x in f(y)]", "a = list(f(y))")], Applicability::Unsafe);
}

#[test]
fn eager_any_all() {
    example(
        "eager-any-all",
        r#"
def check(items):
    if any([x > 0 for x in items]):  # want "`any` builds this whole list before it tests the first item"
        return all([x for x in items])  # want "`all` builds this whole list"
    return any(x > 0 for x in items) or any(items)
"#,
    );
    fixes("eager-any-all", &[("ok = all([x for x in y])", "ok = all(x for x in y)")], Applicability::Unsafe);
}

#[test]
fn empty_collection_call() {
    example(
        "empty-collection-call",
        r#"
def make():
    a = dict()  # want "`{}` makes the same empty object as `dict()`"
    b = list()  # want "`[]` makes the same empty object as `list()`"
    c = tuple(a)
    d = set()
    return a, b, c, d


def shadowed(list):
    return list()
"#,
    );
    fixes("empty-collection-call", &[("x = tuple()", "x = ()")], Applicability::Safe);
}

#[test]
fn constant_key_comprehension() {
    example(
        "constant-key-comprehension",
        r#"
def index(users):
    a = {"name": u for u in users}  # want "every item is stored under the key"
    b = {u.name: u for u in users}
    c = {1: u for u in users}  # want "every item is stored under the key `1`"
    d = {f"{u}": u for u in users}
    return a, b, c, d
"#,
    );
}

#[test]
fn repeated_prefix_test() {
    example(
        "repeated-prefix-test",
        r#"
def kind(name, other):
    if name.startswith("a") or name.startswith("b"):  # want "`startswith` is called several times on one value"
        return 1
    if name.endswith(".py") or other or name.endswith(".pyi"):  # want "`endswith` is called several times"
        return 2
    if name.startswith("a") or other.startswith("b"):
        return 3
    return name.startswith("a") and name.startswith("ab")
"#,
    );
}

#[test]
fn lambda_assignment() {
    example(
        "lambda-assignment",
        r#"
square = lambda x: x * x  # want "`square` holds a lambda; `def square(...)` gives the function its name"


def sort(items):
    key: object = lambda item: item.name  # want "`key` holds a lambda"
    handlers = {"a": lambda: 1}
    obj.callback = lambda: 2
    return sorted(items, key=lambda i: i)
"#,
    );
}

#[test]
fn exact_type_test() {
    example(
        "exact-type-test",
        r#"
def same(a, b):
    if type(a) == int:  # want "types are compared with `==`"
        return 1
    if type(a) != type(b):  # want "types are compared with `==`"
        return 2
    if type(a) is int:
        return 3
    return isinstance(a, int) or kind(a) == int
"#,
    );
}

#[test]
fn defaultdict_factory_keyword() {
    example(
        "defaultdict-factory-keyword",
        r#"
import collections
from collections import defaultdict

groups = defaultdict(default_factory=list)  # want "`default_factory=` becomes a dict entry"
counts = collections.defaultdict(default_factory=int)  # want "`default_factory=` becomes a dict entry"
fine = defaultdict(list, a=[1])
odd = defaultdict(dict, default_factory=list)
"#,
    );
}

#[test]
fn loop_yield_delegation() {
    example(
        "loop-yield-delegation",
        r#"
def walk(items):
    for item in items:  # want "this loop only yields each item; `yield from` does that directly"
        yield item
    for item in items:
        yield item * 2
    for a, b in items:
        yield a


async def stream(items):
    for item in items:
        yield item
"#,
    );
    fixes(
        "loop-yield-delegation",
        &[("def f(y):\n    for x in g(y):\n        yield x", "def f(y):\n    yield from g(y)")],
        Applicability::Unsafe,
    );
}

#[test]
fn negated_comparison() {
    example(
        "negated-comparison",
        r#"
def check(a, b, items):
    if not a == b:  # want "`not` negates a comparison; `!=` tests the opposite directly"
        return 1
    if not (a in items):  # want "`not in` tests the opposite directly"
        return 2
    if not a is None:  # want "`is not` tests the opposite directly"
        return 3
    return not a < b or not a == b == 1 or a not in items
"#,
    );
    fixes(
        "negated-comparison",
        &[("x = not a in b", "x = a not in b"), ("x = not a is not b", "x = a is b")],
        Applicability::Safe,
    );
    fixes("negated-comparison", &[("x = not a == b", "x = a != b")], Applicability::Unsafe);
}

#[test]
fn parenthesized_condition() {
    example(
        "parenthesized-condition",
        r#"
def check(a, b):
    if (a > b):  # want "the parentheses around this condition do nothing"
        return (a)  # want "the parentheses around the value of `return` do nothing"
    while (a):  # want "the parentheses around this condition do nothing"
        a -= 1
    if (a and
            b):
        pass
    if(a):
        pass
    return (a, b)
"#,
    );
    fixes(
        "parenthesized-condition",
        &[("if (a == b):\n    pass", "if a == b:\n    pass")],
        Applicability::Safe,
    );
}

#[test]
fn bool_literal_comparison() {
    example(
        "bool-literal-comparison",
        r#"
def check(done, flag):
    if done == True:  # want "comparing with `True` restates the truth test"
        return 1
    if flag != False:  # want "comparing with `False` restates the truth test"
        return 2
    return done is True or done == 1
"#,
    );
}

#[test]
fn if_return_bool() {
    example(
        "if-return-bool",
        r#"
def positive(x):
    if x > 0:  # want "this `if` returns `True` or `False`"
        return True
    else:
        return False


def odd(x):
    if x % 2:
        return True
    elif x < 0:
        return False
    else:
        return True


def same(x):
    if x:
        return True
    else:
        return True
"#,
    );
}
