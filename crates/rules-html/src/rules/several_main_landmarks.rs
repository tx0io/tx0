//! More than one visible `main` element in a page. A page has one main region; assistive
//! technology jumps to the first and cannot tell which one is meant. Other `main` elements
//! must carry `hidden`.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SeveralMainLandmarks,
    "several-main-landmarks",
    Recommended,
    ["bug", "accessibility"],
    "a page has more than one visible main element"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated || !doc.whole {
        return;
    }
    let mut visible =
        doc.named("main").filter(|(_, m)| !m.has("hidden") && !m.in_template && !m.templated).map(|(_, m)| m);
    let Some(_) = visible.next() else { return };
    let rest: Vec<_> = visible.collect();
    for main in rest {
        at_tag(cx, &doc, main, "the page has a visible `main` element already");
    }
}
