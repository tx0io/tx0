//! `content` with a string in a rule whose selectors have no `::before`, `::after` or
//! `::marker`. On ordinary elements a string in `content` does nothing.

use tx0_css::kind::{BLOCK, RULE, SELECTOR_LIST, STRING};
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    ContentOnElement,
    "content-on-element",
    Recommended,
    ["bug"],
    "content with text is set on a rule that targets no pseudo-element"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for rule in cx.nodes_of(RULE) {
        let Some(selectors) = rule.child(SELECTOR_LIST) else { continue };
        let text = String::from_utf8_lossy(selectors.text()).to_ascii_lowercase();
        let pseudo = [
            "before",
            "after",
            "marker",
            "placeholder",
            "backdrop",
            "selection",
            "first-letter",
            "first-line",
            "scroll-marker",
            "column",
            "&",
            "@{",
            "#{",
            "%",
        ]
        .iter()
        .any(|p| text.contains(p));
        if pseudo || text.contains("::") {
            continue;
        }
        let Some(block) = rule.child(BLOCK) else { continue };
        if block.children().any(|c| c.kind() == RULE) {
            continue;
        }
        for decl in declarations(block) {
            if decl.name() == "content" && matches!(decl.parts().as_slice(), [p] if p.kind() == STRING) {
                found.push(decl.node);
            }
        }
    }
    for node in found {
        cx.report(node, "text in `content` shows only on `::before`, `::after` and `::marker`").emit();
    }
}
