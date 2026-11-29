//! `android:usesCleartextTraffic="true"` in an Android manifest. The app may talk plain
//! HTTP to any host, so its traffic can be read and changed on the network (CWE-319).

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidCleartextTraffic,
    "android-cleartext-traffic",
    Recommended,
    ["security", "cwe-319"],
    "an Android app allows unencrypted network traffic"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, app) in doc.named("application") {
        if app.value("android:usesCleartextTraffic") == Some("true") {
            at_attr(
                cx,
                &doc,
                app,
                "android:usesCleartextTraffic",
                "the app allows unencrypted HTTP to every host",
            );
        }
    }
}
