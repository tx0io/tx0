//! A `button` with a `type` other than `submit`, `reset` or `button`. Browsers treat it
//! as `submit`, so a button meant to do something else sends the form.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    UnknownButtonType,
    "unknown-button-type",
    Default,
    ["bug"],
    "a button has a type that does not exist and submits the form"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, button) in doc.named("button") {
        if button.unknown("type") {
            continue;
        }
        let Some(kind) = button.lower("type") else { continue };
        if !matches!(kind.as_str(), "submit" | "reset" | "button") {
            at_attr(
                cx,
                &doc,
                button,
                "type",
                format!("`type=\"{kind}\"` does not exist; the button submits the form"),
            );
        }
    }
}
