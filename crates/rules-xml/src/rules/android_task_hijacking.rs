//! An activity with `launchMode="singleTask"` and no `taskAffinity=""`. Another app with
//! the same task affinity can place its own activity in the task and impersonate this one
//! (CWE-1021).

use tx0_rule::Context;

use super::{at_tag, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidTaskHijacking,
    "android-task-hijacking",
    Strict,
    ["security", "cwe-1021"],
    "an Android activity can be joined by another app's task"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, activity) in doc.named("activity") {
        if activity.value("android:launchMode") == Some("singleTask")
            && activity.value("android:taskAffinity") != Some("")
        {
            at_tag(
                cx,
                &doc,
                activity,
                "a `singleTask` activity without `taskAffinity=\"\"` can be joined by another app's task",
            );
        }
    }
}
