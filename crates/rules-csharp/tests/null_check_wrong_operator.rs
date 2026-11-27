mod common;

use common::example;

#[test]
fn null_check_wrong_operator() {
    example(
        "null-check-wrong-operator",
        r#"
class Guards
{
    bool Check(string text, int[] items)
    {
        if (text == null && text.Length > 0) // want "`text` is used here where it is null"
        {
            return true;
        }
        if (items != null || items[0] > 1) // want "`items` is used here where it is null"
        {
            return false;
        }
        return text != null && text.Length > 0 || text == null || text.Length == 0;
    }
}
"#,
    );
}
