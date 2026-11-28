mod common;

use common::example;

#[test]
fn static_holder_class() {
    example(
        "static-holder-class",
        r#"
class Helpers // want "`Helpers` has only static members but is not static"
{
    public const int Max = 3;
    public static int Twice(int x) => x * 2;
}

static class Fine
{
    public static int Once(int x) => x;
}

class Mixed
{
    public static int A() => 1;
    public int B() => 2;
}
"#,
    );
}
