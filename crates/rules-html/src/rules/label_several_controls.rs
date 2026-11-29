//! A `label` around more than one form control. A label names one control; the others
//! stay without a name, and clicking the label focuses only the first.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    LabelSeveralControls,
    "label-several-controls",
    Strict,
    ["accessibility"],
    "a label wraps more than one form control"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, label) in doc.named("label") {
        let controls = (index + 1..label.end)
            .filter(|&i| {
                let e = &doc.elements[i];
                matches!(e.name.as_str(), "select" | "textarea")
                    || e.name == "input" && e.input_type().is_some_and(|t| t != "hidden")
            })
            .count();
        if controls > 1 {
            at_tag(cx, &doc, label, format!("the label wraps {controls} form controls but names only one"));
        }
    }
}
