//! A `title` element without text: the page is listed as untitled in tabs, history and
//! search results, and a screen reader has no name to announce.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    EmptyPageTitle,
    "empty-page-title",
    Default,
    ["bug", "accessibility"],
    "the title of a page is empty"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, title) in doc.named("title") {
        if title.foreign || title.in_template || !doc.whole {
            continue;
        }
        if doc.text(index).is_empty() {
            at_tag(cx, &doc, title, "the page title is empty");
        }
    }
}
