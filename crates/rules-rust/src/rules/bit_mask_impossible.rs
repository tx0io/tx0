use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::one_line_cut;
use crate::syntax::*;

declare! {
    /// `x & 0b0100 == 0b0001` is always false: after the mask only the bit 0b0100 can be set.
    /// Likewise `x | 2 == 1` can never hold, as the result always has the bit 2.
    BitMaskImpossible, "bit-mask-comparison-constant", Default, Warning, ["bug"],
    "a value masked with `&` or `|` is compared with a constant that the mask makes impossible"
}

impl BitMaskImpossible {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (masked, constant) =
                if int_value(op.right).is_some() { (op.left, op.right) } else { (op.right, op.left) };
            let Some(value) = int_value(constant) else { continue };
            let Some(inner) = operation(unparen(masked)) else { continue };
            let Some(mask) = int_value(inner.right).or_else(|| int_value(inner.left)) else { continue };
            let impossible = match inner.operator {
                "&" => value & !mask != 0,
                "|" => mask & !value != 0,
                _ => continue,
            };
            if !impossible {
                continue;
            }
            let outcome = if op.operator == "==" { "false" } else { "true" };
            cx.report(expr, format!("`{}` is always {outcome}", one_line_cut(cx, expr))).emit();
        }
    }
}
