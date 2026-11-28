mod common;

use common::example;

#[test]
fn doubled_unary() {
    example(
        "doubled-unary",
        r#"
class Flags
{
    bool Run(bool done, int mask)
    {
        var a = !!done; // want "`!!done` applies the same operator twice, which undoes itself"
        var b = ~~mask; // want "`~~mask` applies the same operator twice, which undoes itself"
        var c = -(-mask);
        return !done && a;
    }
}
"#,
    );
}
