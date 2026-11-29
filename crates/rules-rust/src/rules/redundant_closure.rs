use tx0_rule::Context;
use tx0_rust::kind::{CLOSURE_EXPR, CLOSURE_PARAMS, IDENT_PAT, NAME, PARAM, PATH_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::{Call, simple_name, unparen};

declare! {
    /// `.map(|x| parse(x))` wraps `parse` in a closure that only passes its argument on;
    /// `.map(parse)` passes the function itself.
    RedundantClosure, "redundant-closure", Strict, Note, ["style"],
    "a closure only calls a function with its own argument"
}

impl RedundantClosure {
    fn run(cx: &mut Context<'_>) {
        for closure in cx.nodes_of(CLOSURE_EXPR) {
            if closure.first_token().is_some_and(|t| t.kind() != tx0_rust::kind::PIPE) {
                continue;
            }
            let Some(params) = closure.child(CLOSURE_PARAMS) else { continue };
            let list: Vec<_> = params.children().filter(|p| p.kind() == PARAM).collect();
            let [param] = list.as_slice() else { continue };
            if param.children().count() != 1 {
                continue;
            }
            let Some(pattern) =
                param.first_child().filter(|p| p.kind() == IDENT_PAT && p.children().count() == 1)
            else {
                continue;
            };
            let Some(name) = pattern.child(NAME) else { continue };
            let Some(body) = closure.children().last().map(unparen) else { continue };
            let Some(call) = Call::of(body) else { continue };
            let args: Vec<_> = call.arguments().collect();
            let [arg] = args.as_slice() else { continue };
            if call.callee.kind() != PATH_EXPR
                || simple_name(*arg).is_none_or(|a| a.as_bytes() != name.text())
            {
                continue;
            }
            // A tuple struct or variant constructor works too; a local closure would move.
            if simple_name(call.callee).is_some()
                && call.callee.text().first().is_some_and(u8::is_ascii_lowercase)
            {
                continue;
            }
            let callee = one_line_cut(cx, call.callee);
            cx.report(closure, format!("this closure only calls `{callee}`; pass `{callee}` itself")).emit();
        }
    }
}
