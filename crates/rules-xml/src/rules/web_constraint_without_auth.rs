//! A `security-constraint` in `web.xml` without an `auth-constraint`. The listed resources
//! are not restricted to any role; the constraint protects nothing (CWE-284). A
//! constraint that only demands a confidential transport is left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebConstraintWithoutAuth,
    "web-constraint-without-auth",
    Recommended,
    ["security", "cwe-284"],
    "a web.xml security constraint restricts nobody"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "web-app") {
        return;
    }
    for (index, constraint) in doc.named("security-constraint") {
        if doc.child(index, "auth-constraint").is_none() && doc.child(index, "user-data-constraint").is_none()
        {
            at_tag(cx, &doc, constraint, "without an `auth-constraint`, everyone may use these resources");
        }
    }
}
