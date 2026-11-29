//! An `input` with a `type` the standard does not define, such as `type="integer"` or the
//! obsolete `datetime`. Browsers show a plain text field instead, without the keyboard,
//! picker or validation that was meant.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    UnknownInputType,
    "unknown-input-type",
    Recommended,
    ["bug"],
    "an input has a type that does not exist"
);

const TYPES: &[&str] = &[
    "button",
    "checkbox",
    "color",
    "date",
    "datetime-local",
    "email",
    "file",
    "hidden",
    "image",
    "month",
    "number",
    "password",
    "radio",
    "range",
    "reset",
    "search",
    "submit",
    "tel",
    "text",
    "time",
    "url",
    "week",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, input) in doc.named("input") {
        let Some(kind) = input.input_type() else { continue };
        if TYPES.contains(&kind.as_str()) || !input.has("type") {
            continue;
        }
        let hint = if kind == "datetime" { "; it was replaced by `datetime-local`" } else { "" };
        at_attr(
            cx,
            &doc,
            input,
            "type",
            format!("`type=\"{kind}\"` does not exist and shows a text field{hint}"),
        );
    }
}
