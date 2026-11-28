//! `<a name="...">` as a fragment target. The `name` attribute on links is obsolete; an
//! `id` on the element itself does the same, and on the element the link should lead to.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    AnchorName,
    "anchor-name",
    Strict,
    ["maintainability"],
    "a link uses the obsolete name attribute as a fragment target"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, a) in doc.named("a") {
        if a.has("name") && !a.templated {
            at_attr(cx, &doc, a, "name", "`name` on a link is obsolete; put an `id` on the target element");
        }
    }
}
