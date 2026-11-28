//! `android:allowBackup="true"` in an Android manifest. The app's private data can be
//! copied off the device with a backup, and restored on another (CWE-530).

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidBackupAllowed,
    "android-backup-allowed",
    Recommended,
    ["security", "cwe-530"],
    "an Android app lets its private data be backed up"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, app) in doc.named("application") {
        let rules = app.attr("android:fullBackupContent").is_some()
            || app.attr("android:dataExtractionRules").is_some();
        if app.value("android:allowBackup") == Some("true") && !rules {
            at_attr(
                cx,
                &doc,
                app,
                "android:allowBackup",
                "backups copy the app's private data off the device; limit them with backup rules or turn them off",
            );
        }
    }
}
