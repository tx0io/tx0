mod common;

use common::example;

#[test]
fn boolean_ternary() {
    example(
        "boolean-ternary",
        r#"
class Flags
{
    bool Run(int a)
    {
        var x = a > 1 ? true : false; // want "this is `a > 1`"
        return a == 2 ? false : true; // want "this is `!(a == 2)`"
    }
}
"#,
    );
}
