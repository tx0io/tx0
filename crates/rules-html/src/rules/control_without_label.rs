//! A form control with nothing that names it: no `label` around it or pointing at it, no
//! `aria-label`, `aria-labelledby`, `title` or `placeholder`. A screen reader announces
//! only "edit text" or "combo box", and the user cannot know what to enter.
//!
//! In a part of a page, a control with an id may be labeled from another file, so only
//! whole pages are checked for those.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ControlWithoutLabel,
    "control-without-label",
    Recommended,
    ["accessibility"],
    "a form control has no label"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let mut labeled: Vec<String> = Vec::new();
    for (_, label) in doc.named("label") {
        if label.dynamic("for") || label.templated {
            return;
        }
        if let Some(target) = label.value("for") {
            labeled.push(target.to_owned());
        }
    }
    for (index, control) in doc.elements.iter().enumerate() {
        let kind = match control.name.as_str() {
            "select" | "textarea" => control.name.clone(),
            "input" => match control.input_type() {
                Some(t) if !matches!(t.as_str(), "hidden" | "submit" | "reset" | "button" | "image") => t,
                _ => continue,
            },
            _ => continue,
        };
        if control.templated
            || control.has("hidden")
            || control.lower("aria-hidden").as_deref() == Some("true")
        {
            continue;
        }
        if ["aria-label", "aria-labelledby", "title", "placeholder"].iter().any(|a| control.bound(a)) {
            continue;
        }
        if doc.ancestors(index).any(|a| doc.elements[a].name == "label") {
            continue;
        }
        match control.attr("id").map(|a| a.literal()) {
            Some(None) => continue,
            Some(Some(id)) if labeled.iter().any(|l| l == id) || !doc.whole => continue,
            _ => {}
        }
        if control.bound("id") && control.attr("id").is_none() {
            continue;
        }
        at_tag(cx, &doc, control, format!("the {kind} field has no label"));
    }
}
