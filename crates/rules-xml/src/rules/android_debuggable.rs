//! `android:debuggable="true"` in an Android manifest. Anyone with the device can attach
//! a debugger to the app and read or change its data (CWE-489). The build sets it for
//! debug builds; written in the manifest, it ships in releases too.

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidDebuggable,
    "android-debuggable",
    Default,
    ["security", "cwe-489"],
    "an Android app is built debuggable"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, app) in doc.named("application") {
        if app.value("android:debuggable") == Some("true") {
            at_attr(
                cx,
                &doc,
                app,
                "android:debuggable",
                "the app can be debugged on any device, also in release builds",
            );
        }
    }
}
