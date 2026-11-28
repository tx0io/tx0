//! An element given a widget role without the state the role needs: a `checkbox` without
//! `aria-checked`, a `slider` without `aria-valuenow`, a `combobox` without
//! `aria-expanded`. Assistive technology cannot tell the user the widget's state. Native
//! elements that carry the state themselves, such as `<input type="checkbox">`, are left
//! alone.

use tx0_rule::Context;

use super::aria::REQUIRED_STATES;
use super::at_attr;
use crate::doc::Doc;

declare!(
    RoleMissingState,
    "role-missing-state",
    Recommended,
    ["bug", "accessibility"],
    "an element with a widget role lacks a state the role requires"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.templated || element.unknown("role") {
            continue;
        }
        let Some(role) = element.lower("role") else { continue };
        let Some(first) = role.split_ascii_whitespace().next() else { continue };
        let Some((_, states)) = REQUIRED_STATES.iter().find(|(r, _)| *r == first) else { continue };
        let native = match element.name.as_str() {
            "input" => matches!(element.input_type().as_deref(), Some("checkbox" | "radio" | "range")),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => true,
            _ => false,
        };
        if native {
            continue;
        }
        if let Some(missing) = states.iter().find(|s| !element.bound(s)) {
            at_attr(cx, &doc, element, "role", format!("the role `{first}` needs `{missing}`"));
        }
    }
}
