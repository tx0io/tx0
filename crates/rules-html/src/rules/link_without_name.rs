//! A link with no name: no text, no named image inside, and no `aria-label`,
//! `aria-labelledby` or `title`. A screen reader reads out its address, or nothing.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LinkWithoutName,
    "link-without-name",
    Recommended,
    ["accessibility"],
    "a link has no accessible name"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    for (index, link) in doc.named("a") {
        if !link.bound("href")
            || link.in_template
            || link.lower("aria-hidden").as_deref() == Some("true")
            || link.has("hidden")
        {
            continue;
        }
        if link.lower("tabindex").as_deref() == Some("-1") {
            continue;
        }
        if doc.accessible_name(index).is_some_and(|n| n.is_empty()) {
            at_tag(cx, &doc, link, "the link has no text and no `aria-label`");
        }
    }
}
