mod common;

use common::example;

#[test]
fn empty_array_allocation() {
    example(
        "empty-array-allocation",
        r#"
class Arrays
{
    int[] None() => new int[0]; // want "an empty `int` array is allocated"
    int[] One() => new int[1];
}
"#,
    );
}
