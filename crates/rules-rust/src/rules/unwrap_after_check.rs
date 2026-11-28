use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, IF_EXPR, METHOD_CALL_EXPR, PATH_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, same_tokens, unparen};

declare! {
    /// `if x.is_some() { x.unwrap() }` checks the same thing twice, and the `unwrap` stays
    /// in the code as a possible panic for the next edit to expose. `if let Some(v) = x`
    /// checks once and binds the value.
    UnwrapAfterCheck, "unwrap-after-check", Strict, Note, ["smell"],
    "a value is unwrapped right after a check that it is present"
}

impl UnwrapAfterCheck {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let Some(call) = expr.first_child().and_then(|c| MethodCall::of(unparen(c))) else { continue };
            if !(call.named("is_some") || call.named("is_ok"))
                || call.arg_count() != 0
                || call.receiver.kind() != PATH_EXPR
            {
                continue;
            }
            let Some(then) = expr.children().nth(1).filter(|b| b.kind() == BLOCK) else { continue };
            let found = then.descendants().filter(|d| d.kind() == METHOD_CALL_EXPR).find(|d| {
                MethodCall::of(*d).is_some_and(|c| {
                    (c.named("unwrap") || c.named("expect")) && same_tokens(c.receiver, call.receiver)
                })
            });
            if let Some(unwrap) = found {
                let text = one_line_cut(cx, call.receiver);
                let pattern = if call.named("is_some") { "Some" } else { "Ok" };
                cx.report(
                    unwrap,
                    format!("`{text}` was just checked; `if let {pattern}(..) = {text}` binds the value"),
                )
                .emit();
            }
        }
    }
}
