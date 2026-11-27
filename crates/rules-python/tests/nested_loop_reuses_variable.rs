mod common;

use common::example;

#[test]
fn nested_loop_reuses_variable() {
    example(
        "nested-loop-reuses-variable",
        r#"
def grid(rows, cols):
    out = []
    for i in rows:
        for i in cols:  # want "this loop assigns `i`, the variable of an enclosing loop"
            out.append(i)
    for r in rows:
        for c in cols:
            out.append((r, c))
    for _ in rows:
        for _ in cols:
            pass
    return out
"#,
    );
}
