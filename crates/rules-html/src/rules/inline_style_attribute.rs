//! A `style` attribute. Styles in the markup cannot be reused or overridden from a
//! stylesheet without `!important`, and a Content Security Policy has to allow
//! `unsafe-inline` for them.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InlineStyleAttribute,
    "inline-style-attribute",
    Strict,
    ["maintainability"],
    "an element is styled with a style attribute"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign {
            continue;
        }
        if element.attr("style").and_then(|a| a.literal()).is_some_and(|v| !v.trim().is_empty()) {
            at_attr(cx, &doc, element, "style", "the element is styled inline; use a class");
        }
    }
}
