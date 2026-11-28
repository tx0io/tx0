//! An `area` of an image map that links somewhere without `alt`: the region has no name,
//! so a screen reader user cannot tell the links of the map apart.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    AreaWithoutAlt,
    "area-without-alt",
    Default,
    ["bug", "accessibility"],
    "a linked region of an image map has no text alternative"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, area) in doc.named("area") {
        if !area.bound("href")
            || area.unknown("alt")
            || area.bound("alt")
            || area.bound("aria-label")
            || area.bound("aria-labelledby")
        {
            continue;
        }
        at_tag(cx, &doc, area, "the linked `area` has no `alt` text");
    }
}
