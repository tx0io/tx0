use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// For integers, `x >= y + 1` is `x > y`, without the risk of overflow in `y + 1`.
    IntPlusOne, "comparison-with-plus-one", Strict, Warning, ["style"],
    "`x >= y + 1` or `x - 1 >= y` adds one only to turn `>` into `>=`"
}

impl IntPlusOne {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let side = match op.operator {
                ">=" => op.right,
                "<=" => op.left,
                _ => continue,
            };
            let Some(sum) = operation(unparen(side)) else { continue };
            if sum.operator != "+" || int_value(sum.right) != Some(1) {
                continue;
            }
            let strict = if op.operator == ">=" { ">" } else { "<" };
            cx.report(expr, format!("`{strict}` says this without adding 1")).emit();
        }
    }
}
