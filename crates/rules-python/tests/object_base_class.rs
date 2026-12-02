mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn object_base_class() {
    example(
        "object-base-class",
        r#"
class Point(object):  # want "every class derives from `object`, so naming it as the base changes nothing"
    pass


class Line:
    pass


class Shape(Point, object):
    pass
"#,
    );
}

#[test]
fn fixes_object_base_class() {
    let before = "class A(object):\n    pass\n";
    let after = "class A:\n    pass\n";
    assert_eq!(fixed("object-base-class", before), (after.to_owned(), vec![Applicability::Unsafe; 1]));
}
