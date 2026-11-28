//! A `dt` or `dd` that is not in a `dl`, directly or through a `div` that groups a term
//! with its descriptions. It is not announced as part of a description list.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    TermOutsideDescriptionList,
    "term-outside-description-list",
    Recommended,
    ["bug", "accessibility"],
    "a description list term or description is not inside a description list"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "dt" | "dd") || element.bound("role") {
            continue;
        }
        let Some(parent_index) = element.parent else { continue };
        let parent = &doc.elements[parent_index];
        let in_list = match parent.name.as_str() {
            "dl" | "template" | "slot" => true,
            "div" => parent.parent.is_none_or(|g| doc.elements[g].name == "dl" || doc.elements[g].templated),
            name => name.contains('-') || parent.templated || parent.bound("role"),
        };
        if !in_list {
            let (name, outer) = (doc.written_name(element), doc.written_name(parent));
            at_tag(cx, &doc, element, format!("the `{name}` is inside a `{outer}`, not a `dl`"));
        }
    }
}
