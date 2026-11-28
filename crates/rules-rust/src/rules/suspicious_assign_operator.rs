use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `x =- 1` sets `x` to -1. With the operator touching `=` and a space after it, it reads as
    /// a compound assignment with the characters swapped.
    SuspiciousAssignOperator, "assignment-looks-like-compound", Default, Warning, ["bug"],
    "`a =- b`, `a =! b` or `a =* b` assigns a negated or dereferenced value where `-=`, `!=` or `*=` was likely meant"
}

impl SuspiciousAssignOperator {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "=" {
                continue;
            }
            let eq = op.first_operator_token;
            let Some(next) = eq.next_token() else { continue };
            if !matches!(next.kind(), MINUS | BANG | STAR) || next.text_range().start != eq.text_range().end {
                continue;
            }
            let Some(after) = next.next_token() else { continue };
            let spaced_after = after.text_range().start > next.text_range().end;
            let spaced_before = eq.prev_token().is_some_and(|p| p.text_range().end < eq.text_range().start);
            if !spaced_after || !spaced_before {
                continue;
            }
            let shown = format!("={}", text(next));
            cx.report(
                expr,
                format!(
                    "`{shown}` assigns a {} value; `{}=` may have been meant",
                    if next.kind() == STAR { "dereferenced" } else { "negated" },
                    text(next)
                ),
            )
            .emit();
        }
    }
}
