use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A `for` loop calls `next` until it returns `None`. When the loop body does not use the
    /// iterator otherwise, `for x in iter` says it with less code.
    WhileLetNext, "while-let-on-iterator", Strict, Warning, ["style"],
    "`while let Some(x) = iter.next()` is what a `for` loop over the iterator does"
}

impl WhileLetNext {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(WHILE_EXPR) {
            let Some(condition) = expr.children().find(|c| c.kind() == LET_EXPR) else { continue };
            let Some(value) = condition.children().last() else { continue };
            let Some(call) = MethodCall::of(value) else { continue };
            if !call.named("next") || call.arg_count() != 0 {
                continue;
            }
            let pattern = condition.first_child();
            if !pattern.is_some_and(|p| p.kind() == TUPLE_STRUCT_PAT && path_text(p) == "Some") {
                continue;
            }
            let Some(name) = simple_name(call.receiver) else { continue };
            let Some(body) = expr.child(BLOCK) else { continue };
            if body.descendants().any(|d| simple_name(d) == Some(name)) {
                continue;
            }
            let Some(keyword) = expr.child_token(WHILE_KW) else { continue };
            report_at(cx, keyword, format!("`for` over `{name}` does what this `while let` does")).emit();
        }
    }
}
