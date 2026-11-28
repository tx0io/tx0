//! A form field whose only name is its `placeholder`. The placeholder disappears as soon
//! as the user types, often has too little contrast, and is not read by every screen
//! reader.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    PlaceholderAsLabel,
    "placeholder-as-label",
    Strict,
    ["accessibility"],
    "a form field is named only by its placeholder"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let labeled: Vec<&str> = doc.named("label").filter_map(|(_, l)| l.value("for")).collect();
    for (index, control) in doc.elements.iter().enumerate() {
        if !matches!(control.name.as_str(), "input" | "textarea")
            || !control.has("placeholder")
            || control.templated
        {
            continue;
        }
        if ["aria-label", "aria-labelledby", "title"].iter().any(|a| control.bound(a)) {
            continue;
        }
        if doc.ancestors(index).any(|a| doc.elements[a].name == "label") {
            continue;
        }
        if control.value("id").is_some_and(|id| labeled.contains(&id)) || control.dynamic("id") {
            continue;
        }
        at_attr(cx, &doc, control, "placeholder", "the field is named only by its placeholder");
    }
}
