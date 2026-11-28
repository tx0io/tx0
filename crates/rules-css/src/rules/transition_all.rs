//! `transition: all` or `transition-property: all`. Every property that changes is
//! animated, including ones that make the browser lay out the page again.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(TransitionAll, "transition-all", Strict, ["performance"], "a transition animates every property");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| matches!(d.name().as_str(), "transition" | "transition-property"))
        .filter(|d| d.value_text().to_ascii_lowercase().split([' ', ',']).any(|w| w == "all"))
        .collect();
    for decl in found {
        cx.report(decl.node, "the transition animates every property; name the ones that change").emit();
    }
}
