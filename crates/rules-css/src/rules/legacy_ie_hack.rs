//! A hack for old Internet Explorer: a property prefixed with `*` or `_`, a value ending
//! in `\9` or `!ie`, or a selector starting with `* html`. No supported browser needs
//! them, and they make the stylesheet invalid.

use tx0_css::kind::{DECLARATION, SELECTOR};
use tx0_rule::Context;

use crate::syntax::{Decl, collapsed};

declare!(
    LegacyIeHack,
    "legacy-ie-hack",
    Recommended,
    ["maintainability"],
    "a stylesheet uses a hack for old Internet Explorer"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(DECLARATION).filter_map(Decl::of) {
        let property = String::from_utf8_lossy(decl.property.text());
        let property = property.trim_start();
        if property.starts_with('*') || property.starts_with('_') {
            found.push((decl.property, "a `*` or `_` before the property targets old Internet Explorer"));
            continue;
        }
        let value = decl.value_text();
        if value.ends_with("\\9") || value.ends_with("\\0") || value.contains("!ie") {
            found.push((decl.node, "the value hack targets old Internet Explorer"));
        }
    }
    for selector in cx.nodes_of(SELECTOR) {
        let text = collapsed(selector);
        if text.starts_with("* html") || text.starts_with("*+html") || text.starts_with("* + html") {
            found.push((selector, "`* html` targets old Internet Explorer"));
        }
    }
    for (node, message) in found {
        cx.report(node, message).emit();
    }
}
