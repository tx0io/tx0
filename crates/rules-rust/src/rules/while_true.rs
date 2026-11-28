use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `loop` is Rust's endless loop; the compiler also knows that code after it is only
    /// reached through `break`, which it does not for `while true`.
    WhileTrue, "while-true", Strict, Warning, ["style"],
    "`while true` is written for an endless loop, which `loop` says"
}

impl WhileTrue {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(WHILE_EXPR) {
            let Some(condition) = expr.children().find(|c| c.kind() != BLOCK && c.kind() != LABEL) else {
                continue;
            };
            if bool_literal(condition) == Some(true) {
                let Some(keyword) = expr.child_token(WHILE_KW) else { continue };
                report_at(cx, keyword, "`loop` is the endless loop").emit();
            }
        }
    }
}
