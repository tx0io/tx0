//! A referrer policy of `unsafe-url`, or the legacy `always`, in a `referrerpolicy`
//! attribute or a referrer meta element. The full address of the page, with any tokens in
//! its path or query, is sent to every site it links to or loads from, even from HTTPS to
//! HTTP (CWE-200).

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    UnsafeReferrerPolicy,
    "unsafe-referrer-policy",
    Recommended,
    ["security", "cwe-200"],
    "the referrer policy sends full URLs to other sites"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let name = if element.name == "meta" && element.lower("name").as_deref() == Some("referrer") {
            "content"
        } else {
            "referrerpolicy"
        };
        let Some(value) = element.lower(name) else { continue };
        if value.split([',', ' ']).any(|v| v == "unsafe-url" || v == "always") {
            at_attr(
                cx,
                &doc,
                element,
                name,
                "the full address of the page is sent to other sites, also over HTTP",
            );
        }
    }
}
