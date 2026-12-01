//! Rules that suggest the syntax or a module of a later Python, under the oldest Python a
//! project allows.

mod common;

use tx0_python_rules::pack_with;
use tx0_rule::testing::{Setup, run_as};

/// Checks an annotated example under the oldest Python `version`, that a later Python finds
/// the same, and that the Python before it, an empty version and no project file, which
/// stand for an old Python, find nothing.
fn example_from(name: &str, version: &str, before: &str, text: &str) {
    common::example_as(name, &Setup { path: "a.py", project: Some(version), ..Setup::default() }, &[], text);
    let expected = count(name, Some(version), text);
    assert!(expected > 0, "{name} finds something under {version}");
    assert_eq!(count(name, Some("3.14"), text), expected, "{name} under 3.14");
    for older in [Some(before), Some(""), None] {
        assert_eq!(count(name, older, text), 0, "{name} under {older:?}");
    }
}

fn count(name: &str, project: Option<&str>, text: &str) -> usize {
    let rule = common::rule(name);
    let pack = pack_with(Vec::new());
    run_as(&pack, rule.as_ref(), text, &Setup { path: "a.py", project, ..Setup::default() }).findings.len()
}

#[test]
fn generic_base_class() {
    example_from(
        "generic-base-class",
        "3.12",
        "3.11",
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
    example_from(
        "type-alias-annotation",
        "3.12",
        "3.11",
        r#"
from typing import TypeAlias

Vector: TypeAlias = list[float]  # want "the `type` statement declares this alias directly"
type Matrix = list[Vector]
"#,
    );
}

#[test]
fn typevar_function_signature() {
    example_from(
        "typevar-function-signature",
        "3.12",
        "3.9",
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
fn pytz_timezone_used() {
    example_from(
        "pytz-timezone-used",
        "3.9",
        "3.8",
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
    // tornado requires 3.11 and imports `zlib`, which has no other place there.
    example_from(
        "compression-module-location",
        "3.14",
        "3.11",
        r#"
import zlib  # want "`zlib` lives under `compression` since Python 3.14"
from lzma import compress  # want "`lzma` lives under `compression`"
from compression import gzip
import json
"#,
    );
}

#[test]
fn zip_without_strict() {
    example_from(
        "zip-without-strict",
        "3.10",
        "3.9",
        r#"
def pair(names, values):
    a = list(zip(names, values))  # want "without `strict`, `zip` drops the extra items"
    b = list(zip(names, values, strict=True))
    c = list(zip(names))
    return a, b, c
"#,
    );
}

#[test]
fn legacy_union_syntax() {
    example_from(
        "legacy-union-syntax",
        "3.10",
        "3.9",
        r#"
from typing import Optional, Union


def find(name: Optional[str]) -> int | str:  # want "`Optional[X]` is written `X | None`"
    value: Union[int, None] = None  # want "`Union[X, Y]` is written `X | Y`"
    options = Optional[int]
    return value or 0


def parent(node: Optional["Leaf"], other: Union["Leaf", int]) -> Optional[list["Leaf"]]:  # want "`Optional[X]` is written `X | None`"
    return None
"#,
    );
}

#[test]
fn legacy_union_syntax_with_postponed_annotations() {
    // With postponed annotations, any Python from 3.7 on takes `X | None` in an annotation,
    // forward references included, since the annotation is never evaluated.
    let text = r#"from __future__ import annotations

from typing import Optional


def parent(
    node: Optional["Leaf"],  # want "`Optional[X]` is written `X | None`"
) -> Optional[str]:  # want "`Optional[X]` is written `X | None`"
    return None
"#;
    for version in [Some("3.7"), Some(""), None] {
        common::example_as(
            "legacy-union-syntax",
            &Setup { path: "a.py", project: version, ..Setup::default() },
            &[],
            text,
        );
    }
}

#[test]
fn legacy_typing_generic() {
    example_from(
        "legacy-typing-generic",
        "3.9",
        "3.8",
        r#"
import typing
from typing import List


def group(items: List[str]) -> dict[str, int]:  # want "`List` is a deprecated alias of `list`"
    seen: typing.Set[str] = set()  # want "`typing.Set` is a deprecated alias of `set`"
    return {}
"#,
    );
    let postponed = "from __future__ import annotations\nfrom typing import List\n\n\ndef f(x: List[str]) -> None:\n    pass\n";
    assert_eq!(count("legacy-typing-generic", Some("3.7"), postponed), 1);
    assert_eq!(count("legacy-typing-generic", None, postponed), 1);
}

/// The cases of the reports: attrs (3.9), black (3.10) and paramiko (3.9).
#[test]
fn cases_of_projects_on_older_pythons() {
    let attrs = "from typing import Generic, TypeVar\n_T = TypeVar(\"_T\")\n\nclass Attribute(Generic[_T]):\n    pass\n";
    assert_eq!(count("generic-base-class", Some("3.9"), attrs), 0);
    let black = "from typing import Optional\n\n\ndef prev_sibling(self) -> Optional[\"Leaf\"]:\n    pass\n";
    assert_eq!(count("legacy-union-syntax", Some("3.10"), black), 0, "`\"Leaf\" | None` raises TypeError");
    let paramiko = "from typing import Optional\n\n\ndef load(path: Optional[str]) -> None:\n    pass\n";
    assert_eq!(count("legacy-union-syntax", Some("3.9"), paramiko), 0);
    assert_eq!(count("legacy-union-syntax", Some("3.10"), paramiko), 1);
}
