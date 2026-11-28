//! A page with more than one `h1`. A page usually has one topic, and search engines and
//! screen reader users read the `h1` as it.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SeveralTopHeadings,
    "several-top-headings",
    Strict,
    ["seo", "accessibility"],
    "a page has more than one h1 heading"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let headings: Vec<_> =
        doc.named("h1").filter(|(_, h)| !h.in_template && !h.has("hidden")).map(|(_, h)| h).collect();
    for heading in headings.iter().skip(1) {
        at_tag(cx, &doc, heading, "the page has an `h1` already");
    }
}
