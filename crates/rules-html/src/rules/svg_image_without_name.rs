//! An `svg` marked `role="img"` without a name: the role tells assistive technology to
//! treat the drawing as one image, and an image needs a name from a `title` child,
//! `aria-label` or `aria-labelledby`.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SvgImageWithoutName,
    "svg-image-without-name",
    Recommended,
    ["accessibility"],
    "an SVG image has no accessible name"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, svg) in doc.named("svg") {
        if svg.lower("role").as_deref() != Some("img") || svg.templated {
            continue;
        }
        if ["aria-label", "aria-labelledby", "title"].iter().any(|a| svg.bound(a)) {
            continue;
        }
        if doc.children(index).any(|c| doc.elements[c].name == "title") {
            continue;
        }
        at_tag(
            cx,
            &doc,
            svg,
            "the SVG has `role=\"img\"` but no `title` child, `aria-label` or `aria-labelledby`",
        );
    }
}
