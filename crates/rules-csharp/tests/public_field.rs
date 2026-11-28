mod common;

use common::example;

#[test]
fn public_field() {
    example(
        "public-field",
        r#"
public class Point
{
    public int X; // want "the field `X` is public"
    public readonly int Y;
    public int Z { get; set; }
}

public struct Pair
{
    public int A;
}
"#,
    );
}
