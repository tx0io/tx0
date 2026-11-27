mod common;

use common::example;

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"
def check(a, b, c):
    if a:
        if b:  # want "this `if` is the only statement of the `if` around it; the conditions can be joined with `and`"
            return 1
    if a:
        if b:
            return 2
        else:
            return 3
    if a:
        if b:
            return 4
        c()
    if (n := c()):
        if n > 1:
            return n
"#,
    );
}
