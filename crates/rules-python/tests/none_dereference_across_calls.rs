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
