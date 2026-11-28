use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `.map(|x| x.clone())` is `.cloned()`, and for `Copy` types `.copied()`.
    MapCloneClosure, "map-to-clone", Strict, Warning, ["style"],
    "`.map(|x| x.clone())` clones each element where `.cloned()` says it"
}

impl MapCloneClosure {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map") || c.arg_count() != 1 {
                continue;
            }
            let Some((param, body)) = closure_of(c) else { continue };
            let Some(inner) = MethodCall::of(body) else { continue };
            if inner.named("clone") && inner.arg_count() == 0 && simple_name(inner.receiver) == Some(param) {
                cx.report(call, "`.cloned()` clones each element").emit();
            }
        }
    }
}

/// The single parameter name and the body of a closure passed as the only argument.
pub(crate) fn closure_of(call: MethodCall<'_>) -> Option<(&str, tx0_syntax::SyntaxNode<'_>)> {
    let closure = call.arguments().next().filter(|a| a.kind() == CLOSURE_EXPR)?;
    let params = closure.child(CLOSURE_PARAMS)?;
    let names: Vec<_> = params.children().collect();
    let [pattern] = names.as_slice() else { return None };
    let pattern = if pattern.kind() == PARAM { pattern.first_child()? } else { *pattern };
    if pattern.kind() != IDENT_PAT || pattern.first_child().is_some_and(|c| c.kind() != NAME) {
        return None;
    }
    let name = pattern.child(NAME)?.first_token().map(text)?;
    Some((name, closure.children().last()?))
}
