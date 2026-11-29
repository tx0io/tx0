//! A `role` that names one of the abstract roles of WAI-ARIA, such as `widget` or
//! `landmark`. They organize the taxonomy and must not be used in content; browsers do not
//! map them.

use tx0_rule::Context;

use super::aria::{ABSTRACT_ROLES, listed};
use super::at_attr;
use crate::doc::Doc;

declare!(
    AbstractRole,
    "abstract-role",
    Default,
    ["bug", "accessibility"],
    "an element uses an abstract role"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.unknown("role") {
            continue;
        }
        let Some(role) = element.lower("role") else { continue };
        if let Some(token) = role.split_ascii_whitespace().find(|t| listed(ABSTRACT_ROLES, t)) {
            at_attr(
                cx,
                &doc,
                element,
                "role",
                format!("`{token}` is an abstract role, which content cannot use"),
            );
        }
    }
}
