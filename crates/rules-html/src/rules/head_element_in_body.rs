//! A `title`, `base` or `meta` element inside `body`. They belong in the head; in the body,
//! browsers ignore `base` and the `title`, and most `meta` elements.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    HeadElementInBody,
    "head-element-in-body",
    Recommended,
    ["bug"],
    "an element that belongs in the head is in the body"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, element) in doc.elements.iter().enumerate() {
        let misplaced = match element.name.as_str() {
            "title" => !element.foreign,
            "base" => true,
            "meta" => !element.has("itemprop") && !element.has("property"),
            _ => false,
        };
        if !misplaced || !doc.ancestors(index).any(|a| doc.elements[a].name == "body") {
            continue;
        }
        if doc
            .ancestors(index)
            .any(|a| matches!(doc.elements[a].name.as_str(), "svg" | "template" | "noscript"))
        {
            continue;
        }
        let name = doc.written_name(element);
        at_tag(cx, &doc, element, format!("a `{name}` in the body is ignored; move it into the head"));
    }
}
