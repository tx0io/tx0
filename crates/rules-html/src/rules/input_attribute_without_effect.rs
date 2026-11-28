//! An attribute on an `input` that its type ignores, such as `placeholder` on a checkbox,
//! `maxlength` on a number field or `required` on a hidden field. It does nothing, though
//! the markup suggests that it does.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InputAttributeWithoutEffect,
    "input-attribute-without-effect",
    Recommended,
    ["bug"],
    "an input attribute does not apply to the input's type"
);

const TEXTUAL: &[&str] = &["text", "search", "url", "tel", "email", "password"];
const DATES: &[&str] = &["date", "month", "week", "time", "datetime-local", "number", "range"];
const BUTTONS: &[&str] = &["submit", "image", "reset", "button"];

/// Whether an attribute applies to an input type, for the attributes whose use the
/// standard limits to some types.
fn applies(attr: &str, kind: &str) -> Option<bool> {
    let any = |list: &[&str]| list.contains(&kind);
    Some(match attr {
        "placeholder" => any(TEXTUAL) || kind == "number",
        "maxlength" | "minlength" | "pattern" | "size" => any(TEXTUAL),
        "min" | "max" | "step" => any(DATES),
        "checked" => kind == "checkbox" || kind == "radio",
        "multiple" => kind == "email" || kind == "file",
        "accept" => kind == "file",
        "required" => !any(BUTTONS) && !matches!(kind, "hidden" | "range" | "color"),
        "readonly" => {
            !any(BUTTONS) && !matches!(kind, "hidden" | "range" | "color" | "checkbox" | "radio" | "file")
        }
        _ => return None,
    })
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, input) in doc.named("input") {
        let Some(kind) = input.input_type() else { continue };
        for attr in &input.attrs {
            if applies(&attr.name, &kind) == Some(false) {
                let name = attr.raw_name.clone();
                at_attr(
                    cx,
                    &doc,
                    input,
                    &attr.name,
                    format!("`{name}` has no effect on an input of type `{kind}`"),
                );
            }
        }
    }
}
