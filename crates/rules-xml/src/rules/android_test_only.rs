//! `android:testOnly="true"` in an Android manifest. Stores refuse the app, and it can be
//! installed only with flags meant for tests.

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidTestOnly,
    "android-test-only",
    Recommended,
    ["bug"],
    "an Android app is marked for tests only"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, app) in doc.named("application") {
        if app.value("android:testOnly") == Some("true") {
            at_attr(cx, &doc, app, "android:testOnly", "an app marked test-only cannot be published");
        }
    }
}
