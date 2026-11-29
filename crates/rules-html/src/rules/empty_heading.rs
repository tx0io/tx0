//! A heading with no text and no named image: it shows up in the outline that screen
//! reader users navigate by, with nothing to read.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(EmptyHeading, "empty-heading", Recommended, ["accessibility"], "a heading has no content");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, element) in doc.elements.iter().enumerate() {
        let Some(level) = element.heading_level() else { continue };
        if element.in_template
            || element.has("hidden")
            || element.lower("aria-hidden").as_deref() == Some("true")
        {
            continue;
        }
        if doc.accessible_name(index).is_some_and(|n| n.is_empty()) && !doc.templated {
            at_tag(cx, &doc, element, format!("the `h{level}` heading is empty"));
        }
    }
}
