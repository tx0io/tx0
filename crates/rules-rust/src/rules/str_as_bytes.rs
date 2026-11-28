use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A byte string literal `b"text"` is the same bytes, written as such.
    StrAsBytes, "string-literal-as-bytes", Strict, Warning, ["style"],
    "`\"text\".as_bytes()` converts a literal at run time where `b\"text\"` is a byte literal"
}

impl StrAsBytes {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("as_bytes")
                && c.arg_count() == 0
                && string_literal(c.receiver).is_some_and(str::is_ascii)
            {
                cx.report(call, "`b\"...\"` is the byte literal").emit();
            }
        }
    }
}
