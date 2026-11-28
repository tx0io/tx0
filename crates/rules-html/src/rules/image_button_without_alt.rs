//! An `<input type="image">` without `alt`: the button is an image, and without a text
//! alternative it has no name, so nobody who cannot see it knows what it does.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ImageButtonWithoutAlt,
    "image-button-without-alt",
    Default,
    ["bug", "accessibility"],
    "an image button has no text alternative"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, input) in doc.named("input") {
        if input.input_type().as_deref() != Some("image") || input.unknown("alt") {
            continue;
        }
        if ["alt", "aria-label", "aria-labelledby", "title"].iter().any(|a| input.bound(a)) {
            continue;
        }
        at_tag(cx, &doc, input, "the image button has no `alt` text saying what it does");
    }
}
