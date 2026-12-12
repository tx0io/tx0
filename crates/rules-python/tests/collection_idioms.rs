mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn slice_prefix_comparison() {
    example(
        "slice-prefix-comparison",
        r#"
def kind(name, path):
    if name[:4] == "test":  # want "`startswith` tests this without counting characters"
        return 1
    if path[-3:] != ".py":  # want "`endswith` tests this"
        return 2
    if name[:3] == "test":
        return 3
    return name[1:4] == "est"
"#,
    );
}

#[test]
fn literal_wrapped_in_constructor() {
    example(
        "literal-wrapped-in-constructor",
        r#"
def build(xs):
    a = list([1, 2])  # want "`list(...)` copies a collection that a display could build directly"
    b = set([x for x in xs])  # want "`set(...)` copies"
    c = dict({"a": 1})  # want "`dict(...)` copies"
    d = list(xs)
    e = tuple(xs)
    f = list({1, 2})
    return a, b, c, d, e, f
"#,
    );
}

#[test]
fn constructor_around_generator() {
    example(
        "constructor-around-generator",
        r#"
def build(xs):
    a = list(x * 2 for x in xs)  # want "`list` of a generator is a comprehension written the long way"
    b = set(str(x) for x in xs)  # want "`set` of a generator"
    c = tuple(x for x in xs)
    d = sum(x for x in xs)
    return a, b, c, d
"#,
    );
}

#[test]
fn map_with_lambda() {
    example(
        "map-with-lambda",
        r#"
def build(xs):
    a = list(map(lambda x: x + 1, xs))  # want "`map` with a lambda reads better as a comprehension"
    b = list(filter(lambda x: x > 0, xs))  # want "`filter` with a lambda"
    c = list(map(str, xs))
    return a, b, c
"#,
    );
}

#[test]
fn redundant_nested_conversion() {
    example(
        "redundant-nested-conversion",
        r#"
def build(xs):
    a = list(sorted(xs))  # want "`sorted` inside `list` makes a collection that is thrown away"
    b = set(list(xs))  # want "`list` inside `set`"
    c = sorted(list(xs))  # want "`list` inside `sorted`"
    d = list(set(xs))
    e = sorted(xs)
    return a, b, c, d, e
"#,
    );
}

#[test]
fn reversed_sorted() {
    example(
        "reversed-sorted",
        r#"
def order(xs):
    a = reversed(sorted(xs))  # want "`sorted(..., reverse=True)` gives this order directly"
    b = sorted(xs, reverse=True)
    c = reversed(xs)
    return a, b, c
"#,
    );
}

#[test]
fn order_discarded() {
    example(
        "order-discarded",
        r#"
def order(xs):
    a = set(sorted(xs))  # want "`set` ignores the order that `sorted` produces"
    b = sorted(reversed(xs))  # want "`sorted` ignores the order that `reversed` produces"
    c = set(reversed(xs))  # want "`set` ignores the order"
    d = list(sorted(xs))
    return a, b, c, d
"#,
    );
}

#[test]
fn key_loop_lookup() {
    example(
        "key-loop-lookup",
        r#"
def show(d):
    for k in d:
        print(k, d[k])  # want "each value is looked up again"
    for k in d:
        d[k] = 0
    for k in d:
        print(k)
"#,
    );
}

#[test]
fn constant_dict_comprehension() {
    example(
        "constant-dict-comprehension",
        r#"
def init(keys):
    a = {k: 0 for k in keys}  # want "every key gets the same value; `dict.fromkeys` builds this"
    b = {k: [] for k in keys}
    c = {k: 0 for k in keys if k}
    d = {k: k for k in keys}
    return a, b, c, d
"#,
    );
}

#[test]
fn check_before_remove() {
    example(
        "check-before-remove",
        r#"
def drop(x, items):
    seen = set()
    if x in seen:  # want "`discard` removes the value if it is there, in one lookup"
        seen.remove(x)
    if x in items:
        items.remove(x)
    return seen
"#,
    );
}

#[test]
fn loop_copies_items() {
    example(
        "loop-copies-items",
        r#"
def copy(xs, out, seen):
    for x in xs:
        out.append(x)  # want "one `extend` call does what this loop does item by item"
    for x in xs:
        seen.add(x)  # want "one `update` call does what this loop does"
    for x in xs:
        out.append(x * 2)
"#,
    );
}

#[test]
fn consecutive_set_adds() {
    example(
        "consecutive-set-adds",
        r#"
def fill(s):
    s.add(1)  # want "3 `add` calls in a row can be one `update`"
    s.add(2)
    s.add(3)
    t = set()
    t.add(1)
    t.add(2)
"#,
    );
}

#[test]
fn enumerate_index_lookup() {
    example(
        "enumerate-index-lookup",
        r#"
def show(xs):
    for i, x in enumerate(xs):
        print(i, xs[i])  # want "the loop already gives this item"
    for i, x in enumerate(xs):
        xs[i] = x * 2
"#,
    );
}

