mod common;

use common::example;

#[test]
fn file_length() {
    example(
        "file-length",
        r"
x = 1
",
    );
}
