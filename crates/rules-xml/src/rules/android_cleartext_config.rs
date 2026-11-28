//! A network security configuration that permits cleartext traffic, or trusts
//! certificate authorities the user installed. The app's traffic can be read or
//! intercepted (CWE-319, CWE-295). Debug overrides are left alone.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    AndroidCleartextConfig,
    "android-cleartext-config",
    Recommended,
    ["security", "cwe-319"],
    "a network security configuration permits cleartext or user certificates"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "network-security-config") {
        return;
    }
    for (index, element) in doc.elements.iter().enumerate() {
        if doc.ancestors(index).any(|a| doc.elements[a].local() == "debug-overrides") {
            continue;
        }
        if matches!(element.local(), "base-config" | "domain-config")
            && element.value("cleartextTrafficPermitted") == Some("true")
        {
            at_attr(
                cx,
                &doc,
                element,
                "cleartextTrafficPermitted",
                "the configuration permits unencrypted HTTP",
            );
        }
        if element.local() == "certificates" && element.value("src") == Some("user") {
            at_attr(
                cx,
                &doc,
                element,
                "src",
                "certificates the user installs are trusted, so traffic can be intercepted",
            );
        }
    }
}
