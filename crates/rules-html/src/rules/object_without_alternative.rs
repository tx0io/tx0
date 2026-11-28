//! An `object` with no fallback content and no name: when the embedded resource cannot be
//! shown or read, nothing is left of it.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ObjectWithoutAlternative,
    "object-without-alternative",
    Recommended,
    ["accessibility"],
    "an embedded object has no fallback content or name"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, object) in doc.named("object") {
        if object.templated || object.lower("aria-hidden").as_deref() == Some("true") || object.has("hidden")
        {
            continue;
        }
        let fallback = doc.children(index).any(|c| doc.elements[c].name != "param");
        if fallback || doc.accessible_name(index).is_none_or(|n| !n.is_empty()) {
            continue;
        }
        at_tag(cx, &doc, object, "the `object` has no fallback content and no `aria-label` or `title`");
    }
}
