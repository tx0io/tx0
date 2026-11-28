use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// An `if` whose only statement is a `panic!` is an assertion; `assert!` says so and reads
    /// as a precondition.
    ManualAssert, "if-then-panic", Strict, Warning, ["style"],
    "`if cond { panic!(...) }` spells out what `assert!(!cond, ...)` does"
}

impl ManualAssert {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            if expr.child_token(ELSE_KW).is_some() || expr.parent().is_some_and(|p| p.kind() == IF_EXPR) {
                continue;
            }
            let Some(block) = expr.child(BLOCK) else { continue };
            let items: Vec<_> = block_items(block).collect();
            let [only] = items.as_slice() else { continue };
            let call = if only.kind() == EXPR_STMT { only.first_child() } else { Some(*only) };
            if call.is_some_and(|c| c.kind() == MACRO_CALL && macro_name(c) == Some("panic")) {
                let Some(keyword) = expr.child_token(IF_KW) else { continue };
                report_at(cx, keyword, "this `if` only panics; `assert!` says it directly").emit();
            }
        }
    }
}
