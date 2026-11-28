use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::{MethodCall, int_value};

declare! {
    /// `.nth(0)` is `.next()`, and `.get(0)` on a slice is `.first()`. The named methods say
    /// what is meant without a magic index.
    ZeroIndexMethod, "zero-index-method", Strict, Note, ["style"],
    "`nth(0)` or `get(0)` is called where `next()` or `first()` says it"
}

impl ZeroIndexMethod {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.arg_count() != 1 || c.arguments().next().and_then(int_value) != Some(0) {
                continue;
            }
            let better = if c.named("nth") {
                "next()"
            } else if c.named("get") {
                "first()"
            } else {
                continue;
            };
            let name = String::from_utf8_lossy(c.name.text()).into_owned();
            cx.report(call, format!("`{name}(0)` is `{better}`")).emit();
        }
    }
}
