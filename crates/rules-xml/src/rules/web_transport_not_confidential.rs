//! A protected `security-constraint` in `web.xml` that does not demand a `CONFIDENTIAL`
//! transport. Credentials and session ids for those resources may travel over plain HTTP
//! (CWE-319).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebTransportNotConfidential,
    "web-transport-not-confidential",
    Strict,
    ["security", "cwe-319"],
    "a protected web resource may be reached over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "web-app") {
        return;
    }
    for (index, constraint) in doc.named("security-constraint") {
        if doc.child(index, "auth-constraint").is_none() {
            continue;
        }
        let confidential = (index + 1..constraint.end).any(|i| {
            doc.elements[i].local() == "transport-guarantee"
                && matches!(doc.text(i).as_str(), "CONFIDENTIAL" | "INTEGRAL")
        });
        if !confidential {
            at_tag(cx, &doc, constraint, "the protected resources do not require HTTPS");
        }
    }
}
