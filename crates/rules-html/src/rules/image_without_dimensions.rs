//! An `img` without `width` and `height`. The browser does not know how much space to keep
//! for it, so the page jumps when the image arrives, which counts against the layout
//! stability that search engines measure.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ImageWithoutDimensions,
    "image-without-dimensions",
    Strict,
    ["performance"],
    "an image has no width and height"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, img) in doc.named("img") {
        if img.templated || img.bound("width") || img.bound("height") || img.has("style") {
            continue;
        }
        at_tag(cx, &doc, img, "the image has no `width` and `height`, so the page shifts when it loads");
    }
}
