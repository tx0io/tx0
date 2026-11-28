//! A `details` element whose first child is not a `summary`. The browser then shows a
//! generic "Details" label as the toggle, which says nothing about what opens.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    DetailsWithoutSummary,
    "details-without-summary",
    Recommended,
    ["accessibility"],
    "a disclosure widget has no summary"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, details) in doc.named("details") {
        if details.templated {
            continue;
        }
        let first =
            doc.children(index).find(|&c| !matches!(doc.elements[c].name.as_str(), "script" | "template"));
        let first_name = first.map(|c| doc.elements[c].name.as_str());
        if first_name != Some("summary") && !first_name.is_some_and(|n| n.contains('-')) {
            at_tag(cx, &doc, details, "the `details` element does not start with a `summary`");
        }
    }
}
