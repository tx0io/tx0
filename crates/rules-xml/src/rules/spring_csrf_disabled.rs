//! `<csrf disabled="true"/>` in a Spring Security configuration. Forms and other
//! state-changing requests are then open to cross-site request forgery (CWE-352).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    SpringCsrfDisabled,
    "spring-csrf-disabled",
    Recommended,
    ["security", "cwe-352"],
    "a Spring Security configuration turns off protection against request forgery"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, csrf) in doc.named("csrf") {
        if csrf.value("disabled") == Some("true") {
            at_tag(cx, &doc, csrf, "protection against cross-site request forgery is turned off");
        }
    }
}
