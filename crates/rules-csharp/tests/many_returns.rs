mod common;

use common::example;

#[test]
fn many_returns() {
    example(
        "many-returns",
        r#"
class Exits
{
    int Many(int a) // want "`Many` has 6 `return` statements, more than 5"
    {
        if (a == 1) return 1;
        if (a == 2) return 2;
        if (a == 3) return 3;
        if (a == 4) return 4;
        if (a == 5) return 5;
        return 0;
    }
}
"#,
    );
}
