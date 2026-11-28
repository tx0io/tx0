//! A single-choice `select` with more than one `option` marked `selected`. Only the last
//! one is selected, so the others look chosen in the markup but are not.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    SeveralSelectedOptions,
    "several-selected-options",
    Default,
    ["bug"],
    "a single-choice select marks several options as selected"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, select) in doc.named("select") {
        if select.bound("multiple") || select.templated {
            continue;
        }
        let selected: Vec<usize> = (index + 1..select.end)
            .filter(|&i| {
                doc.elements[i].name == "option"
                    && doc.elements[i].has("selected")
                    && !doc.elements[i].templated
            })
            .collect();
        if let [first, rest @ ..] = selected.as_slice() {
            for &other in rest {
                cx.report(
                    doc.tag(&doc.elements[other]),
                    "another option is selected already; only one can be",
                )
                .label(doc.tag(&doc.elements[*first]), "also selected")
                .emit();
            }
        }
    }
}
