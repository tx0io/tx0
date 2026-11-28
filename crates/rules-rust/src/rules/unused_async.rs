use tx0_rule::Context;
use tx0_rust::kind::{ASYNC_KW, AWAIT_EXPR, BLOCK, FN, IMPL, MACRO_CALL, TOKEN_TREE, TRAIT};

use crate::syntax::{is_type, item_name};

declare! {
    /// An `async fn` that never awaits runs to completion on its first poll; `async` only
    /// adds a future around it and forces every caller to await. Without `async`, the
    /// function is simpler to call. Methods of traits and trait implementations, whose
    /// signature is fixed by the trait, and bodies with macros that might hide an `.await`
    /// are left alone.
    UnusedAsync, "unused-async", Strict, Note, ["smell"],
    "an `async fn` contains no `.await`"
}

impl UnusedAsync {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            if function.child_token(ASYNC_KW).is_none() {
                continue;
            }
            let Some(body) = function.child(BLOCK) else { continue };
            let in_trait = function.ancestors().any(|a| {
                a.kind() == TRAIT
                    || (a.kind() == IMPL && a.children().filter(|c| is_type(c.kind())).count() == 2)
            });
            if in_trait {
                continue;
            }
            let awaits = body.descendants().any(|d| d.kind() == AWAIT_EXPR);
            let hidden = body.descendants().any(|d| d.kind() == MACRO_CALL && d.child(TOKEN_TREE).is_some());
            if !awaits && !hidden && body.children().next().is_some() {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(tx0_rust::kind::NAME).unwrap_or(function),
                    format!("`{name}` is `async` but never awaits"),
                )
                .emit();
            }
        }
    }
}
