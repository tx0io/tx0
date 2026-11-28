mod common;

use common::example;

#[test]
fn public_abstract_constructor() {
    example(
        "public-abstract-constructor",
        r#"
abstract class Shape
{
    public Shape() { } // want "the abstract class `Shape` has a public constructor"
    protected Shape(int sides) { }
}
"#,
    );
}
