use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `"".to_string()` converts a literal to make an empty string; `String::new()` names the
    /// intent and does not look like a forgotten value.
    EmptyStringNew, "empty-string-by-conversion", Strict, Warning, ["style"],
    "an empty `String` is made from `\"\"` with `to_string`, `to_owned` or `String::from`, where `String::new()` says it"
}

impl EmptyStringNew {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if (c.named("to_string") || c.named("to_owned") || c.named("into"))
                && string_literal(c.receiver) == Some("")
                && c.arg_count() == 0
            {
                if c.named("into") {
                    continue;
                }
                cx.report(call, "`String::new()` makes an empty string").emit();
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["String", "from"])
                && c.arguments().next().and_then(string_literal) == Some("")
            {
                cx.report(call, "`String::new()` makes an empty string").emit();
            }
        }
    }
}
