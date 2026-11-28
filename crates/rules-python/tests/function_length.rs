mod common;

use common::example;

#[test]
fn function_length() {
    example(
        "function-length",
        r"
def short(x):
    return x
",
    );
}
