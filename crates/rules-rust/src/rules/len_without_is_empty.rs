use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Collections in Rust offer `is_empty()` next to `len()`; callers expect both, and
    /// `len() == 0` is a common source of style warnings in their code.
    LenWithoutIsEmpty, "len-without-is-empty", Strict, Warning, ["style"],
    "a public type has a public `len()` but no `is_empty()`"
}

impl LenWithoutIsEmpty {
    fn run(cx: &mut Context<'_>) {
        for imp in cx.nodes_of(IMPL) {
            if imp.child_token(FOR_KW).is_some() {
                continue;
            }
            let Some(items) = imp.child(ASSOC_ITEM_LIST) else { continue };
            let public =
                |f: tx0_syntax::SyntaxNode<'_>| f.child(VISIBILITY).is_some_and(|v| cx.text_of(v) == "pub");
            let functions: Vec<_> = items.children().filter(|c| c.kind() == FN).collect();
            let len = functions.iter().find(|f| item_name(**f) == Some("len") && public(**f));
            let has_empty = functions.iter().any(|f| item_name(*f) == Some("is_empty"));
            if let (Some(len), false) = (len, has_empty) {
                cx.report(len.child(NAME).unwrap_or(*len), "`len()` has no `is_empty()` next to it").emit();
            }
        }
    }
}
