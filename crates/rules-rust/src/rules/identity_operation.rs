use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::BIN_EXPR;

use crate::syntax::one_line_cut;
use crate::syntax::{int_value, operation};

declare! {
    /// `x + 0`, `x * 1`, `x << 0`, `x | 0`: an operation with its identity element gives the
    /// other operand back. It is noise, or a placeholder that was meant to be filled in.
    IdentityOperation, "identity-operation", Strict, Warning, ["smell"],
    "an arithmetic or bitwise operation with its identity element"
}

impl IdentityOperation {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (left, right) = (int_value(op.left), int_value(op.right));
            let kept = match (op.operator, left, right) {
                ("+" | "-" | "|" | "^" | "<<" | ">>", _, Some(0)) | ("*" | "/", _, Some(1)) => op.left,
                ("+" | "|" | "^", Some(0), _) | ("*", Some(1), _) => op.right,
                _ => continue,
            };
            let text = one_line_cut(cx, kept);
            let whole = one_line_cut(cx, expr);
            let edit = replace(expr, cx.text_of(kept));
            cx.report(expr, format!("`{whole}` is just `{text}`"))
                .fix(Applicability::Safe, format!("replace with `{text}`"), vec![edit])
                .emit();
        }
    }
}