#[test]
fn groupby_group_stored() {
    example(
        "groupby-group-stored",
        r#"
import itertools

def groups(items):
    out = []
    by_key = {}
    for key, group in itertools.groupby(items):
        out.append(group)  # want "this group is empty once the loop moves on"
        by_key[key] = group  # want "this group is empty once the loop moves on"
        kept = list(group)
    return out, by_key, kept
"#,
    );
}

#[test]
fn keys_call_in_loop() {
    example(
        "keys-call-in-loop",
        r#"
def show(d):
    for k in d.keys():  # want "iterating the dict itself gives the same keys"
        print(k)
    names = [k for k in d.keys()]  # want "iterating the dict itself"
    for k in d:
        print(k)
    return names
"#,
    );
}

#[test]
fn range_len_loop() {
    example(
        "range-len-loop",
        r#"
def show(xs):
    for i in range(len(xs)):  # want "the index only reads items; iterate the sequence directly"
        print(xs[i])
    for i in range(len(xs)):
        print(i, xs[i])
"#,
    );
}

#[test]
fn isinstance_calls_mergeable() {
    example(
        "isinstance-calls-mergeable",
        r#"
def number(x, y):
    a = isinstance(x, int) or isinstance(x, float)  # want "one `isinstance` with a tuple of types tests the same"
    b = isinstance(x, int) or isinstance(y, int)
    return a, b
"#,
    );
}

#[test]
fn get_with_none_default() {
    example(
        "get-with-none-default",
        r#"
def lookup(d, key):
    a = d.get(key, None)  # want "`None` is already the default of `get`"
    b = d.get(key)
    c = d.get(key, 0)
    return a, b, c
"#,
    );
    assert_eq!(
        fixed("get-with-none-default", "d = {}\nx = d.get(k, None)\n"),
        ("d = {}\nx = d.get(k)\n".to_owned(), vec![Applicability::Safe])
    );
    for typed in [
        "def f(d: dict):\n    return d.get(k, None)\n",
        "def f(d: dict[str, int]):\n    return d.get(k, None)\n",
        "import typing\ndef f(d: typing.Mapping[str, int]):\n    return d.get(k, None)\n",
        "def f(**kw):\n    return kw.get(k, None)\n",
        "import os\nx = os.environ.get(k, None)\n",
        "x = dict(a=1).get(k, None)\n",
    ] {
        assert_eq!(fixed("get-with-none-default", typed).1, vec![Applicability::Safe], "{typed}");
    }
}

#[test]
fn get_with_none_default_has_no_fix_for_other_receivers() {
    // A class of the project may define a `get` whose default is required.
    for other in [
        "class Cfg:\n    def get(self, key, default):\n        return getattr(self, key, default)\n\n    def number(self):\n        return self.get(\"number\", None)\n",
        "def f(store: Store):\n    return store.get(k, None)\n",
        "def f(cache):\n    return cache.get(k, None)\n",
        "x = d.get(k, None)\n",
    ] {
        let rule = common::rule("get-with-none-default");
        let report = tx0_rule::testing::run(&tx0_python_rules::pack_with(Vec::new()), rule.as_ref(), other);
        assert_eq!(report.findings.len(), 1, "{other}");
        assert!(report.findings[0].fix.is_none(), "{other}");
    }
}

#[test]
fn else_after_return() {
    example(
        "else-after-return",
        r#"
def sign(x):
    if x < 0:
        return -1
    else:  # want "the `if` branch leaves the function, so this `else` can go"
        return 1

def other(x):
    if x < 0:
        y = -1
    else:
        y = 1
    return y
"#,
    );
}

#[test]
fn mergeable_comparison_chain() {
    example(
        "mergeable-comparison-chain",
        r#"
def inside(low, x, high):
    a = low <= x and x < high  # want "the shared operand can be written once in a chained comparison"
    b = low <= x and high > x
    return a, b
"#,
    );
}

#[test]
fn equality_chain_to_membership() {
    example(
        "equality-chain-to-membership",
        r#"
def small(x, y):
    a = x == 1 or x == 2 or x == 3  # want "a membership test with `in` compares with all these values at once"
    b = x == 1 or y == 2
    c = x == "a" or x == "b"  # want "a membership test"
    return a, b, c
"#,
    );
}

#[test]
fn readlines_in_loop() {
    example(
        "readlines-in-loop",
        r#"
def count(f):
    n = 0
    for line in f.readlines():  # want "iterating the file reads one line at a time"
        n += 1
    for line in f:
        n += 1
    return n
"#,
    );
}

#[test]
fn redundant_return_none() {
    example(
        "redundant-return-none",
        r#"
def log(x):
    print(x)
    return None  # want "falling off the end returns `None` already"

def find(xs):
    for x in xs:
        if x:
            return x
    return None
"#,
    );
}

#[test]
fn swap_through_temporary() {
    example(
        "swap-through-temporary",
        r#"
def swap(a, b):
    tmp = a  # want "these three statements swap two values"
    a = b
    b = tmp
    return a, b
"#,
    );
}

#[test]
fn conditional_max_min() {
    example(
        "conditional-max-min",
        r#"
def best(xs):
    top = 0
    for x in xs:
        if x > top:  # want "this `if` keeps the larger or smaller value"
            top = x
        if x > 10:
            top = 10
    return top
"#,
    );
}
