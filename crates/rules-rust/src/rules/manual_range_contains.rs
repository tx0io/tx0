use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Two comparisons of the same value joined with `&&` are a range check. A range with
    /// `contains` names the bounds once and makes their inclusiveness visible.
    ManualRangeContains, "range-check-by-hand", Strict, Warning, ["style"],
    "`x >= a && x < b` checks a range by hand, which `(a..b).contains(&x)` says directly"
}

impl ManualRangeContains {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "&&" {
                continue;
            }
            let (Some(low), Some(high)) = (operation(unparen(op.left)), operation(unparen(op.right))) else {
                continue;
            };
            let lower = match low.operator {
                ">=" => Some(low.left),
                _ => None,
            };
            let upper = match high.operator {
                "<" | "<=" => Some(high.left),
                _ => None,
            };
            let (Some(a), Some(b)) = (lower, upper) else { continue };
            if !same_tokens(a, b) || may_vary(a) {
                continue;
            }
            let range = if high.operator == "<" { ".." } else { "..=" };
            cx.report(
                expr,
                format!(
                    "`({}{range}{}).contains(&{})` says this directly",
                    cx.text_of(low.right),
                    cx.text_of(high.right),
                    cx.text_of(a)
                ),
            )
            .emit();
        }
    }
}
