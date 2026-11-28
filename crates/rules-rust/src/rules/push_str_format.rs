use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `s.push_str(&format!("{x}"))` formats into a new `String` and copies it. `write!(s, "{x}")`
    /// with `std::fmt::Write` formats into `s` itself.
    PushStrFormat, "push-formatted-string", Strict, Warning, ["performance"],
    "`push_str(&format!(...))` allocates a temporary string where `write!` appends directly"
}

impl PushStrFormat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("push_str") || c.arg_count() != 1 {
                continue;
            }
            let Some(arg) = c.arguments().next() else { continue };
            let inner = if arg.kind() == REF_EXPR { arg.first_child() } else { None };
            if inner.is_some_and(|i| i.kind() == MACRO_CALL && macro_name(i) == Some("format")) {
                cx.report(call, "`write!` appends without the temporary string").emit();
            }
        }
    }
}
