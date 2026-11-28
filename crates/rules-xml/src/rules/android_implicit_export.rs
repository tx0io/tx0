//! An activity, service or receiver with an intent filter but without
//! `android:exported`. Apps for Android 12 and later must say whether such a component is
//! exported, or they fail to install; on older versions it is exported implicitly.

use tx0_rule::Context;

use super::{at_tag, is_manifest};
use crate::doc::Doc;

declare!(
    AndroidImplicitExport,
    "android-implicit-export",
    Recommended,
    ["bug", "security"],
    "an Android component with an intent filter does not say whether it is exported"
);

fn check(cx: &mut Context<'_>) {
    if !is_manifest(cx) {
        return;
    }
    let doc = Doc::of(cx);
    if doc.elements.iter().any(|e| e.attrs.iter().any(|a| a.name.starts_with("tools:")))
        && doc.named("application").next().is_none()
    {
        return;
    }
    for (index, component) in doc.elements.iter().enumerate() {
        if !matches!(component.local(), "service" | "receiver" | "activity" | "activity-alias") {
            continue;
        }
        if component.attr("android:exported").is_some() || doc.child(index, "intent-filter").is_none() {
            continue;
        }
        let name = component.value("android:name").unwrap_or("").to_owned();
        at_tag(
            cx,
            &doc,
            component,
            format!("the {} `{name}` has an intent filter but no `android:exported`", component.local()),
        );
    }
}
