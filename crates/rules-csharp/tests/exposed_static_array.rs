mod common;

use common::example;

#[test]
fn exposed_static_array() {
    example(
        "exposed-static-array",
        r#"
public class Lists
{
    public static readonly string[] Names = { "a", "b" }; // want "the elements of the public array `Names` can be changed by any code"
    private static readonly string[] Hidden = { "c" };
    public static readonly System.Collections.Generic.IReadOnlyList<string> Safe = new[] { "d" };
}
"#,
    );
}
