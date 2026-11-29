use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The compiler inlines small functions on its own and weighs code size against speed.
    /// `#[inline(always)]` forces it even where that bloats callers; `#[inline]` is a hint and
    /// usually enough. Measurements are the way to justify `always`.
    InlineAlways, "inline-always", Strict, Warning, ["performance"],
    "`#[inline(always)]` overrides the compiler's inlining decisions, which usually makes code larger and not faster"
}

impl InlineAlways {
    fn run(cx: &mut Context<'_>) {
        for attr in cx.nodes_of(ATTR) {
            if path_text(attr) != "inline" {
                continue;
            }
            if attr.descendants().any(|d| d.kind() == TOKEN_TREE && cx.text_of(d).contains("always")) {
                cx.report(attr, "`#[inline(always)]` forces inlining whatever it costs").emit();
            }
        }
    }
}
