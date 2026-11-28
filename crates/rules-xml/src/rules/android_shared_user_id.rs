//! `android:sharedUserId` in an Android manifest. Apps that share a user id share their
//! data and permissions; Android deprecated it and it cannot be removed from an app once
//! published.

use tx0_rule::Context;

use super::{at_attr, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidSharedUserId,
    "android-shared-user-id",
    Recommended,
    ["security"],
    "an Android app shares its user id with other apps"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, manifest) in doc.named("manifest") {
        if manifest.attr("android:sharedUserId").is_some() {
            at_attr(
                cx,
                &doc,
                manifest,
                "android:sharedUserId",
                "a shared user id shares data and permissions with other apps and is deprecated",
            );
        }
    }
}
