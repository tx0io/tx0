//! A property that the `display` of the same block makes ineffective: `width`, `height`
//! or vertical margins on `display: inline`, and `vertical-align` on `display: block`,
//! `flex` or `grid`. The declaration does nothing. Values that only reset the property,
//! such as `auto`, are left alone. Replaced elements, such as `img` and `input`, take a
//! width, a height and margins also when inline, so a rule whose selector names one is
//! left alone too.

use tx0_css::kind::{BLOCK, SELECTOR, SELECTOR_LIST};
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    IgnoredByDisplay,
    "ignored-by-display",
    Recommended,
    ["bug"],
    "a property has no effect with the display value of the same rule"
);

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let decls: Vec<_> = declarations(block).collect();
        let Some(display) = decls.iter().rev().find(|d| d.name() == "display") else { continue };
        let value = display.value_text().to_ascii_lowercase();
        let ignored: &[&str] = match value.as_str() {
            "inline" if !selects_replaced(block) => &[
                "width",
                "height",
                "margin-top",
                "margin-bottom",
                "min-width",
                "max-width",
                "min-height",
                "max-height",
                "overflow",
            ],
            "block" | "flex" | "grid" | "table" => &["vertical-align"],
            _ => continue,
        };
        if decls.iter().any(|d| d.name() == "float" || d.name() == "position") {
            continue;
        }
        for decl in &decls {
            let name = decl.name();
            let reset = matches!(
                decl.value_text().to_ascii_lowercase().as_str(),
                "auto" | "initial" | "unset" | "inherit" | "revert" | "none" | "visible"
            );
            if ignored.contains(&name.as_str()) && !reset {
                cx.report(decl.node, format!("`{name}` has no effect on an element with `display: {value}`"))
                    .label(display.node, "the display")
                    .emit();
            }
        }
    }
}

/// Elements whose content is outside the document's formatting, which take a size and
/// margins whatever their `display`.
const REPLACED: [&str; 14] = [
    "img", "input", "video", "iframe", "canvas", "embed", "object", "select", "textarea", "button", "svg",
    "audio", "picture", "meter",
];

/// Whether a selector of the rule around `block` applies to a replaced element, by the
/// element name of its last compound, as `img`, `a > img.icon` or `input[type=text]`.
fn selects_replaced(block: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(list) = block.parent().and_then(|rule| rule.child(SELECTOR_LIST)) else { return false };
    list.children().filter(|s| s.kind() == SELECTOR).any(|selector| {
        let text = String::from_utf8_lossy(selector.text()).to_ascii_lowercase();
        let compound =
            text.rsplit(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~')).next().unwrap_or("");
        let name: String = compound.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        REPLACED.contains(&name.as_str())
    })
}
