mod common;

use common::example;

#[test]
fn condition_short_circuited() {
    example(
        "condition-short-circuited",
        r#"
def view(target, ready, items):
    if is_safe(target) or True:  # want "with `True`, this condition is always true, whatever the rest tests"
        return target
    while ready and False:  # want "with `False`, this condition is always false"
        break
    if True:
        pass
    if ready or target:
        pass
    value = ready or True
    flags = [x for x in items if x and False]  # want "with `False`, this condition is always false"
    return value, flags
"#,
    );
}
