use tx0_rule::Context;
use tx0_rust::kind::{BIN_EXPR, PATH_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{ends_with, operation, path_text, unparen};

declare! {
    /// `x == f64::NAN` is always false, and `x != f64::NAN` always true: NaN compares unequal
    /// to everything, itself included, and every ordering with it is false. `x.is_nan()`
    /// is the test that works.
    NanComparison, "nan-comparison", Default, Warning, ["bug"],
    "a value is compared with NaN, which no comparison matches"
}

fn is_nan(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == PATH_EXPR && ends_with(&path_text(expr), &["NAN"])
}

impl NanComparison {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                continue;
            }
            let other = if is_nan(op.right) {
                op.left
            } else if is_nan(op.left) {
                op.right
            } else {
                continue;
            };
            let outcome = if op.operator == "!=" { "true" } else { "false" };
            let text = one_line_cut(cx, other);
            cx.report(expr, format!("this comparison with NaN is always {outcome}"))
                .note(format!("`{text}.is_nan()` tests for NaN"))
                .emit();
        }
    }
}
