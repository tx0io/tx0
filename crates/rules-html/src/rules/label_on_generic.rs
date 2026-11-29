//! `aria-label` on a `div` or `span` without a role. ARIA does not allow naming generic
//! elements, and most screen readers do not read the label.

use tx0_rule::Context;

use super::{at_attr, focusable};
use crate::doc::Doc;

declare!(
    LabelOnGeneric,
    "label-on-generic",
    Strict,
    ["accessibility"],
    "a generic element is named with an aria label"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "div" | "span" | "p" | "b" | "i")
            || element.bound("role")
            || focusable(element)
        {
            continue;
        }
        for name in ["aria-label", "aria-labelledby"] {
            if element.has(name) {
                let tag = doc.written_name(element);
                at_attr(cx, &doc, element, name, format!("`{name}` on a `{tag}` without a role is not read"));
            }
        }
    }
}
