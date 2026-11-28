use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Box::default()` creates the default value directly in its allocation.
    BoxDefault, "box-new-default", Strict, Warning, ["style"],
    "`Box::new(Default::default())` or `Box::new(T::new())` without arguments is `Box::default()`"
}

impl BoxDefault {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !c.path_ends_with(&["Box", "new"]) {
                continue;
            }
            let Some(inner) = c.arguments().next().and_then(Call::of) else { continue };
            let Some(path) = inner.path() else { continue };
            if inner.arguments().next().is_none()
                && (path == "Default::default" || ends_with(&path, &["default"]))
            {
                cx.report(call, "`Box::default()` says this directly").emit();
            }
        }
    }
}
