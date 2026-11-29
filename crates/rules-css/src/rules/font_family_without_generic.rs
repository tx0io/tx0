//! A font family list that does not end in a generic family such as `sans-serif`. When
//! none of the named fonts is available, the browser falls back to its default, often a
//! serif font. Icon fonts, which have no sensible fallback, are left alone.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use super::duplicate_font_name::families;
use crate::syntax::{Decl, dialect, enclosing_at_rule};

declare!(
    FontFamilyWithoutGeneric,
    "font-family-without-generic",
    Strict,
    ["smell"],
    "a font family list has no generic family to fall back to"
);

const GENERIC: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
    "emoji",
    "fangsong",
    "inherit",
    "initial",
    "unset",
    "revert",
    "revert-layer",
    "-apple-system",
    "blinkmacsystemfont",
];

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let decls: Vec<_> =
        cx.nodes_of(DECLARATION).filter_map(Decl::of).filter(|d| d.name() == "font-family").collect();
    for decl in decls {
        if decl.dynamic(dialect) || enclosing_at_rule(decl.node).as_deref() == Some("font-face") {
            continue;
        }
        let names = families(&decl.value_text());
        let icon = names.iter().any(|n| {
            n.contains("icon") || n.contains("awesome") || n.contains("glyph") || n.contains("symbol")
        });
        if !icon && !names.iter().any(|n| GENERIC.contains(&n.as_str())) {
            cx.report(decl.node, "the font list has no generic family such as `sans-serif` at its end")
                .emit();
        }
    }
}
