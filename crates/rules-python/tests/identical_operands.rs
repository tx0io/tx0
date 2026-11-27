mod common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
def check(a, b, item, items, test):
    if a is not None and a is not None:  # want "both operands of `and` are `a is not None`"
        pass
    if item.start < item.start:  # want "both operands of `<` are `item.start`"
        pass
    if a or a:  # want "both operands of `or` are `a`"
        pass
    if items[0] >= items[0]:  # want "both operands of `>=` are `items[0]`"
        pass
    if a != a or a == a or a - a or a is a:
        pass
    if next(items) < next(items) or 1 < 1:
        pass
    if a and b:
        pass
    assert not a < a
    test.assertFalse(b > b)
    return (a < b) and (a < b)  # want "both operands of `and` are `a < b`"
"#,
    );
}
