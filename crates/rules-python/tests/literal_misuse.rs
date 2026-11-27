mod common;

use common::example;

#[test]
fn literal_misuse() {
    example(
        "literal-misuse",
        r#"
def table(x, items):
    rows = [
        ("a", 1)  # want "a tuple is called, which raises `TypeError`; a comma may be missing before the parentheses"
        ("b", 2),
    ]
    if x in 5:  # want "an int cannot be searched with `in`, so this raises `TypeError`"
        return rows
    if x in None:  # want "`None` cannot be searched with `in`"
        return items
    first = None[0]  # want "`None` cannot be indexed, so this raises `TypeError`"
    return first, "-".join(items), x in "abc", (lambda: 1)()
"#,
    );
}
