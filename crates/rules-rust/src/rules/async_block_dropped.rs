use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// An `async` block only describes work; it runs when the future is awaited or spawned.
    /// `async { save().await };` on its own line creates the future and drops it.
    AsyncBlockDropped, "async-block-never-awaited", Default, Warning, ["bug", "async"],
    "an `async` block is a statement of its own, so the future it makes is dropped and its code never runs"
}

impl AsyncBlockDropped {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = statement.first_child() else { continue };
            if is_async_block(expr) && statement.child_token(SEMICOLON).is_some() {
                let Some(keyword) = expr.child_token(ASYNC_KW) else { continue };
                report_at(
                    cx,
                    keyword,
                    "this `async` block is dropped without being awaited, so it never runs",
                )
                .note("`.await` it, or hand it to a spawner")
                .emit();
            }
        }
    }
}
