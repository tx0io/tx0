use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Option::take` moves the value out and leaves `None`, which is the whole of
    /// `mem::replace(&mut opt, None)`.
    ReplaceWithNone, "replace-option-with-none", Strict, Warning, ["style"],
    "`mem::replace(&mut x, None)` is what `x.take()` does"
}

impl ReplaceWithNone {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !c.path_ends_with(&["mem", "replace"]) && c.path().as_deref() != Some("replace") {
                continue;
            }
            let args: Vec<_> = c.arguments().collect();
            if args.len() == 2 && simple_name(args[1]) == Some("None") {
                cx.report(call, "`take()` replaces the option with `None`").emit();
            }
        }
    }
}
