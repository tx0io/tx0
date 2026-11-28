use crate::syntax::{calls_named, enclosing_body, name, uses_namespace};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `GameObject.Find`, `FindObjectOfType`, `FindWithTag` and `GetComponent` search the scene
/// or the object every time they run; in a per-frame method that cost repeats dozens of
/// times a second. Looking the object up once in `Awake` or `Start` and keeping it in a
/// field avoids it. The rule applies to files that use `UnityEngine`.
pub(crate) struct UnityLookupEveryFrame(RuleInfo);

impl UnityLookupEveryFrame {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-lookup-every-frame",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a Unity object or component is looked up in `Update`, `LateUpdate`, `FixedUpdate` or `OnGUI`, once per frame",
        ))
    }
}

impl Default for UnityLookupEveryFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityLookupEveryFrame {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["UnityEngine"]) {
            return;
        }
        if !uses_namespace(cx, "UnityEngine") {
            return;
        }
        let lookups = [
            "Find",
            "FindWithTag",
            "FindGameObjectWithTag",
            "FindGameObjectsWithTag",
            "FindObjectOfType",
            "FindObjectsOfType",
            "FindFirstObjectByType",
            "FindAnyObjectByType",
            "FindObjectsByType",
            "GetComponent",
            "GetComponentInChildren",
            "GetComponentInParent",
            "GetComponents",
        ];
        for call in calls_named(cx, &lookups) {
            let Some(member) = enclosing_body(call.node).and_then(name) else { continue };
            if !matches!(member, b"Update" | b"LateUpdate" | b"FixedUpdate" | b"OnGUI") {
                continue;
            }
            if call.named("Find") && !call.receiver_is(&["GameObject"]) {
                continue;
            }
            let what = String::from_utf8_lossy(call.name.text()).into_owned();
            let when = String::from_utf8_lossy(member).into_owned();
            cx.report(call.node, format!("`{what}` runs every frame in `{when}`"))
                .note("look it up once in `Awake` or `Start`")
                .emit();
        }
    }
}
