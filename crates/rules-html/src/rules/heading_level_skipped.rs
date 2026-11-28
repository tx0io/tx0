//! A heading that goes down more than one level from the one before it, as an `h2`
//! followed by an `h4`. Screen reader users move through a page by its headings, and a
//! missing level reads as a part of the outline that is not there.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    HeadingLevelSkipped,
    "heading-level-skipped",
    Recommended,
    ["accessibility"],
    "a heading skips a level below the heading before it"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let mut previous: Option<u8> = None;
    for element in &doc.elements {
        let Some(level) = element.heading_level() else { continue };
        if element.in_template || element.foreign || element.has("role") {
            continue;
        }
        if let Some(before) = previous
            && level > before + 1
        {
            at_tag(cx, &doc, element, format!("an `h{level}` follows an `h{before}`, skipping a level"));
        }
        previous = Some(level);
    }
}
