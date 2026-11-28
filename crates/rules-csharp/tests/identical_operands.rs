mod common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
class Check
{
    bool Run(int a, int b, bool done, double d)
    {
        var x = a - a; // want "both operands of `-` are `a`"
        if (done && done) // want "both operands of `&&` are `done`"
        {
            return a == a; // want "both operands of `==` are `a`"
        }
        var nan = d != d;
        return a == b || Next() == Next();
    }

    int Next() => 1;
}
"#,
    );
}
