mod common;

use common::{example, example_max};

#[test]
fn long_function() {
    example(
        "long-function",
        r"
def short(x):
    return x
",
    );
    example_max(
        "long-function",
        2,
        r#"
def grow(x):  # want "`grow` has 4 lines of code, more than the limit of 2"
    x += 1
    x += 1
    return x


def calm(x):
    return x
"#,
    );
}
