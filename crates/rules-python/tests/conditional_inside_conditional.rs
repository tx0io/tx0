mod common;

use common::example;

#[test]
fn conditional_inside_conditional() {
    example(
        "conditional-inside-conditional",
        r#"
def pick(a, b, x, y):
    first = a if x else b if y else None  # want "this conditional expression has another one inside it"
    second = (a if x else b) if y else None  # want "this conditional expression has another one inside it"
    third = a if x else b
    return first, second, third
"#,
    );
}
