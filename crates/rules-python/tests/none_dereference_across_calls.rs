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

/// Each call that may return `None` doubles the paths kept apart within a block; a block
/// of many such calls, as generated scripts have, stays within a budget of paths and comes
/// back at once instead of needing two to the power of their number.
#[test]
fn many_calls_that_may_return_none_in_one_block() {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};
    use tx0_config::Effective;
    let mut text =
        String::from("import os\n\n\ndef settings():\n    home = os.getenv('HOME')\n    home.strip()\n");
    for i in 0..64 {
        let _ = writeln!(text, "    v{i} = os.getenv('K{i}')");
    }
    text.push_str("    return v0\n");
    let rule = common::rule("none-dereference-across-calls");
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: info.level,
        params: std::collections::BTreeMap::default(),
        because: Vec::new(),
    };
    let pack = tx0_python_rules::pack_with(Vec::new());
    let started = Instant::now();
    let analysis = tx0_rule::analyze(&pack, &[(rule.as_ref(), &effective)], "a.py", &text);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    assert_eq!(analysis.findings.len(), 1, "{:?}", analysis.findings);
}

/// Nested classes of the same name, as `class Input(Input)` in each of many classes, all
/// count as bases where the name is written; the subclasses of a class are found once,
/// breadth first, instead of along every path of bases, whose number grows as the number of
/// such classes to the power of the depth.
#[test]
fn many_nested_classes_of_one_name() {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};
    use tx0_config::Effective;
    let mut text = String::from(
        "class Base:\n    def get(self):\n        return None\n\n    def use(self):\n        return self.get().name\n\n\nclass Input:\n    pass\n",
    );
    for i in 0..40 {
        let _ = write!(text, "\n\nclass Node{i}(Base):\n    class Input(Input):\n        pass\n");
    }
    let rule = common::rule("none-dereference-across-calls");
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: info.level,
        params: std::collections::BTreeMap::default(),
        because: Vec::new(),
    };
    let pack = tx0_python_rules::pack_with(Vec::new());
    let started = Instant::now();
    let analysis = tx0_rule::analyze(&pack, &[(rule.as_ref(), &effective)], "a.py", &text);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    assert_eq!(analysis.findings.len(), 1, "{:?}", analysis.findings);
}
