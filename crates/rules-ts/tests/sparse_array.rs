mod common;

use common::example;

#[test]
fn sparse_array() {
    example(
        "sparse-array",
        r#"
const colors = ["red", , "blue"]; // want "this array has a hole between two elements"
const values = [, null, undefined];
const runs = [1, , , 2];
const trailing = [1, 2,];
let first, third;
[first, , third] = colors;
"#,
    );
}
