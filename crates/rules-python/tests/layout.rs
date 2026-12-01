mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;
use tx0_rule::testing::Setup;

/// Checks a rule on an annotated example without the variants, for rules about the
/// layout of lines, which the variants change.
fn example_as_written(name: &str, text: &str) {
    let rule = common::rule(name);
    let pack = tx0_python_rules::pack_with(Vec::new());
    tx0_rule::testing::check_example(&pack, rule.as_ref(), &text.replace("# want \"", "# // want \""));
}

#[test]
fn unlisted_star_import() {
    example(
        "unlisted-star-import",
        r#"
from os.path import *  # want "`from os.path import *` binds names the file does not list"
from os import path
"#,
    );
}

#[test]
fn duplicate_import() {
    example(
        "duplicate-import",
        r#"
import os
import sys
import os  # want "`os` is imported a second time"
from json import loads, dumps
from json import loads  # want "`loads` is imported a second time"

try:
    import simplejson as json
except ImportError:
    import json


def f():
    import os
    return os
"#,
    );
}

#[test]
fn multiple_imports_per_line() {
    example(
        "multiple-imports-per-line",
        r#"
import os, sys  # want "this statement imports several modules"
import json
from os import path, sep
"#,
    );
}

#[test]
fn late_module_import() {
    // A statement put before the imports would make every import late.
    common::example_as(
        "late-module-import",
        &Setup { path: "a.py", ..Setup::default() },
        &["declarations before"],
        r#"
"""Docstring."""
from __future__ import annotations

__all__ = ["main"]
import os
import sys

sys.path.insert(0, "lib")
import local

try:
    import fast
except ImportError:
    fast = None
import json

VALUE = 1
import late  # want "this import comes after other code"


def main():
    import inner
"#,
    );
}

#[test]
fn whitespace_at_line_end() {
    let pack = tx0_python_rules::pack_with(Vec::new());
    let rule = common::rule("whitespace-at-line-end");
    let text = "x = 1   \ny = \"\"\"text   \nmore\"\"\"\nz = 2 # note \n";
    let found: Vec<u32> =
        tx0_rule::testing::run(&pack, rule.as_ref(), text).findings.iter().map(|f| f.span.start).collect();
    assert_eq!(found, [5, 44]);
    assert_eq!(
        fixed("whitespace-at-line-end", "x = 1  \ny = 2\t\n"),
        ("x = 1\ny = 2\n".to_owned(), vec![Applicability::Unsafe, Applicability::Unsafe])
    );
}

#[test]
fn missing_final_newline() {
    example_as_written(
        "missing-final-newline",
        "x = 1\ny = 2  # want \"the file does not end with a line break\"",
    );
    example_as_written("missing-final-newline", "x = 1\n");
    assert_eq!(fixed("missing-final-newline", "x = 1"), ("x = 1\n".to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn multiple_statements_per_line() {
    example(
        "multiple-statements-per-line",
        r#"
import os; import sys  # want "this statement shares its line with another"
if os.sep: print(1)  # want "this statement shares its line with another"


class Empty: pass


def stub(): ...


for x in sys.argv:
    print(x)
"#,
    );
}

#[test]
fn tab_indentation() {
    example(
        "tab-indentation",
        "def f():\n\treturn 1  # want \"this file is indented with tabs\"\n\n\ndef g():\n\treturn 2\n",
    );
    example_as_written("tab-indentation", "def f():\n    return \"\"\"a\n\tb\"\"\"\n");
}

#[test]
fn commented_out_code() {
    example(
        "commented-out-code",
        r#"
def total(items):
    # result = sum(items)  # want "this comment holds code that does not run"
    # return result
    # The total is computed below.
    # TODO: handle negative values
    # if x is None: this is prose.
    count = len(items)
    # print(items)  # want "this comment holds code that does not run"
    return sum(i for i in items) + count  # type: ignore
"#,
    );
}

#[test]
fn repeated_string_literal() {
    example(
        "repeated-string-literal",
        r#"
def report(log):
    log("connection failed")  # want "is written 4 times in this file"
    log("connection failed")
    log("connection failed")
    log("connection failed")
    log("short")
    log("short")
    log("short")
    log("short")
    log("only three times")
    log("only three times")
    log("only three times")
"#,
    );
}

#[test]
fn global_statement() {
    example(
        "global-statement",
        r#"
counter = 0


def bump():
    global counter  # want "`global counter` lets this function rebind module state"
    counter += 1


def read():
    global counter
    return counter
"#,
    );
}

#[test]
fn method_could_be_static() {
    example(
        "method-could-be-static",
        r#"
class Parser:
    def parse(self, text):  # want "`parse` never uses its instance"
        return text.split()

    def size(self):
        return self.n

    def hook(self):
        pass

    def todo(self):
        raise NotImplementedError

    def __len__(self):
        return 0

    @property
    def name(self):
        return "p"


class Child(Base):
    def parse(self, text):
        return text
"#,
    );
}

#[test]
fn identical_functions() {
    example(
        "identical-functions",
        r#"
def load_users(db):
    rows = db.query("users")
    rows.sort()
    return rows


def load_admins(db):  # want "this function has the same body as `load_users`"
    rows = db.query("users")
    rows.sort()
    return rows


def short_a(x):
    return x


def short_b(x):
    return x
"#,
    );
}
