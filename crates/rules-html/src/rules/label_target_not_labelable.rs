//! A `label` whose `for` names an element that cannot be labeled, such as a `div` or a
//! hidden input. Only form controls, `meter`, `output` and `progress` take labels; for
//! anything else the label has no effect.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    LabelTargetNotLabelable,
    "label-target-not-labelable",
    Default,
    ["bug", "accessibility"],
    "a label points at an element that cannot be labeled"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    for (_, label) in doc.named("label") {
        if label.unknown("for") {
            continue;
        }
        let Some(target) = label.value("for") else { continue };
        let Some([index]) = doc.ids.get(target).map(Vec::as_slice) else { continue };
        let element = &doc.elements[*index];
        let labelable = match element.name.as_str() {
            "button" | "meter" | "output" | "progress" | "select" | "textarea" => true,
            "input" => element.input_type().is_none_or(|t| t != "hidden"),
            name => name.contains('-') || element.templated || element.foreign,
        };
        if !labelable {
            let name = doc.written_name(element);
            at_attr(
                cx,
                &doc,
                label,
                "for",
                format!("the label points at a `{name}`, which cannot be labeled"),
            );
        }
    }
}
