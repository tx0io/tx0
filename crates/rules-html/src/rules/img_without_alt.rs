//! An `img` without `alt`: screen readers announce the file name or nothing, and the image
//! is missing when it does not load. Decorative images take `alt=""`. An image named by
//! `aria-label` or `aria-labelledby` has a text alternative and is left alone, and so are
//! tags whose attributes come from template code.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ImgWithoutAlt,
    "img-without-alt",
    Default,
    ["bug", "accessibility"],
    "an image has no text alternative"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, img) in doc.named("img") {
        if img.unknown("alt") || img.bound("alt") || img.bound("aria-label") || img.bound("aria-labelledby") {
            continue;
        }
        at_tag(
            cx,
            &doc,
            img,
            "the image has no `alt` text; describe it, or write `alt=\"\"` if it is decorative",
        );
    }
}
