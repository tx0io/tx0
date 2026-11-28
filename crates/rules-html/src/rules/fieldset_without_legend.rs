//! A `fieldset` without a `legend`: the group of controls has no name, so a screen reader
//! user does not hear what the controls inside belong to.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    FieldsetWithoutLegend,
    "fieldset-without-legend",
    Strict,
    ["accessibility"],
    "a group of form controls has no legend"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, fieldset) in doc.named("fieldset") {
        if fieldset.templated || fieldset.bound("aria-label") || fieldset.bound("aria-labelledby") {
            continue;
        }
        if !doc.children(index).any(|c| doc.elements[c].name == "legend") {
            at_tag(cx, &doc, fieldset, "the `fieldset` has no `legend`");
        }
    }
}
