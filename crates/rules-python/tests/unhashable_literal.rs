mod common;

use common::example;

#[test]
fn unhashable_literal() {
    example(
        "unhashable-literal",
        r#"
def tables(a, b):
    pairs = {[a, b]: 1}  # want "a list cannot be a dict key, so this raises `TypeError`"
    groups = {{a}, frozenset(b)}  # want "a set cannot be a set member"
    nested = {(a, b): {a: [b]}}
    built = {[x] for x in a}  # want "a list cannot be a set member"
    return pairs, groups, nested, built
"#,
    );
}
