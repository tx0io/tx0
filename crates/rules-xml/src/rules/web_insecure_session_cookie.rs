//! A `cookie-config` in `web.xml` that does not mark the session cookie `http-only` and
//! `secure`. Scripts on the page can read the session id, or it is sent over plain HTTP
//! (CWE-1004, CWE-614).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebInsecureSessionCookie,
    "web-insecure-session-cookie",
    Recommended,
    ["security", "cwe-614"],
    "the session cookie of a web application is not http-only and secure"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "web-app") {
        return;
    }
    for (index, config) in doc.named("cookie-config") {
        for flag in ["http-only", "secure"] {
            if doc.child_text(index, flag).as_deref() != Some("true") {
                at_tag(cx, &doc, config, format!("the session cookie is not marked `{flag}`"));
            }
        }
    }
}
