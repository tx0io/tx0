//! `outline: none` or `outline: 0` in a rule for `:focus` with nothing else that shows
//! focus: no other outline, border, box shadow or background. Keyboard users can no
//! longer see where they are on the page.
//!
//! A stylesheet with a rule for `:focus-visible` is left alone: removing the outline for
//! `:focus` and drawing one for `:focus-visible`, often with
//! `:focus:not(:focus-visible)`, is the way to show focus to keyboard users only.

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
    let visible = rules.iter().any(|r| {
        r.child(SELECTOR_LIST).is_some_and(|s| s.text().to_ascii_lowercase().windows(14).any(|w| w == b":focus-visible"))
    });
    if visible {
        return;
    }
    for rule in rules {
        let Some(selectors) = rule.child(SELECTOR_LIST) else { continue };
        let text = String::from_utf8_lossy(selectors.text()).to_ascii_lowercase();
        if !text.contains(":focus")
            || text.contains(":focus-visible") && !text.replace(":focus-visible", "").contains(":focus")
        {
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
