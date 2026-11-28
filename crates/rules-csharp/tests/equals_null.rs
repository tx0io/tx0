mod common;

use common::example;

#[test]
fn equals_null() {
    example(
        "equals-null",
        r#"
class Nulls
{
    bool Check(string text, object other)
    {
        if (text.Equals(null)) // want "`text.Equals(null)` is false or throws, and never tells whether the value is null"
        {
            return true;
        }
        return Equals(other, null) || object.Equals(text, null) || text.Equals(other);
    }
}
"#,
    );
}
