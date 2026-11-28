mod common;

use common::example;

#[test]
fn mutable_static_field() {
    example(
        "mutable-static-field",
        r#"
public class Config
{
    public static int Timeout = 30; // want "the public static field `Timeout` can be changed by any code"
    public static readonly int Retries = 3;
    public const int Port = 80;
    private static int counter;
}
"#,
    );
}
