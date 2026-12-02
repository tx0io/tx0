use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Comparing the result of `cmp` with a single `Ordering` is what the comparison operators
    /// say directly.
    CmpWithOrdering, "cmp-compared-with-ordering", All, Warning, ["style"],
    "`a.cmp(&b) == Ordering::Less` spells out `a < b`"
}

impl CmpWithOrdering {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            // inside the comparison methods the suggested form would call the function itself
            if expr.ancestors().find(|a| a.kind() == FN).is_some_and(|f| {
                matches!(item_name(f), Some("eq" | "ne" | "partial_cmp" | "cmp" | "lt" | "le" | "gt" | "ge"))
            }) {
                continue;
            }
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            for (side, other) in [(op.left, op.right), (op.right, op.left)] {
                let Some(c) = MethodCall::of(side) else { continue };
                let ordering = path_text(other);
                if (c.named("cmp") || c.named("partial_cmp")) && ordering.starts_with("Ordering::")
                    || c.named("cmp") && ordering.ends_with("::Ordering::Less")
                {
                    cx.report(expr, "a comparison operator says this directly").emit();
                    break;
                }
            }
        }
    }
}
