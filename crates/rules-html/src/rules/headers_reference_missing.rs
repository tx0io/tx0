//! A table cell whose `headers` names an id that no element of the page has. The cell
//! loses the headers that screen readers announce with it.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    HeadersReferenceMissing,
    "headers-reference-missing",
    Recommended,
    ["bug", "accessibility"],
    "a table cell refers to a header id that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "td" | "th") || element.unknown("headers") {
            continue;
        }
        let Some(value) = element.value("headers") else { continue };
        if let Some(missing) = value.split_ascii_whitespace().find(|id| !doc.ids.contains_key(*id)) {
            at_attr(cx, &doc, element, "headers", format!("no element has the id `{missing}`"));
        }
    }
}
