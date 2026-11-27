mod common;

use common::example;

#[test]
fn regex_empty_group() {
    example(
        "regex-empty-group",
        r#"
import re

a = re.compile(r"ab()c")  # want "this pattern contains an empty group"
b = re.search("x(?:)y", text)  # want "this pattern contains an empty group"
c = re.compile(r"a(b)c")
d = other.compile("()")
"#,
    );
}

#[test]
fn regex_empty_alternative() {
    example(
        "regex-empty-alternative",
        r#"
import re
from re import match

a = re.compile("cat||dog")  # want "this pattern has an empty alternative"
b = match("yes|", text)  # want "this pattern has an empty alternative"
e = match("(yes|)", text)
c = re.compile("|start")  # want "this pattern has an empty alternative"
d = re.compile("(yes|no)?")
"#,
    );
}

#[test]
fn regex_duplicate_class_member() {
    example(
        "regex-duplicate-class-member",
        r#"
import re

a = re.compile(r"[a-z_a]+")  # want "the character `a` appears twice in a character class"
b = re.compile(r"[0-9.,.]")  # want "the character `.` appears twice"
c = re.compile(r"[a-zA-Z0-9_\-]")
d = re.compile(r"[\d\s]")
"#,
    );
}

#[test]
fn regex_case_range_gap() {
    example(
        "regex-case-range-gap",
        r#"
import re

a = re.compile(r"[A-z]+")  # want "the range `A-z` also matches"
b = re.compile(r"[A-Za-z]+")
"#,
    );
}

#[test]
fn regex_single_char_class() {
    example(
        "regex-single-char-class",
        r#"
import re

a = re.compile(r"colo[u]r")  # want "`[u]` matches the same as `u`"
b = re.compile(r"a[.]b[^x][\d]")
"#,
    );
}

#[test]
fn regex_verbose_quantifier() {
    example(
        "regex-verbose-quantifier",
        r#"
import re

a = re.compile(r"ab{1}c")  # want "the quantifier `{1}` does nothing"
b = re.compile(r"ab{0,}c")  # want "the quantifier `{0,}` is `*` written out"
c = re.compile(r"ab{2,3}c{2}")
"#,
    );
}

#[test]
fn regex_repeated_spaces() {
    example(
        "regex-repeated-spaces",
        r#"
import re

a = re.compile("name:   value")  # want "this pattern has 3 spaces in a row"
b = re.compile("name: value")
c = re.compile("name:   value", re.VERBOSE)
d = re.compile("(?x) name:   value")
"#,
    );
}

#[test]
fn regex_char_alternation() {
    example(
        "regex-char-alternation",
        r#"
import re

a = re.compile(r"(a|b|c)d")  # want "this group chooses between single characters"
b = re.compile(r"(ab|c)d")
c = re.compile(r"(\d|x)")
"#,
    );
}

#[test]
fn regex_plain_substitution() {
    example(
        "regex-plain-substitution",
        r#"
import re

a = re.sub("-", "_", name)  # want "this pattern has no special characters; `str.replace` does the same"
b = re.sub(r"\s+", " ", name)
c = re.sub("-", r"\1", name)
d = re.sub("-", "_", name, count=1)
"#,
    );
}
