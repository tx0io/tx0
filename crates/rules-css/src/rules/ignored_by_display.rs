//! A property that the `display` of the same block makes ineffective: `width`, `height`
//! or vertical margins on `display: inline`, and `vertical-align` on `display: block`,
//! `flex` or `grid`. The declaration does nothing. Values that only reset the property,
//! such as `auto`, are left alone.

use tx0_css::kind::BLOCK;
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
            "inline" => &[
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
