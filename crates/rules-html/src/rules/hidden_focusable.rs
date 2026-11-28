//! `aria-hidden="true"` on an element that takes keyboard focus. The element disappears
//! for screen readers but keyboard focus still lands on it, so users reach something they
//! are told is not there.

use tx0_rule::Context;

use super::{at_attr, focusable};
use crate::doc::Doc;

declare!(
    HiddenFocusable,
    "hidden-focusable",
    Recommended,
    ["bug", "accessibility"],
    "an element hidden from assistive technology can take focus"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.lower("aria-hidden").as_deref() != Some("true")
            || element.templated
            || element.has("inert")
        {
            continue;
        }
        if focusable(element) && !element.has("hidden") {
            let name = doc.written_name(element);
            at_attr(
                cx,
                &doc,
                element,
                "aria-hidden",
                format!("the `{name}` is hidden from screen readers but can still take focus"),
            );
        }
    }
}
