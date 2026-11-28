//! The same selector written as two rules at the same level of a stylesheet, outside each
//! other. The declarations are split across two places, and the later one overrides the
//! earlier where they overlap.

use tx0_css::kind::{AT_RULE, BLOCK, RULE, SELECTOR_LIST, STYLESHEET};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::collapsed;

declare!(
    DuplicateSelector,
    "duplicate-selector",
    Recommended,
    ["smell"],
    "a selector is written as a rule twice at the same level"
);

fn check(cx: &mut Context<'_>) {
    let mut containers: Vec<SyntaxNode<'_>> = cx.nodes_of(STYLESHEET).collect();
    containers.extend(
        cx.nodes_of(BLOCK).filter(|b| b.parent().is_some_and(|p| p.kind() == AT_RULE || p.kind() == RULE)),
    );
    for container in containers {
        let mut seen: std::collections::BTreeMap<String, SyntaxNode<'_>> = std::collections::BTreeMap::new();
        for rule in container.children().filter(|c| c.kind() == RULE) {
            let Some(selectors) = rule.child(SELECTOR_LIST) else { continue };
            let mut parts: Vec<String> =
                collapsed(selectors).split(',').map(|s| s.trim().to_owned()).collect();
            parts.sort();
            let key = parts.join(",");
            if key.is_empty() || key.contains("#{") || key.contains("@{") {
                continue;
            }
            if let Some(first) = seen.get(&key) {
                cx.report(selectors, format!("`{key}` has a rule above already"))
                    .label(*first, "the first rule")
                    .emit();
            } else {
                seen.insert(key, selectors);
            }
        }
    }
}
