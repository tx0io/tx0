//! A `role` value that WAI-ARIA does not define. The browser ignores it and keeps the
//! element's own role, so the widget is announced as something else.

use tx0_rule::Context;

use super::aria::{ABSTRACT_ROLES, ROLES, listed};
use super::at_attr;
use crate::doc::Doc;

declare!(
    UnknownRole,
    "unknown-role",
    Default,
    ["bug", "accessibility"],
    "an element has a role that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.unknown("role") {
            continue;
        }
        let Some(role) = element.lower("role") else { continue };
        for token in role.split_ascii_whitespace() {
            if !listed(ROLES, token) && !listed(ABSTRACT_ROLES, token) {
                at_attr(cx, &doc, element, "role", format!("`{token}` is not an ARIA role"));
                break;
            }
        }
    }
}
