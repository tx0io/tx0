use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::loops::body;
use crate::syntax::{FUNCTIONS, jumps};

rule! {
    /// A `while` or `for` loop whose body always ends with `return`, `break`, `throw` or
    /// `exit`, and never continues: the body runs at most once, so the loop is an `if` in
    /// disguise, or the jump was meant to be inside a condition. `foreach` loops that
    /// return their first element are a common idiom and are left alone.
    LoopRunsOnce,
    "loop-runs-once",
    Recommended,
    Warning,
    ["bug"],
    "a loop body always leaves the loop in its first iteration",
}

/// Whether a `continue` in `body` targets the loop `stmt`.
fn continues(stmt: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    body.descendants().filter(|d| d.kind() == CONTINUE_STMT).any(|c| {
        c.ancestors()
            .find(|a| {
                matches!(a.kind(), WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT)
                    || FUNCTIONS.contains(&a.kind())
            })
            .is_some_and(|a| a == stmt)
            || c.first_child().is_some()
    })
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(FOR_STMT)) {
        let Some(body) = body(stmt) else { continue };
        let last =
            if matches!(body.kind(), BLOCK | COLON_BLOCK) { body.children().last() } else { Some(body) };
        let Some(last) = last else { continue };
        if last.kind() == CONTINUE_STMT || !jumps(last) || continues(stmt, body) {
            continue;
        }
        found.push((stmt, last));
    }
    for (stmt, last) in found {
        cx.report_span(crate::syntax::keyword_span(stmt), crate::symbol(stmt), "this loop runs at most once")
            .label(last, "always leaves the loop")
            .emit();
    }
}
