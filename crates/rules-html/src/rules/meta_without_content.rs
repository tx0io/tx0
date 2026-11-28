//! A `meta` element with `name` or `http-equiv` but no `content`. It declares nothing.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    MetaWithoutContent,
    "meta-without-content",
    Recommended,
    ["bug"],
    "a meta element has a name but no content"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        if (meta.has("name") || meta.has("http-equiv")) && !meta.bound("content") && !meta.templated {
            at_tag(cx, &doc, meta, "the `meta` element has no `content`");
        }
    }
}
