mod common;

use common::example;

#[test]
fn class_name_comparison() {
    example(
        "class-name-comparison",
        r#"
class Dispatch
{
    bool IsOrder(object value)
    {
        return value.GetType().Name == "Order" || value is Dispatch; // want "a type is tested by its name"
    }
}
"#,
    );
}
