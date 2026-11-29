use tx0_rule::Context;
use tx0_rust::kind::BIN_EXPR;

use crate::syntax::one_line_cut;
use crate::syntax::{int_value, operation};

declare! {
    /// `x % 1` is always zero for integers. An integer literal `1` on the right means the
    /// left side is an integer too, since Rust does not mix integers and floats in `%`.
    /// The divisor was probably meant to be something else.
    RemainderByOne, "remainder-by-one", Recommended, Warning, ["bug"],
    "an integer remainder by one is computed, which is always zero"
}

impl RemainderByOne {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if (op.operator == "%" || op.operator == "%=") && int_value(op.right) == Some(1) {
                let text = one_line_cut(cx, expr);
                cx.report(expr, format!("`{text}` is always zero")).emit();
            }
        }
    }
}
