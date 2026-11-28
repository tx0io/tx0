//! `aria-hidden="true"` on `body`: the whole page disappears for screen readers.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    HiddenBody,
    "hidden-body",
    Default,
    ["bug", "accessibility"],
    "the body of a page is hidden from assistive technology"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, body) in doc.named("body") {
        if body.lower("aria-hidden").as_deref() == Some("true") {
            at_attr(
                cx,
                &doc,
                body,
                "aria-hidden",
                "`aria-hidden` on `body` hides the whole page from screen readers",
            );
        }
    }
}
