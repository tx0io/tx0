//! A class selector qualified with an element name, as `div.card`. It ties the rule to
//! the markup and raises specificity for no gain.

use tx0_css::kind::{DOT, IDENT, SELECTOR};
use tx0_rule::Context;

use crate::syntax::glued;

declare!(
    QualifiedClassSelector,
    "qualified-class-selector",
    Strict,
    ["maintainability"],
    "a class selector is qualified with an element name"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for selector in cx.nodes_of(SELECTOR) {
        let tokens: Vec<_> = selector.child_tokens().collect();
        let qualified = tokens.windows(2).enumerate().any(|(i, pair)| {
            pair[0].kind() == IDENT
                && pair[1].kind() == DOT
                && glued(pair[1])
                && (i == 0 || !glued(pair[0]) || tokens[i - 1].kind() != DOT)
        });
        if qualified {
            found.push(selector);
        }
    }
    for selector in found {
        cx.report(selector, "the element name before the class only raises specificity").emit();
    }
}
