//! An Android application that does not set `android:allowBackup`. Backups are on by
//! default, so the app's private data can be copied off the device.

use tx0_rule::Context;

use super::{at_tag, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidBackupUnset,
    "android-backup-unset",
    Strict,
    ["security"],
    "an Android app leaves backups of its private data on by default"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, app) in doc.named("application") {
        if app.attr("android:allowBackup").is_none()
            && app.attr("android:dataExtractionRules").is_none()
            && app.attr("android:fullBackupContent").is_none()
        {
            at_tag(cx, &doc, app, "backups are on by default; set `android:allowBackup`");
        }
    }
}
