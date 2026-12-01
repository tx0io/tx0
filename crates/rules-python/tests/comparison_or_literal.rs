mod common;

use common::example;

#[test]
fn comparison_or_literal() {
    example(
        "comparison-or-literal",
        r#"
def ask(answer, code, items):
    if answer == "y" or 'yes':  # want "`'yes'` is always true, so this condition holds whatever is compared"
        return 1
    elif code == 1 or 2:  # want "`2` is always true, so this condition holds whatever is compared"
        return 2
    while answer in items or 'n':  # want "`'n'` is always true, so this condition holds whatever is compared"
        break
    label = "a" if answer == "a" or 'b' else "c"  # want "`'b'` is always true, so this condition holds whatever is compared"
    if answer == "y" or answer == "yes":
        return 3
    if answer in ("y", "yes"):
        return 4
    if answer == "y" or "":
        return 5
    if answer == "y" or 0:
        return 6
    if answer == "y" or f"{code}":
        return 7
    name = answer or "default"
    return name, label
"#,
    );
}
