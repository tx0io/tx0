use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, EXPR_STMT, IF_EXPR, R_BRACE};

use crate::syntax::line_of;

declare! {
    /// `if a { .. } if b { .. }` on one line reads like an `else if` chain, but the second
    /// `if` runs whatever the first did. Either `else` is missing, or the second `if` belongs
    /// on a line of its own.
    MissingElse, "missing-else", Recommended, Warning, ["bug"],
    "an `if` starts on the line where the previous `if` ends, without `else`"
}

impl MissingElse {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let statement =
                if expr.parent().is_some_and(|p| p.kind() == EXPR_STMT) { expr.parent() } else { Some(expr) };
            let Some(statement) = statement else { continue };
            if statement.parent().is_none_or(|p| p.kind() != BLOCK) {
                continue;
            }
            let Some(if_token) = expr.first_token() else { continue };
            let Some(previous) = if_token.prev_token() else { continue };
            if previous.kind() != R_BRACE {
                continue;
            }
            let ends_if = previous
                .parent()
                .ancestors()
                .take_while(|a| a.kind() != BLOCK || a.parent().is_some_and(|p| p.kind() == IF_EXPR))
                .any(|a| a.kind() == IF_EXPR);
            if !ends_if
                || line_of(cx, previous.text_range().start) != line_of(cx, if_token.text_range().start)
            {
                continue;
            }
            crate::syntax::report_at(
                cx,
                if_token,
                "this `if` follows the previous one on the same line without `else`",
            )
            .note("add `else` if the conditions are exclusive, or start a new line")
            .emit();
        }
    }
}
