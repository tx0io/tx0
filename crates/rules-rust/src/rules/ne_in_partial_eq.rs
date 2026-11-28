use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `ne` defaults to `!eq`. Defining it separately invites the two to drift apart, which
    /// breaks code that relies on `a != b` meaning `!(a == b)`.
    NeInPartialEq, "partial-eq-defines-ne", Strict, Warning, ["smell"],
    "a `PartialEq` implementation defines `ne`, which can then disagree with `eq`"
}

impl NeInPartialEq {
    fn run(cx: &mut Context<'_>) {
        for imp in cx.nodes_of(IMPL) {
            let trait_is_eq = imp
                .children()
                .find(|c| c.kind() == PATH_TYPE)
                .is_some_and(|t| path_text(t).ends_with("PartialEq"));
            if !trait_is_eq || imp.child_token(FOR_KW).is_none() {
                continue;
            }
            let Some(items) = imp.child(ASSOC_ITEM_LIST) else { continue };
            for function in items.children().filter(|c| c.kind() == FN && item_name(*c) == Some("ne")) {
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    "`ne` is defined next to `eq` and may disagree with it",
                )
                .emit();
            }
        }
    }
}
