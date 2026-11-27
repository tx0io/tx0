mod common;

use common::example;

#[test]
fn incompatible_literal_operands() {
    example(
        "incompatible-literal-operands",
        r#"
def show(count):
    a = "total: " + 3  # want "`+` between a string and an int raises `TypeError`"
    b = [1, 2] + (3,)  # want "`+` between a list and a tuple raises `TypeError`"
    c = "ab" - "b"  # want "`-` between a string and a string raises `TypeError`"
    d = "ab" * 2.5  # want "`*` between a string and a float raises `TypeError`"
    e = "ab" * 3 + "c"
    f = 1 + 2.5
    g = {1} - {2}
    h = "total: " + str(count)
    return a, b, c, d, e, f, g, h
"#,
    );
}
