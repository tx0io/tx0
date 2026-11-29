//! A `label` whose `for` names an id that no element of the page has: the label labels
//! nothing, clicking it focuses nothing, and the control it was meant for has no name.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    LabelTargetMissing,
    "label-target-missing",
    Recommended,
    ["bug", "accessibility"],
    "a label points at an id that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    for (_, label) in doc.named("label") {
        if label.in_template || label.unknown("for") {
            continue;
        }
        let Some(target) = label.value("for") else { continue };
        if !target.is_empty() && !doc.ids.contains_key(target) {
            at_attr(cx, &doc, label, "for", format!("no element has the id `{target}`"));
        }
    }
}
