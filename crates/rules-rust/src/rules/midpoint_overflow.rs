use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::one_line_cut;
use crate::syntax::*;

declare! {
    /// The sum of two indexes overflows when both are large, which panics in debug builds and
    /// wraps in release builds. `low + (high - low) / 2`, or `midpoint` where available, stays in
    /// range.
    MidpointOverflow, "midpoint-overflow", Recommended, Warning, ["bug", "cwe-190"],
    "`(low + high) / 2` can overflow for large bounds"
}

impl MidpointOverflow {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "/" || int_value(op.right) != Some(2) {
                continue;
            }
            let Some(sum) = operation(unparen(op.left)) else { continue };
            if sum.operator != "+" {
                continue;
            }
            let bound = |e| {
                simple_name(e).is_some_and(|n| {
                    matches!(
                        n,
                        "lo" | "hi"
                            | "low"
                            | "high"
                            | "left"
                            | "right"
                            | "start"
                            | "end"
                            | "min"
                            | "max"
                            | "l"
                            | "r"
                    )
                })
            };
            if bound(sum.left) && bound(sum.right) {
                cx.report(expr, format!("`{}` can overflow before the division", one_line_cut(cx, op.left)))
                    .note("write `low + (high - low) / 2`")
                    .emit();
            }
        }
    }
}
