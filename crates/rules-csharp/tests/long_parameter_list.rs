mod common;

use common::example;

#[test]
fn long_parameter_list() {
    example(
        "long-parameter-list",
        r#"
class Orders
{
    void Place(int a, int b, int c, int d, int e, int f, int g, int h) { } // want "`Place` has 8 parameters, more than 7"
    void Small(int a, int b) { }
}
"#,
    );
}
