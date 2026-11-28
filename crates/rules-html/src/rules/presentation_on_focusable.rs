//! `role="presentation"` or `role="none"` on an element that takes focus. Browsers ignore
//! the role on focusable elements, so the element keeps its own role while the markup says
//! the opposite.

use tx0_rule::Context;

use super::{at_attr, focusable};
use crate::doc::Doc;

declare!(
    PresentationOnFocusable,
    "presentation-on-focusable",
    Recommended,
    ["bug", "accessibility"],
    "an element that takes focus is marked as presentational"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(role) = element.lower("role") else { continue };
        let first = role.split_ascii_whitespace().next().unwrap_or("");
        if (first == "presentation" || first == "none") && focusable(element) && !element.templated {
            let name = doc.written_name(element);
            at_attr(
                cx,
                &doc,
                element,
                "role",
                format!("`role=\"{first}\"` is ignored on a focusable `{name}`"),
            );
        }
    }
}
