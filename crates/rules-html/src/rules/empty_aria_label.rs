//! An `aria-label` or `aria-labelledby` that is empty. It names nothing, and the element
//! may lose the name it would have had from its content.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    EmptyAriaLabel,
    "empty-aria-label",
    Recommended,
    ["bug", "accessibility"],
    "an aria label attribute is empty"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for name in ["aria-label", "aria-labelledby"] {
            let Some(attr) = element.attr(name) else { continue };
            if attr.value.is_some()
                && attr.literal().is_some_and(|v| v.trim().is_empty())
                && !element.dynamic(name)
            {
                at_attr(cx, &doc, element, name, format!("`{name}` is empty"));
            }
        }
    }
}
