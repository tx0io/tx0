mod common;

use common::example;

#[test]
fn unparsable_number_literal() {
    example(
        "unparsable-number-literal",
        r#"
def parse(text):
    a = int("1.5")  # want "as a number, so this raises `ValueError`"
    b = float("1,5")  # want "`float` cannot read"
    c = int("0x1f")  # want "`int` cannot read"
    d = int("0x1f", 16)
    e = int(" 42 ")
    f = float("inf")
    g = float("1e-3")
    h = int(text)
    return a, b, c, d, e, f, g, h
"#,
    );
}
