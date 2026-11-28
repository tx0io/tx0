use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Slices and vectors have `contains` for equality search.
    AnyEquals, "any-for-contains", Strict, Warning, ["style"],
    "`.iter().any(|x| *x == y)` searches a slice for a value, which `contains(&y)` says"
}

impl AnyEquals {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("any") {
                continue;
            }
            let Some(iter) = MethodCall::of(c.receiver) else { continue };
            if !iter.named("iter") {
                continue;
            }
            let Some((param, body)) = super::map_clone_closure::closure_of(c) else { continue };
            let Some(op) = operation(body) else { continue };
            if op.operator != "==" {
                continue;
            }
            let is_param = |e: tx0_syntax::SyntaxNode<'_>| {
                let e = unparen(e);
                simple_name(e) == Some(param)
                    || e.kind() == PREFIX_EXPR && e.first_child().and_then(simple_name) == Some(param)
            };
            if is_param(op.left) && !may_vary(op.right) || is_param(op.right) && !may_vary(op.left) {
                cx.report(call, "`contains` searches for the value directly").emit();
            }
        }
    }
}
