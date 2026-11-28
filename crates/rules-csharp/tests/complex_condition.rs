mod common;

use common::example;

#[test]
fn complex_condition() {
    example(
        "complex-condition",
        r#"
class Rules
{
    bool Allowed(bool a, bool b, bool c, bool d, bool e, bool f)
    {
        var simple = a && b || c;
        return a && b || c && (d || e) && f; // want "this condition has 5 `&&` and `||` operators, more than 4"
    }
}
"#,
    );
}
