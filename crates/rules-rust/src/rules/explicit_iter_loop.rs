use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `for x in v.iter()` is `for x in &v`, and `for x in v.iter_mut()` is `for x in &mut v`.
    ExplicitIterLoop, "explicit-iter-in-for", Strict, Warning, ["style"],
    "a `for` loop calls `.iter()` or `.iter_mut()` where `&x` or `&mut x` iterates the same"
}

impl ExplicitIterLoop {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(FOR_EXPR) {
            let Some(iterated) = expr.children().find(|c| c.kind() == METHOD_CALL_EXPR) else { continue };
            let Some(c) = MethodCall::of(iterated) else { continue };
            if c.arg_count() != 0 || c.receiver.kind() != PATH_EXPR && c.receiver.kind() != FIELD_EXPR {
                continue;
            }
            let shorthand = if c.named("iter") {
                "&"
            } else if c.named("iter_mut") {
                "&mut "
            } else {
                continue;
            };
            cx.report(iterated, format!("`{shorthand}{}` iterates the same", cx.text_of(c.receiver))).emit();
        }
    }
}
