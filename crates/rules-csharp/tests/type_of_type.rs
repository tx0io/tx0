mod common;

use common::example;

#[test]
fn type_of_type() {
    example(
        "type-of-type",
        r#"
class Types
{
    bool Is(object value)
    {
        return value.GetType() == typeof(string).GetType(); // want "`typeof(string).GetType()` is the type of type objects, not `typeof(string)`"
    }
}
"#,
    );
}
