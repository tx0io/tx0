mod common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
class Route
{
    int Pick(int code)
    {
        if (code == 1)
        {
            return 10;
        }
        else if (code == 2)
        {
            return 20;
        }
        else if (code == 1) // want "the condition `code == 1` was already tested above"
        {
            return 30;
        }
        return 0;
    }
}
"#,
    );
}
