mod common;

use common::example;

#[test]
fn boolean_complexity() {
    example(
        "boolean-complexity",
        r#"
def allowed(a, b, c, d, e, f):
    if a and b or c and d or not (e and f):  # want "this expression has 5 `and` and `or` operators, more than the limit of 4"
        return True
    return a and b and c or d
"#,
    );
}
