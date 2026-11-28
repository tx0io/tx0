use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A method named `to_string` hides the one that `Display` provides, so the type cannot be
    /// used with `{}` in format strings and its `to_string` behaves unlike everyone else's.
    /// Implementing `Display` gives `to_string` for free.
    InherentToString, "inherent-to-string", Recommended, Warning, ["smell"],
    "a type defines its own `to_string` method instead of implementing `Display`"
}

impl InherentToString {
    fn run(cx: &mut Context<'_>) {
        for imp in cx.nodes_of(IMPL) {
            if imp.child_token(FOR_KW).is_some() {
                continue;
            }
            let Some(items) = imp.child(ASSOC_ITEM_LIST) else { continue };
            for function in items.children().filter(|c| c.kind() == FN) {
                if item_name(function) != Some("to_string") {
                    continue;
                }
                let takes_self = function
                    .child(PARAM_LIST)
                    .is_some_and(|p| p.child(SELF_PARAM).is_some() && p.children().count() == 1);
                if takes_self {
                    cx.report(
                        function.child(NAME).unwrap_or(function),
                        "`to_string` is defined by hand instead of through `Display`",
                    )
                    .note("implement `std::fmt::Display`")
                    .emit();
                }
            }
        }
    }
}
