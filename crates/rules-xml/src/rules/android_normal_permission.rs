//! A custom permission declared without a `protectionLevel`, or with `normal`. Any app
//! can ask for it and gets it without the user's consent, so it protects nothing
//! (CWE-280).

use tx0_rule::Context;

use super::{at_tag, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidNormalPermission,
    "android-normal-permission",
    Recommended,
    ["security", "cwe-280"],
    "a custom Android permission can be granted to any app"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, permission) in doc.named("permission") {
        if permission.parent.is_none_or(|p| doc.elements[p].local() != "manifest") {
            continue;
        }
        let level = permission.value("android:protectionLevel").unwrap_or("normal");
        if level == "normal" {
            let name = permission.value("android:name").unwrap_or("").to_owned();
            at_tag(
                cx,
                &doc,
                permission,
                format!("any app is granted `{name}`; use the `signature` protection level"),
            );
        }
    }
}
