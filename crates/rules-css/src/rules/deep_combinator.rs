//! The `/deep/` or `>>>` combinator. Browsers removed it; a selector with it matches
//! nothing.

use tx0_css::kind::SELECTOR;
use tx0_rule::Context;

use crate::syntax::collapsed;

declare!(
    DeepCombinator,
    "deep-combinator",
    Recommended,
    ["bug"],
    "a selector uses a piercing combinator that browsers removed"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(SELECTOR)
        .filter(|s| {
            let text = collapsed(*s);
            text.contains("/deep/") || text.contains(">>>")
        })
        .collect();
    for selector in found {
        cx.report(selector, "`/deep/` and `>>>` were removed from CSS").emit();
    }
}
