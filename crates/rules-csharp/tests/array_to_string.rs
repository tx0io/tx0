mod common;

use common::example;

#[test]
fn array_to_string() {
    example(
        "array-to-string",
        r#"
class Print
{
    string Show(int[] values, string name)
    {
        var a = values.ToString(); // want "`values` is an array; `ToString()` gives its type name"
        return a + string.Join(", ", values) + name.ToString();
    }
}
"#,
    );
}
