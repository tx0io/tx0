//! An `id` that is empty or holds whitespace. Such an id cannot be referenced by a
//! fragment, a label or a selector.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(InvalidId, "invalid-id", Default, ["bug"], "an id is empty or holds whitespace");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(attr) = element.attr("id") else { continue };
        let Some(id) = attr.literal() else { continue };
        if attr.value.is_none() || element.templated {
            continue;
        }
        if id.is_empty() {
            at_attr(cx, &doc, element, "id", "the `id` is empty");
        } else if id.contains(|c: char| c.is_ascii_whitespace()) {
            at_attr(
                cx,
                &doc,
                element,
                "id",
                format!("the id `{id}` holds whitespace and cannot be referenced"),
            );
        }
    }
}
