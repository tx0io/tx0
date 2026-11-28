use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{in_test, macro_name};

declare! {
    /// `todo!()` compiles to a panic. It is fine while writing code, but one that is left
    /// behind turns a missing feature into a crash at run time. `unimplemented!`, which
    /// often marks a case that is deliberately not supported, is left to
    /// `panic-outside-tests`.
    LeftoverPlaceholder, "leftover-placeholder", Recommended, Warning, ["smell"],
    "a `todo!` placeholder is left in the code"
}

impl LeftoverPlaceholder {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if name == "todo" && !in_test(cx, call) {
                cx.report(call, format!("`{name}!` panics when this code runs")).emit();
            }
        }
    }
}
