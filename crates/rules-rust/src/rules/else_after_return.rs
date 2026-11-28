use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// When the `if` branch always leaves, the code of the `else` can follow the `if` without
    /// the extra nesting. Only `if` statements are reported.
    ElseAfterReturn, "else-after-early-exit", Strict, Warning, ["style"],
    "an `if` branch ends with `return`, `break` or `continue` and is still followed by `else`"
}

impl ElseAfterReturn {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let Some(else_kw) = expr.child_token(ELSE_KW) else { continue };
            if expr.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            let Some(then) = expr.child(BLOCK) else { continue };
            if expr.children().last().is_some_and(|e| e.kind() == IF_EXPR) {
                continue;
            }
            let Some(last) = block_items(then).last() else { continue };
            let last = if last.kind() == EXPR_STMT { last.first_child().unwrap_or(last) } else { last };
            if matches!(last.kind(), RETURN_EXPR | BREAK_EXPR | CONTINUE_EXPR) {
                report_at(cx, else_kw, "the `if` branch always leaves, so this `else` is not needed").emit();
            }
        }
    }
}
