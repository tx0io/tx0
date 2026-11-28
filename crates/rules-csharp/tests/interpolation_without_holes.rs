mod common;

use common::example;

#[test]
fn interpolation_without_holes() {
    example(
        "interpolation-without-holes",
        r#"
class Messages
{
    string Done(int n) => $"Done" + $"{n} items"; // want "this interpolated string has no holes"
}
"#,
    );
}
