//! An id selector qualified with an element, as `div#main`. An id is unique already; the
//! element only raises specificity and ties the rule to the markup.

use tx0_css::kind::{HASH, IDENT, SELECTOR};
use tx0_rule::Context;

use crate::syntax::glued;

declare!(
    QualifiedIdSelector,
    "qualified-id-selector",
    Strict,
    ["maintainability"],
    "an id selector is qualified with an element name"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for selector in cx.nodes_of(SELECTOR) {
        let tokens: Vec<_> = selector.child_tokens().collect();
        for pair in tokens.windows(2) {
            if pair[0].kind() == IDENT && pair[1].kind() == HASH && glued(pair[1]) {
                found.push(selector);
            }
        }
    }
    for selector in found {
        cx.report(selector, "an id is unique; the element name before it only raises specificity").emit();
    }
}
