use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Comparing the first or last character with `Some(c)` is `starts_with(c)` or
    /// `ends_with(c)`.
    CharsNextCompared, "first-char-compared", Strict, Warning, ["style"],
    "`s.chars().next() == Some(c)` checks a prefix, which `s.starts_with(c)` says directly"
}

impl CharsNextCompared {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            for (side, other) in [(op.left, op.right), (op.right, op.left)] {
                let Some(c) = MethodCall::of(side) else { continue };
                let method = if c.named("next") {
                    "starts_with"
                } else if c.named("last") || c.named("next_back") {
                    "ends_with"
                } else {
                    continue;
                };
                let Some(chars) = MethodCall::of(c.receiver) else { continue };
                let some = Call::of(other).is_some_and(|s| s.path().as_deref() == Some("Some"));
                if chars.named("chars") && some {
                    cx.report(expr, format!("`{method}` checks this directly")).emit();
                    break;
                }
            }
        }
    }
}
