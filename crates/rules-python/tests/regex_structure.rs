mod common;

use common::example;

#[test]
fn regex_nested_repetition() {
    example(
        "regex-nested-repetition",
        r#"
import re

a = re.compile(r"(a+)+$")  # want "a repetition inside a repetition can backtrack exponentially"
b = re.compile(r"^(\w+\s?)*$")  # want "a repetition inside a repetition"
c = re.compile(r"(\d+-)+")
d = re.compile(r"(ab)+")
"#,
    );
}

#[test]
fn regex_repeated_empty() {
    example(
        "regex-repeated-empty",
        r#"
import re

a = re.compile(r"(a*)*")  # want "a group that can match nothing is repeated without bound"
b = re.compile(r"(b?)+c")  # want "a group that can match nothing"
c = re.compile(r"(ab)*")
"#,
    );
}

#[test]
fn regex_anchor_binds_one_alternative() {
    example(
        "regex-anchor-binds-one-alternative",
        r#"
import re

a = re.match(r"^cat|dog$", s)  # want "the anchors apply only to the first and the last alternative"
b = re.match(r"^(?:cat|dog)$", s)
c = re.match(r"^cat$|^dog$", s)
"#,
    );
}

#[test]
fn regex_duplicate_alternative() {
    example(
        "regex-duplicate-alternative",
        r#"
import re

a = re.compile(r"\.(jpg|png|jpg)$")  # want "this pattern offers the same alternative twice"
b = re.compile(r"\.(jpg|png|gif)$")
"#,
    );
}

#[test]
fn regex_lazy_dot_before_char() {
    example(
        "regex-lazy-dot-before-char",
        r#"
import re

a = re.findall(r'"(.*?)"', text)  # want "a negated class up to the next character"
b = re.findall(r'"([^"]*)"', text)
"#,
    );
}

#[test]
fn regex_named_group_unused() {
    example(
        "regex-named-group-unused",
        r#"
import re

DATE = re.compile(r"(?P<year>\d{4})-(?P<month>\d{2})")  # want "the group name `year` is never used"

def month(text):
    m = DATE.match(text)
    return m.group("month") if m else None
"#,
    );
}

#[test]
fn regex_octal_escape() {
    example(
        "regex-octal-escape",
        r#"
import re

a = re.compile(r"a\012b")  # want "an octal escape looks like a back reference"
b = re.compile(r"a\nb")
"#,
    );
}

#[test]
fn regex_unmatchable_anchor() {
    example(
        "regex-unmatchable-anchor",
        r#"
import re

a = re.search(r"price$5", text)  # want "a character next to this anchor can never be matched"
b = re.search(r"price\$5", text)
c = re.search(r"a$", text)
d = re.search(r"a$\nb", text, re.M)
"#,
    );
}

#[test]
fn regex_lazy_quantifier_at_end() {
    example(
        "regex-lazy-quantifier-at-end",
        r#"
import re

a = re.match(r"id=\d+?", text)  # want "a lazy quantifier at the end of the pattern matches its minimum"
b = re.match(r"id=\d+", text)
c = re.match(r"<.+?>", text)
"#,
    );
}

#[test]
fn regex_class_shorthand() {
    example(
        "regex-class-shorthand",
        r#"
import re

a = re.compile(rb"[0-9]+")  # want "`[0-9]` can be written `\d`"
b = re.compile(r"[a-zA-Z0-9_]+", re.ASCII)  # want "`[a-zA-Z0-9_]` can be written `\w`"
c = re.compile(r"[0-7]+")
d = re.compile(r"(?a)[0-9]+")  # want "`[0-9]` can be written `\d`"
# In a str pattern without re.ASCII, `\d` also matches digits of other scripts.
e = re.compile(r"[0-9]+")
f = re.compile(r"[a-zA-Z0-9_]+", re.I)
"#,
    );
}

#[test]
fn regex_needless_group() {
    example(
        "regex-needless-group",
        r#"
import re

a = re.compile(r"(?:abc)d")  # want "a non-capturing group without quantifier or `|` changes nothing"
b = re.compile(r"(?:abc)+")
c = re.compile(r"(?:a|b)c")
"#,
    );
}

#[test]
fn regex_combining_mark_in_class() {
    example(
        "regex-combining-mark-in-class",
        "import re\n\na = re.compile(\"[e\u{301}x]\")  # want \"a combining mark in a class is matched on its own\"\nb = re.compile(\"[\u{e9}x]\")\n",
    );
}

#[test]
fn regex_hard_to_read() {
    example(
        "regex-hard-to-read",
        r#"
import re

a = re.compile(r"(a|b|c|d|e|f)(g|h|i|j|k|l)(m|n|o|p|q|r)[a-z]+[0-9]*")  # want "this pattern has 22 parts to follow, more than 20"
b = re.compile(r"(a|b)+")
"#,
    );
}
