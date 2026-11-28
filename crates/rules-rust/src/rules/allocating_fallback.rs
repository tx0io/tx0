use tx0_rule::Context;
use tx0_rust::kind::{MACRO_CALL, METHOD_CALL_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, macro_name, unparen};

declare! {
    /// `.unwrap_or(String::new())` or `.unwrap_or(format!(..))` builds the fallback every
    /// time, also when the value is there and the fallback is dropped at once.
    /// `unwrap_or_default()` or `unwrap_or_else(|| ..)` build it only when it is needed.
    AllocatingFallback, "allocating-fallback", Strict, Note, ["performance"],
    "the fallback of `unwrap_or` or a similar method allocates even when unused"
}

fn allocates(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == MACRO_CALL {
        return matches!(macro_name(expr), Some("format" | "vec"));
    }
    if let Some(call) = Call::of(expr) {
        return call.path_ends_with(&["String", "from"])
            || call.path_ends_with(&["Vec", "with_capacity"])
            || (call.path_ends_with(&["String", "new"]) || call.path_ends_with(&["Vec", "new"]));
    }
    MethodCall::of(expr).is_some_and(|c| {
        (c.named("to_string") || c.named("to_owned") || c.named("to_vec")) && c.arg_count() == 0
    })
}

impl AllocatingFallback {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("unwrap_or") || c.named("or_insert") || c.named("map_or")) {
                continue;
            }
            let Some(arg) = c.arguments().next() else { continue };
            if allocates(arg) {
                let name = String::from_utf8_lossy(c.name.text()).into_owned();
                cx.report(arg, format!("this fallback of `{name}` is built even when it is not used"))
                    .note(format!("use `{name}_else` with a closure, or `unwrap_or_default`"))
                    .emit();
            }
        }
    }
}
