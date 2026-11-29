use tx0_rule::Context;
use tx0_rust::kind::BIN_EXPR;

use crate::syntax::one_line_cut;
use crate::syntax::operation;

declare! {
    /// `1 << n - 1` shifts by `n - 1`: arithmetic binds tighter than shifts in Rust, which
    /// readers coming from other notations, or from `1 << n` meaning a power, often get
    /// wrong. Parentheses say which grouping is meant.
    ShiftPrecedence, "shift-precedence", Recommended, Warning, ["bug"],
    "an arithmetic operation is an unparenthesized operand of a shift"
}

impl ShiftPrecedence {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "<<" && op.operator != ">>" {
                continue;
            }
            for operand in [op.left, op.right] {
                let Some(inner) = operation(operand) else { continue };
                if matches!(inner.operator, "+" | "-" | "*" | "/" | "%") {
                    let text = one_line_cut(cx, operand);
                    cx.report(expr, format!("`{text}` is computed before the shift"))
                        .note(format!("write `({text})` if that is meant"))
                        .emit();
                    break;
                }
            }
        }
    }
}
