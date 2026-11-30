//! `outline: none` or `outline: 0` in a rule for `:focus` with nothing else that shows
//! focus: no other outline, border, box shadow or background. Keyboard users can no
//! longer see where they are on the page.
//!
//! Removing the outline for `:focus` and drawing one for `:focus-visible` is the way to show
//! focus to keyboard users only. So a rule is left alone when its selector names
//! `:focus-visible` too, as `:focus:not(:focus-visible)`, or when the stylesheet has a rule
//! for `:focus-visible` on the same element, or on every element.

use tx0_css::kind::{BLOCK, RULE, SELECTOR_LIST};
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    FocusOutlineRemoved,
    "focus-outline-removed",
    Recommended,
    ["accessibility"],
    "the focus outline is removed with nothing to replace it"
);

fn check(cx: &mut Context<'_>) {
    let rules: Vec<_> = cx.nodes_of(RULE).collect();
    // The elements that a rule for `:focus-visible` gives a focus style.
    let visible: std::collections::HashSet<String> = rules
        .iter()
        .filter_map(|r| r.child(SELECTOR_LIST))
        .map(|s| String::from_utf8_lossy(s.text()).to_ascii_lowercase())
        .filter(|t| t.contains(":focus-visible"))
        .flat_map(|t| t.split(',').map(element).collect::<Vec<_>>())
        .collect();
    for rule in rules {
        let Some(selectors) = rule.child(SELECTOR_LIST) else { continue };
        let text = String::from_utf8_lossy(selectors.text()).to_ascii_lowercase();
        if !text.contains(":focus") || text.contains(":focus-visible") {
            continue;
        }
        let shown = |selector: &str| {
            let key = element(selector);
            visible.contains(&key) || visible.contains("") || visible.contains("*")
        };
        if text.split(',').filter(|s| s.contains(":focus")).all(shown) {
            continue;
        }
        let Some(block) = rule.child(BLOCK) else { continue };
        let decls: Vec<_> = declarations(block).collect();
        let removed = decls.iter().find(|d| {
            d.name() == "outline" && matches!(d.value_text().to_ascii_lowercase().as_str(), "none" | "0")
        });
        let Some(removed) = removed else { continue };
        let replaced = decls.iter().any(|d| {
            let name = d.name();
            name.starts_with("box-shadow")
                || name.starts_with("border")
                || name.starts_with("background")
                || name.starts_with("text-decoration")
                || name.starts_with("outline-")
                || name == "color"
                || name.starts_with("--")
        });
        if !replaced && !block.children().any(|c| c.kind() == RULE) {
            cx.report(removed.node, "the focus outline is removed and nothing else shows focus").emit();
        }
    }
}

/// A selector without its focus pseudo-classes, as the element it styles: `.btn:focus` and
/// `.btn:focus-visible` both give `.btn`.
fn element(selector: &str) -> String {
    let without =
        selector.replace(":not(:focus-visible)", "").replace(":focus-visible", "").replace(":focus", "");
    without.split_whitespace().collect::<Vec<_>>().join(" ")
}
