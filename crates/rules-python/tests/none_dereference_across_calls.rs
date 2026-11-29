mod common;

use common::example;

#[test]
fn results_of_functions_that_return_none() {
    example(
        "none-dereference-across-calls",
        r#"
import os
import re


def find(items, key):
    for item in items:
        if item.key == key:
            return item
    return None


def name_of(items, key):
    return find(items, key).name  # want "`find(...)` can return `None`"


def checked(items, key):
    found = find(items, key)
    if found is None:
        return ""
    return found.name


def truthy(items, key):
    found = find(items, key)
    if not found:
        raise KeyError(key)
    return found.name


def short(items, key):
    found = find(items, key)
    return found and found.name


def asserted(items, key):
    found = find(items, key)
    assert found
    return found.name


def version(text):
    m = re.match(r"v(\d+)", text)
    return m.group(1)  # want "`re.match(...)` can return `None`"


def version_checked(text):
    m = re.match(r"v(\d+)", text)
    return m.group(1) if m else None


def home():
    return os.environ.get("HOME").rstrip("/")  # want "`os.environ.get(...)` can return `None`"


def home_default():
    return os.environ.get("HOME", "/").rstrip("/")


def same(x):
    if x is None:
        return None
    return x.strip()


def passes_through(text):
    return same(text).upper()


def implicit(flag):
    if flag:
        return 1


def uses_implicit():
    return implicit(True).bit_length()
"#,
    );
}

#[test]
fn none_passed_to_a_parameter_that_is_used() {
    example(
        "none-dereference-across-calls",
        r#"
def length(text):
    return len(text.strip())


def caller():
    return length(None)  # want "`None` is passed to `length`"


def guarded(text):
    if text is None:
        return 0
    return len(text)


def caller_guarded():
    return guarded(None)
"#,
    );
}

#[test]
fn methods_through_self() {
    example(
        "none-dereference-across-calls",
        r#"
class Repo:
    def get(self, key):
        if key in self.items:
            return self.items[key]
        return None

    def title(self, key):
        return self.get(key).title  # want "`Repo.get(...)` can return `None`"

    def safe_title(self, key):
        item = self.get(key)
        return item.title if item is not None else ""
"#,
    );
}

#[test]
fn conditions_guards_and_patterns_that_always_match() {
    example(
        "none-dereference-across-calls",
        r#"
import re
import sys


def lookup(items, key):
    for item in items:
        if item.key == key:
            return item
    return None


def both(items, key, flag):
    found = lookup(items, key)
    if flag and found:
        return found.name
    return ""


def either(items, key):
    found = lookup(items, key)
    if not found or found.hidden:
        return ""
    return found.name


def guarded(items, key):
    try:
        return lookup(items, key).name
    except AttributeError:
        return ""


def attribute(name):
    module = sys.modules.get(name)
    if getattr(module, "__file__", None):
        return module.__file__
    return None


def indent(line):
    return re.match(r"^([ \t]*)", line).group()


def first(items):
    result = None
    for item in items:
        if result is None:
            result = item
    return result


def first_name(items):
    return first(items).name


def keyword(text, sep=None):
    return text.split(sep)


def caller(text):
    return keyword(text, sep=None)
"#,
    );
}

#[test]
fn generator_functions() {
    example(
        "none-dereference-across-calls",
        r"
class Network:
    def subnets(self):
        if self.prefix == 32:
            return
        yield self.low()
        yield self.high()

    def halves(self):
        low, high = self.subnets()
        return low.address, high.address
",
    );
}

#[test]
fn repeated_tests_filters_and_exits() {
    example(
        "none-dereference-across-calls",
        r#"
import re
import sys


def layer(key):
    if re.match(r"layers\.(\d+)", key):
        return int(re.match(r"layers\.(\d+)", key).group(1))
    return 0


def moved(key, other):
    if re.match(r"layers\.(\d+)", key):
        key = other
        return int(re.match(r"layers\.(\d+)", key).group(1))  # want "`re.match(...)` can return `None`"
    return 0


def blocks(keys):
    return max(int(m.group(1)) for k in keys if (m := re.match(r"blocks\.(\d+)", k)))


def version(text):
    major = re.search(r"^MAJOR = (\d+)", text, re.M)
    if not major:
        sys.exit("no version")
    return int(major[1])
"#,
    );
}
