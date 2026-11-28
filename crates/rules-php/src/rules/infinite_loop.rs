use tx0_php::kind::*;
use tx0_rule::Context;

use super::loops::{body, leaves};
use crate::syntax::{condition, literal_keyword};

rule! {
    /// `while (true) { ... }` with no `break`, `return`, `throw`, `exit` or `yield` in its
    /// body: nothing ends the loop, so the request hangs until the time limit stops it.
    /// Long-running workers mean it, and say so with a comment or a signal check; most
    /// other cases lost their exit in an edit.
    InfiniteLoop,
    "infinite-loop",
    Recommended,
    Warning,
    ["bug"],
    "a loop with a constant true condition has no way out",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(DO_STMT)).chain(cx.nodes_of(FOR_STMT)) {
        let forever = match stmt.kind() {
            FOR_STMT => stmt.child(FOR_COND).is_none(),
            _ => condition(stmt).is_some_and(|c| {
                literal_keyword(c) == Some(TRUE_KW) || crate::syntax::int_value(c) == Some(1)
            }),
        };
        if !forever {
            continue;
        }
        let Some(body) = body(stmt) else { continue };
        if !leaves(stmt, body) {
            found.push(stmt);
        }
    }
    for stmt in found {
        cx.report_span(crate::syntax::keyword_span(stmt), crate::symbol(stmt), "this loop never ends")
            .note("nothing in the body breaks out of it, returns or throws")
            .emit();
    }
}
