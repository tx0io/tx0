//! A `ul` or `ol` with a child other than `li`, `script` or `template`. Screen readers
//! count and announce list items; anything else in a list is skipped or breaks the count.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ListChildNotItem,
    "list-child-not-item",
    Recommended,
    ["bug", "accessibility"],
    "a list holds an element that is not a list item"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, list) in doc.elements.iter().enumerate() {
        if !matches!(list.name.as_str(), "ul" | "ol") || list.templated || list.bound("role") {
            continue;
        }
        for child in doc.children(index) {
            let element = &doc.elements[child];
            if matches!(element.name.as_str(), "li" | "script" | "template")
                || element.name.contains('-')
                || element.templated
            {
                continue;
            }
            if element.bound("role") {
                continue;
            }
            let (name, outer) = (doc.written_name(element), doc.written_name(list));
            at_tag(cx, &doc, element, format!("a `{name}` directly inside a `{outer}` is not a list item"));
        }
    }
}
