mod common;

use common::example;

#[test]
fn invalid_regex() {
    example(
        "invalid-regex",
        r#"
import re


def parse(text, flags):
    a = re.compile(r"(\d+")  # want "`re` refuses this pattern: a `(` is never closed"
    b = re.search(r"[z-a]", text)  # want "`re` refuses this pattern: the range `z-a` runs backwards"
    c = re.match(r"*start", text)  # want "`*` has nothing to repeat"
    d = re.sub(r"(\w+)", r"\2", text)  # want "`re` refuses this replacement: `\2` refers to group 2"
    e = re.sub(r"(?P<word>\w+)", r"\g<other>", text)  # want "`\g<other>` refers to a group that the pattern does not have"
    f = re.compile(r"\q")  # want "`\q` is not an escape that `re` knows"
    g = re.compile(r"(?P<n>a)(?P<n>b)")  # want "the group name `n` is defined twice"
    h = re.compile(r"(?x) ( a b")
    i = re.compile(r"(a", flags)
    j = re.sub(r"(\w+) (\w+)", r"\2 \1", text)
    k = re.compile(r"[\w.-]+@[\w-]+\.\w{2,}", re.IGNORECASE)
    return a, b, c, d, e, f, g, h, i, j, k
"#,
    );
}
