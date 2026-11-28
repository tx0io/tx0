//! An `li` whose parent is not a list: `ul`, `ol` or `menu`. Screen readers do not announce
//! it as part of a list, and the HTML content model does not allow it.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ListItemOutsideList,
    "list-item-outside-list",
    Recommended,
    ["bug", "accessibility"],
    "a list item is not inside a list"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, li) in doc.named("li") {
        let Some(parent) = li.parent.map(|p| &doc.elements[p]) else { continue };
        if matches!(parent.name.as_str(), "ul" | "ol" | "menu" | "template" | "slot")
            || parent.name.contains('-')
        {
            continue;
        }
        if parent.foreign || parent.templated || parent.bound("role") || li.bound("role") {
            continue;
        }
        let name = doc.written_name(parent);
        at_tag(cx, &doc, li, format!("the list item is inside a `{name}`, not a list"));
    }
}
