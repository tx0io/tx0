//! A button with no name: no text, no named image inside, and no `aria-label`,
//! `aria-labelledby` or `title`. Icon buttons are the usual case; a screen reader
//! announces just "button".

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ButtonWithoutName,
    "button-without-name",
    Recommended,
    ["bug", "accessibility"],
    "a button has no accessible name"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    for (index, element) in doc.elements.iter().enumerate() {
        let button = element.name == "button"
            || element.name == "input" && element.input_type().as_deref() == Some("button");
        if !button
            || element.in_template
            || element.lower("aria-hidden").as_deref() == Some("true")
            || element.has("hidden")
        {
            continue;
        }
        if doc.accessible_name(index).is_some_and(|n| n.is_empty()) {
            at_tag(cx, &doc, element, "the button has no text and no `aria-label`");
        }
    }
}
