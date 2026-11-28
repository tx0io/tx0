//! A selector with more compound parts than the parameter `max`, 4 by default, as
//! `.a .b .c .d .e`. It ties styles to the exact structure of the markup and is hard to
//! override.

use tx0_css::kind::{GT, PLUS, SELECTOR, TILDE};
use tx0_rule::Context;

declare!(
    SelectorDepth,
    "selector-depth",
    Strict,
    ["maintainability"],
    "a selector has more compound parts than the configured maximum",
    [("max", 4, "the most compound parts a selector may have")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let mut found = Vec::new();
    for selector in cx.nodes_of(SELECTOR) {
        let mut parts = 0;
        let mut previous_combinator = true;
        for token in selector.tokens() {
            if selector.token_parent(token.id()) != Some(selector) {
                continue;
            }
            let combinator = [GT, PLUS, TILDE].contains(&token.kind());
            if combinator {
                previous_combinator = true;
                continue;
            }
            if previous_combinator || token.leading_trivia().next().is_some() {
                parts += 1;
            }
            previous_combinator = false;
        }
        if parts > max {
            found.push((selector, parts));
        }
    }
    for (selector, parts) in found {
        cx.report(selector, format!("the selector has {parts} parts, more than {max}")).emit();
    }
}
