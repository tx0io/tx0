//! An activity, service, receiver or provider with `android:exported="true"` and no
//! `android:permission`. Any app on the device can start or call it (CWE-926). The
//! launcher activity, which must be exported, is left alone.

use tx0_rule::Context;

use super::{at_tag, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidExportedWithoutPermission,
    "android-exported-without-permission",
    Recommended,
    ["security", "cwe-926"],
    "an exported Android component has no permission"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, component) in doc.elements.iter().enumerate() {
        if !matches!(component.local(), "service" | "receiver" | "provider" | "activity" | "activity-alias") {
            continue;
        }
        if component.value("android:exported") != Some("true")
            || component.attr("android:permission").is_some()
        {
            continue;
        }
        if component.local() == "provider"
            && (component.attr("android:readPermission").is_some()
                || component.attr("android:writePermission").is_some())
        {
            continue;
        }
        let launcher = (index + 1..component.end).any(|i| {
            let e = &doc.elements[i];
            e.local() == "category"
                && matches!(
                    e.value("android:name"),
                    Some(
                        "android.intent.category.LAUNCHER"
                            | "android.intent.category.LEANBACK_LAUNCHER"
                            | "android.intent.category.HOME"
                            | "android.intent.category.BROWSABLE"
                    )
                )
                || e.local() == "action" && e.value("android:name") == Some("android.intent.action.MAIN")
        });
        if !launcher {
            let name = component.value("android:name").unwrap_or("").to_owned();
            at_tag(
                cx,
                &doc,
                component,
                format!(
                    "the exported {} `{name}` can be used by any app; protect it with a permission",
                    component.local()
                ),
            );
        }
    }
}
