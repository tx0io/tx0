mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn is_literal() {
    example(
        "is-literal",
        r#"
def check(x, name, items):
    if x is 1:  # want "use `==` to compare with the int `1`"
        pass
    if name is not "main":  # want "use `!=` to compare with the string"
        pass
    if b"data" is x:  # want "`is` compares identity; use `==` to compare with the bytes"
        pass
    if x is -1.5:  # want "the float `-1.5`"
        pass
    if x is 2j:  # want "the complex number `2j`"
        pass
    if x is (1, 2.0):  # want "the tuple `(1, 2.0)`"
        pass
    if x is ():  # want "the tuple `()`"
        pass
    if items is []:  # want "this comparison is always false, since `[]` is a new list"
        pass
    if items is not {}:  # want "this comparison is always true, since `{}` is a new dict"
        pass
    if x is None or x is True or x is ...:
        pass
    if x is f"{name}" or x is (1, name) or x is name:
        pass
    if x == 1 or x is not None:
        pass
"#,
    );
}

#[test]
fn fixes_compare_by_value() {
    let cases = [
        ("x = a is 1", "x = a == 1"),
        ("x = a is not 'b'", "x = a != 'b'"),
        ("x = a is  not ()", "x = a != ()"),
    ];
    for (before, after) in cases {
        let text = format!("{before}\n");
        assert_eq!(
            fixed("is-literal", &text),
            (format!("{after}\n"), vec![Applicability::Unsafe]),
            "{before}"
        );
    }
}
