//! A selector that ends in `*` after a combinator, as `.nav *`. Browsers match selectors
//! from the right, so the rule is tested against every element of the page.

use tx0_css::kind::{SELECTOR, STAR};
use tx0_rule::Context;

declare!(
    UniversalKeySelector,
    "universal-key-selector",
    Strict,
    ["performance"],
    "a selector ends in the universal selector after a combinator"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(SELECTOR)
        .filter(|s| {
            let tokens: Vec<_> = s.tokens().collect();
            tokens.len() > 1
                && tokens.last().is_some_and(|t| t.kind() == STAR && s.token_parent(t.id()) == Some(*s))
        })
        .collect();
    for selector in found {
        cx.report(selector, "the selector is tested against every element").emit();
    }
}
