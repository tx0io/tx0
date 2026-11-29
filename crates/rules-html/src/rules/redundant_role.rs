//! A `role` that repeats the role the element has anyway, such as `<button role="button">`
//! or `<nav role="navigation">`. It changes nothing and adds noise. Lists keep
//! `role="list"`, which some browsers need when list styling is removed.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::{Doc, El};

declare!(
    RedundantRole,
    "redundant-role",
    Strict,
    ["accessibility", "style"],
    "an element repeats its own role"
);

/// The role an element has without a `role` attribute, where it does not depend on the
/// context.
fn implicit(element: &El) -> Option<&'static str> {
    Some(match element.name.as_str() {
        "a" if element.bound("href") => "link",
        "article" => "article",
        "aside" => "complementary",
        "button" => "button",
        "dialog" => "dialog",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "hr" => "separator",
        "li" => "listitem",
        "main" => "main",
        "nav" => "navigation",
        "option" => "option",
        "progress" => "progressbar",
        "table" => "table",
        "tbody" | "thead" | "tfoot" => "rowgroup",
        "td" => "cell",
        "textarea" => "textbox",
        "tr" => "row",
        "fieldset" | "details" => "group",
        "output" => "status",
        "meter" => "meter",
        "input" => match element.input_type()?.as_str() {
            "checkbox" => "checkbox",
            "radio" => "radio",
            "range" => "slider",
            "button" | "submit" | "reset" | "image" => "button",
            "number" => "spinbutton",
            _ => return None,
        },
        _ => return None,
    })
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(role) = element.lower("role") else { continue };
        if element.unknown("role") {
            continue;
        }
        if implicit(element) == Some(role.as_str()) {
            let name = doc.written_name(element);
            at_attr(cx, &doc, element, "role", format!("a `{name}` has the role `{role}` already"));
        }
    }
}
